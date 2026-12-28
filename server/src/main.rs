//! Cascade listening-time sync service.
//!
//! A small Axum + Postgres service that does exactly two things: sign a user in
//! by email (magic-link, opaque server-side sessions) and aggregate their
//! listening time across devices as a G-Counter (`GREATEST` on write, `SUM` on
//! read). It stores an email address and one integer per device — nothing else,
//! and in particular no record of *when* anyone listened.

mod error;
mod mail;

use std::net::SocketAddr;
use std::time::Duration as StdDuration;

use axum::extract::{MatchedPath, Request, State};
use axum::http::{HeaderMap, Method};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use std::time::Instant;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{Duration, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Postgres, Transaction};
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::mail::Mailer;

const LOGIN_TOKEN_TTL_MINUTES: i64 = 15;
const SESSION_TTL_DAYS: i64 = 90;
const MAX_DEVICE_ID_LEN: usize = 128;

#[derive(Clone)]
struct AppState {
    pool: PgPool,
    mailer: Mailer,
    /// Where the magic link points (the web app), e.g. `https://cascade.stephens.page`.
    frontend_origin: String,
    /// Renders the Prometheus exposition for `GET /metrics`.
    metrics_handle: PrometheusHandle,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sqlx=warn".into()),
        )
        .init();

    let database_url = env("DATABASE_URL")?;
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3470".to_string());
    let frontend_origin =
        std::env::var("FRONTEND_ORIGIN").unwrap_or_else(|_| "https://cascade.stephens.page".into());

    let mailer = Mailer::from_settings(
        &std::env::var("SMTP_HOST").unwrap_or_default(),
        std::env::var("SMTP_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(587),
        &std::env::var("SMTP_USERNAME").unwrap_or_default(),
        &std::env::var("SMTP_PASSWORD").unwrap_or_default(),
        &std::env::var("SMTP_FROM").unwrap_or_else(|_| "Cascade <noreply@stephens.page>".into()),
    )?;

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(StdDuration::from_secs(5))
        .connect(&database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    // Prometheus recorder. We render it through our own `/metrics` route rather
    // than the exporter's built-in HTTP server, so it stays on the same
    // localhost bind and is never proxied to the public internet.
    let metrics_handle = PrometheusBuilder::new()
        .install_recorder()
        .map_err(|e| anyhow::anyhow!("failed to install metrics recorder: {e}"))?;

    let state = AppState {
        pool,
        mailer,
        frontend_origin,
        metrics_handle,
    };
    let app = build_app(state);

    let addr: SocketAddr = bind_addr.parse()?;
    tracing::info!(%addr, "cascade-sync-server listening");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

fn build_app(state: AppState) -> Router {
    let cors = build_cors(&state.frontend_origin);
    Router::new()
        .route("/health", get(health))
        .route("/auth/request", post(auth_request))
        .route("/auth/verify", post(auth_verify))
        .route("/auth/logout", post(auth_logout))
        .route("/listening", put(listening_put))
        .route("/listening", get(listening_get))
        .route("/listening", delete(listening_delete))
        .route("/account", delete(account_delete))
        // route_layer wraps only the routes registered above it, so the API is
        // request-counted...
        .route_layer(middleware::from_fn(track_metrics))
        // ...and /metrics is added afterward, so a 15s scrape doesn't dominate
        // the counters. It must not be exposed through the public Apache vhost —
        // Prometheus scrapes it on the localhost bind.
        .route("/metrics", get(metrics))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

fn env(key: &str) -> anyhow::Result<String> {
    std::env::var(key).map_err(|_| anyhow::anyhow!("missing required env var {key}"))
}

fn build_cors(frontend_origin: &str) -> CorsLayer {
    // Allow the web origin(s) to call the API cross-subdomain. Comma-separated
    // CORS_ALLOWED_ORIGINS overrides; otherwise just the frontend origin.
    let origins: Vec<_> = std::env::var("CORS_ALLOWED_ORIGINS")
        .unwrap_or_else(|_| frontend_origin.to_string())
        .split(',')
        .filter_map(|o| o.trim().parse().ok())
        .collect();
    CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
        ])
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down");
}

// ---- observability -------------------------------------------------------

/// Render the Prometheus exposition format for scraping.
async fn metrics(State(state): State<AppState>) -> String {
    state.metrics_handle.render()
}

/// Map a request method to a bounded Prometheus label value.
/// Only the methods this service routes (`GET`, `POST`, `PUT`, `DELETE`)
/// keep their own label value; every other method is recorded as `other`
/// so a disallowed or custom method token on a matched path (Axum's 405
/// fallback runs inside `track_metrics`) cannot create a new series per
/// token.
fn method_label(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::DELETE => "DELETE",
        _ => "other",
    }
}

/// Count every API request and record its latency, labelled by the matched
/// route template (not the raw path) so label cardinality stays bounded.
async fn track_metrics(req: Request, next: Next) -> Response {
    let path = req
        .extensions()
        .get::<MatchedPath>()
        .map(|m| m.as_str().to_owned())
        .unwrap_or_else(|| "unmatched".to_owned());
    let method = req.method().clone();
    let start = Instant::now();

    let response = next.run(req).await;

    let labels = [
        ("method", method_label(&method).to_owned()),
        ("path", path),
        ("status", response.status().as_u16().to_string()),
    ];
    metrics::counter!("cascade_sync_http_requests_total", &labels).increment(1);
    metrics::histogram!("cascade_sync_http_request_duration_seconds", &labels)
        .record(start.elapsed().as_secs_f64());
    response
}

// ---- token helpers -------------------------------------------------------

/// A fresh 256-bit URL-safe random token (the plaintext we hand the client).
fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// SHA-256 of a token — what we actually store, so a DB leak yields no usable
/// tokens.
fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn normalize_email(raw: &str) -> Option<String> {
    let e = raw.trim().to_lowercase();
    // Deliberately minimal: one '@' with something on each side. Real delivery
    // is the actual validity check.
    let parts: Vec<&str> = e.split('@').collect();
    if parts.len() == 2 && !parts[0].is_empty() && parts[1].contains('.') {
        Some(e)
    } else {
        None
    }
}

/// Delete every login token whose expiry has passed. Rows locked by
/// another request (an in-flight verify or account deletion) are left
/// for the next auth request to prune, via `SKIP LOCKED`.
async fn prune_expired_login_tokens(pool: &PgPool) -> AppResult<()> {
    sqlx::query(
        "DELETE FROM login_tokens WHERE token_hash IN (\
             SELECT token_hash FROM login_tokens WHERE expires_at <= now() FOR UPDATE SKIP LOCKED\
         )",
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Serialize link issuance and account deletion for the same email address.
async fn lock_login_email(tx: &mut Transaction<'_, Postgres>, email: &str) -> AppResult<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(email)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Resolve the bearer session token to a user id, or `Unauthorized`.
async fn authenticate(pool: &PgPool, headers: &HeaderMap) -> AppResult<Uuid> {
    let token = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .ok_or(AppError::Unauthorized)?;
    let hash = hash_token(token);
    let user_id: Option<Uuid> =
        sqlx::query_scalar("SELECT user_id FROM sessions WHERE token_hash = $1 AND expires_at > now()")
            .bind(hash)
            .fetch_optional(pool)
            .await?;
    user_id.ok_or(AppError::Unauthorized)
}

async fn aggregate_total_ms(pool: &PgPool, user_id: Uuid) -> AppResult<i64> {
    let total: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(total_ms), 0)::BIGINT FROM device_counters WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(total)
}

// ---- request / response shapes ------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthRequest {
    email: String,
    /// Optional client hint. When "windows", the emailed link's fragment
    /// carries `&app=windows` so the web `/auth` page hands the token off
    /// to the desktop app via `cascade://` instead of consuming it in the
    /// browser.
    #[serde(default)]
    platform: Option<String>,
}

#[derive(Deserialize)]
struct VerifyRequest {
    token: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VerifyResponse {
    session_token: String,
    email: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListeningPut {
    device_id: String,
    device_total_ms: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListeningResponse {
    server_total_ms: i64,
    synced_through_ms: i64,
}

#[derive(Serialize)]
struct Ok {
    ok: bool,
}

fn ok() -> Json<Ok> {
    Json(Ok { ok: true })
}

// ---- handlers ------------------------------------------------------------

async fn health() -> Json<Ok> {
    ok()
}

/// The emailed sign-in link. The token rides in the URL fragment, which
/// the browser never sends to the web server, so it stays out of access
/// logs; the web `/auth` page and the apps read it back from there. A
/// "windows" platform hint tags the link (`&app=windows`, still in the
/// fragment) so the web `/auth` page offers a desktop handoff
/// (cascade://) rather than signing in on the web and burning the
/// single-use token. Any other/absent value keeps the plain web link.
fn build_sign_in_link(frontend_origin: &str, token: &str, platform: Option<&str>) -> String {
    let app_suffix = match platform {
        Some("windows") => "&app=windows",
        _ => "",
    };
    format!("{frontend_origin}/auth#token={token}{app_suffix}")
}

/// Start sign-in: mint a one-time link and email it. Always 200, even for an
/// unknown or malformed address, so the endpoint never reveals who has an
/// account.
async fn auth_request(
    State(state): State<AppState>,
    Json(body): Json<AuthRequest>,
) -> AppResult<Json<Ok>> {
    let Some(email) = normalize_email(&body.email) else {
        return Ok(ok());
    };
    prune_expired_login_tokens(&state.pool).await?;

    let mut tx = state.pool.begin().await?;
    lock_login_email(&mut tx, &email).await?;
    let token = generate_token();
    let expires_at = Utc::now() + Duration::minutes(LOGIN_TOKEN_TTL_MINUTES);
    sqlx::query("INSERT INTO login_tokens (token_hash, email, expires_at) VALUES ($1, $2, $3)")
        .bind(hash_token(&token))
        .bind(&email)
        .bind(expires_at)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let link = build_sign_in_link(&state.frontend_origin, &token, body.platform.as_deref());
    if let Err(e) = state.mailer.send_login_link(&email, &link, &token).await {
        // Don't fail the request — log and still return 200. A retry just mints
        // another link. Delete the token nobody received, so its row does
        // not linger as a live sign-in credential until expiry. That
        // cleanup is best-effort too: a failure leaves the row for the
        // expired-token prune and must not change the 200.
        tracing::error!(error = ?e, "failed to send magic link");
        if let Err(e) =
            sqlx::query("DELETE FROM login_tokens WHERE token_hash = $1 AND used = FALSE")
                .bind(hash_token(&token))
                .execute(&state.pool)
                .await
        {
            tracing::error!(error = ?e, "failed to delete undelivered login token");
        }
    }
    Ok(ok())
}

/// Complete sign-in: consume the one-time token, upsert the user, mint an opaque
/// session token.
async fn auth_verify(
    State(state): State<AppState>,
    Json(body): Json<VerifyRequest>,
) -> AppResult<Json<VerifyResponse>> {
    prune_expired_login_tokens(&state.pool).await?;
    // Consume the token by deleting its row. The delete holds the row
    // lock until the account and session are saved, so account deletion
    // can't finish between consuming the link and signing in, and a
    // concurrent replay of the same link finds no row once this
    // transaction commits.
    let mut tx = state.pool.begin().await?;
    let email: Option<String> = sqlx::query_scalar(
        "DELETE FROM login_tokens \
         WHERE token_hash = $1 AND used = FALSE AND expires_at > statement_timestamp() \
         RETURNING email",
    )
    .bind(hash_token(&body.token))
    .fetch_optional(&mut *tx)
    .await?;
    let Some(email) = email else {
        return Err(AppError::BadRequest("invalid or expired link".into()));
    };

    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (id, email) VALUES ($1, $2) \
         ON CONFLICT (email) DO UPDATE SET email = EXCLUDED.email \
         RETURNING id",
    )
    .bind(Uuid::new_v4())
    .bind(&email)
    .fetch_one(&mut *tx)
    .await?;

    let session_token = generate_token();
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);
    sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES ($1, $2, $3)")
        .bind(hash_token(&session_token))
        .bind(user_id)
        .bind(expires_at)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(Json(VerifyResponse {
        session_token,
        email,
    }))
}

async fn auth_logout(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Json<Ok>> {
    // Best-effort: delete whatever session the bearer token names.
    if let Some(token) = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|v| v.trim())
    {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(hash_token(token))
            .execute(&state.pool)
            .await?;
    }
    Ok(ok())
}

/// Merge this device's grow-only counter and return the user's cross-device
/// aggregate.
async fn listening_put(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ListeningPut>,
) -> AppResult<Json<ListeningResponse>> {
    let user_id = authenticate(&state.pool, &headers).await?;
    let device_id = body.device_id.trim();
    if device_id.is_empty() || device_id.len() > MAX_DEVICE_ID_LEN {
        return Err(AppError::BadRequest("invalid deviceId".into()));
    }
    if body.device_total_ms < 0 {
        return Err(AppError::BadRequest("deviceTotalMs must be >= 0".into()));
    }

    sqlx::query(
        "INSERT INTO device_counters (user_id, device_id, total_ms) VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, device_id) \
         DO UPDATE SET total_ms = GREATEST(device_counters.total_ms, EXCLUDED.total_ms), \
                       updated_at = now()",
    )
    .bind(user_id)
    .bind(device_id)
    .bind(body.device_total_ms)
    .execute(&state.pool)
    .await?;

    let server_total_ms = aggregate_total_ms(&state.pool, user_id).await?;
    Ok(Json(ListeningResponse {
        server_total_ms,
        // Echo back what we accepted. Current clients advance their synced
        // high-water mark from their own record of what they sent (the core
        // tracks it); the echo stays for compatibility.
        synced_through_ms: body.device_total_ms,
    }))
}

async fn listening_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<ListeningResponse>> {
    let user_id = authenticate(&state.pool, &headers).await?;
    let server_total_ms = aggregate_total_ms(&state.pool, user_id).await?;
    Ok(Json(ListeningResponse {
        server_total_ms,
        synced_through_ms: 0,
    }))
}

/// Delete all of this user's listening counters (but keep the account). The
/// client rotates its `device_id` alongside this so a stale offline write can't
/// resurrect the deleted total.
async fn listening_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Ok>> {
    let user_id = authenticate(&state.pool, &headers).await?;
    sqlx::query("DELETE FROM device_counters WHERE user_id = $1")
        .bind(user_id)
        .execute(&state.pool)
        .await?;
    Ok(ok())
}

/// Delete the account and its magic links. Sessions and counters cascade.
async fn account_delete(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Json<Ok>> {
    let user_id = authenticate(&state.pool, &headers).await?;
    let mut tx = state.pool.begin().await?;
    let email: Option<String> = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(email) = email else {
        return Ok(ok());
    };
    lock_login_email(&mut tx, &email).await?;

    // Recheck the original user id after waiting for the email lock. Take the
    // token locks before the user lock, in the same order as auth_verify.
    sqlx::query("DELETE FROM login_tokens WHERE email = (SELECT email FROM users WHERE id = $1)")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use axum::http::{header, StatusCode};
    use chrono::DateTime;
    use serde_json::{json, Value};
    use tower::ServiceExt;

    /// Session plaintext seeded by `seed_account_and_session`; requests that
    /// act as that account authenticate with it.
    const FIXTURE_SESSION: &str = "fixture-session";

    fn test_app(pool: &PgPool) -> Router {
        test_app_with_mailer(pool, Mailer::LogOnly)
    }

    fn test_app_with_mailer(pool: &PgPool, mailer: Mailer) -> Router {
        build_app(AppState {
            pool: pool.clone(),
            mailer,
            frontend_origin: "https://cascade.example".into(),
            metrics_handle: PrometheusBuilder::new().build_recorder().handle(),
        })
    }

    async fn post_json(app: &Router, path: &str, body: Value) -> Response {
        let request = Request::post(path)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("build JSON request");
        app.clone().oneshot(request).await.expect("send request")
    }

    async fn insert_login_token(
        pool: &PgPool,
        token: &str,
        email: &str,
        expires_at: DateTime<Utc>,
    ) {
        sqlx::query("INSERT INTO login_tokens (token_hash, email, expires_at) VALUES ($1, $2, $3)")
            .bind(hash_token(token))
            .bind(email)
            .bind(expires_at)
            .execute(pool)
            .await
            .expect("seed magic-link token");
    }

    async fn count_login_tokens(pool: &PgPool, email: &str) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM login_tokens WHERE email = $1")
            .bind(email)
            .fetch_one(pool)
            .await
            .expect("count magic-link tokens")
    }

    #[sqlx::test]
    #[ignore = "requires PostgreSQL (see server/README.md)"]
    async fn account_deletion_invalidates_unused_sign_in_link(pool: PgPool) {
        let app = test_app(&pool);
        let email = "account@example.com";
        let expires_at = Utc::now() + Duration::minutes(15);
        insert_login_token(&pool, "first-link", email, expires_at).await;
        let signed_in = post_json(&app, "/auth/verify", json!({"token": "first-link"})).await;
        assert_eq!(signed_in.status(), StatusCode::OK);
        let body = to_bytes(signed_in.into_body(), 1024)
            .await
            .expect("read sign-in response");
        let account: Value = serde_json::from_slice(&body).expect("decode sign-in response");
        let session_token = account["sessionToken"].as_str().expect("session token");
        insert_login_token(&pool, "unused-link", email, expires_at).await;

        let delete_request = Request::delete("/account")
            .header(header::AUTHORIZATION, format!("Bearer {session_token}"))
            .body(Body::empty())
            .expect("build delete request");
        let deleted = app
            .clone()
            .oneshot(delete_request)
            .await
            .expect("delete account");
        assert_eq!(deleted.status(), StatusCode::OK);

        assert_eq!(count_login_tokens(&pool, email).await, 0);

        let verification = post_json(&app, "/auth/verify", json!({"token": "unused-link"})).await;
        let account_exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1)")
                .bind(email)
                .fetch_one(&pool)
                .await
                .expect("check for a recreated account");
        assert_eq!(
            (verification.status(), account_exists),
            (StatusCode::BAD_REQUEST, false)
        );
    }

    #[sqlx::test]
    #[ignore = "requires PostgreSQL (see server/README.md)"]
    async fn using_sign_in_link_deletes_its_token(pool: PgPool) {
        let app = test_app(&pool);
        let email = "used@example.com";
        insert_login_token(
            &pool,
            "one-time-link",
            email,
            Utc::now() + Duration::minutes(15),
        )
        .await;

        let signed_in = post_json(&app, "/auth/verify", json!({"token": "one-time-link"})).await;
        assert_eq!(signed_in.status(), StatusCode::OK);

        assert_eq!(count_login_tokens(&pool, email).await, 0);

        // The consumed link does not sign in a second time.
        let replayed = post_json(&app, "/auth/verify", json!({"token": "one-time-link"})).await;
        assert_eq!(replayed.status(), StatusCode::BAD_REQUEST);
    }

    #[sqlx::test]
    #[ignore = "requires PostgreSQL (see server/README.md)"]
    async fn failed_delivery_deletes_its_token(pool: PgPool) {
        let app = test_app_with_mailer(&pool, Mailer::Failing);
        let email = "undelivered@example.com";

        let requested = post_json(&app, "/auth/request", json!({"email": email})).await;
        // A delivery failure still returns 200, so the endpoint never
        // reveals anything about the address.
        assert_eq!(requested.status(), StatusCode::OK);

        assert_eq!(count_login_tokens(&pool, email).await, 0);
    }

    #[sqlx::test]
    #[ignore = "requires PostgreSQL (see server/README.md)"]
    async fn verifying_prunes_expired_tokens(pool: PgPool) {
        let app = test_app(&pool);
        let now = Utc::now();
        insert_login_token(
            &pool,
            "expired-link",
            "expired@example.com",
            now - Duration::minutes(1),
        )
        .await;
        insert_login_token(
            &pool,
            "active-link",
            "active@example.com",
            now + Duration::minutes(15),
        )
        .await;

        let verification = post_json(&app, "/auth/verify", json!({"token": "no-such-link"})).await;
        assert_eq!(verification.status(), StatusCode::BAD_REQUEST);

        let remaining_emails: Vec<String> =
            sqlx::query_scalar("SELECT email FROM login_tokens ORDER BY email")
                .fetch_all(&pool)
                .await
                .expect("read remaining magic-link tokens");
        assert_eq!(remaining_emails, ["active@example.com"]);
    }

    #[sqlx::test]
    #[ignore = "requires PostgreSQL (see server/README.md)"]
    async fn issuing_sign_in_link_prunes_expired_tokens(pool: PgPool) {
        let app = test_app(&pool);
        let now = Utc::now();
        insert_login_token(
            &pool,
            "expired-link",
            "expired@example.com",
            now - Duration::minutes(1),
        )
        .await;
        insert_login_token(
            &pool,
            "active-link",
            "active@example.com",
            now + Duration::minutes(15),
        )
        .await;

        let requested = post_json(&app, "/auth/request", json!({"email": "new@example.com"})).await;
        assert_eq!(requested.status(), StatusCode::OK);

        let remaining_emails: Vec<String> =
            sqlx::query_scalar("SELECT email FROM login_tokens ORDER BY email")
                .fetch_all(&pool)
                .await
                .expect("read remaining magic-link tokens");
        assert_eq!(remaining_emails, ["active@example.com", "new@example.com"]);
    }

    async fn seed_account_and_session(pool: &PgPool, user_id: Uuid, email: &str) {
        sqlx::query(
            "WITH account AS (INSERT INTO users (id, email) VALUES ($1, $2) RETURNING id) \
             INSERT INTO sessions (token_hash, user_id, expires_at) \
             SELECT $3, id, now() + interval '1 hour' FROM account",
        )
        .bind(user_id)
        .bind(email)
        .bind(hash_token(FIXTURE_SESSION))
        .execute(pool)
        .await
        .expect("seed account and session");
    }

    async fn dedicated_pool(pool: &PgPool) -> (PgPool, i32) {
        let dedicated = PgPoolOptions::new()
            .max_connections(1)
            .connect_with(pool.connect_options().as_ref().clone())
            .await
            .expect("open dedicated connection");
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&dedicated)
            .await
            .expect("read dedicated connection PID");
        (dedicated, pid)
    }

    async fn lock_account_row(
        pool: &PgPool,
        user_id: Uuid,
    ) -> (Transaction<'static, Postgres>, i32) {
        let mut blocker = pool.begin().await.expect("start fixture transaction");
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *blocker)
            .await
            .expect("read fixture connection PID");
        sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .execute(&mut *blocker)
            .await
            .expect("lock account row");
        (blocker, pid)
    }

    async fn wait_for_database_lock(pool: &PgPool, pid: i32, is_blocking: bool) {
        let query = if is_blocking {
            "SELECT EXISTS (SELECT 1 FROM pg_stat_activity \
             WHERE datname = current_database() AND $1 = ANY(pg_blocking_pids(pid)))"
        } else {
            "SELECT cardinality(pg_blocking_pids($1)) > 0"
        };
        tokio::time::timeout(StdDuration::from_secs(5), async {
            loop {
                let waiting: bool = sqlx::query_scalar(query)
                    .bind(pid)
                    .fetch_one(pool)
                    .await
                    .expect("read lock status");
                if waiting {
                    break;
                }
                tokio::time::sleep(StdDuration::from_millis(10)).await;
            }
        })
        .await
        .expect("wait for database lock");
    }

    #[sqlx::test]
    #[ignore = "requires PostgreSQL (see server/README.md)"]
    async fn account_deletion_cleans_up_links_issued_before_it_finishes(pool: PgPool) {
        let email = "account@example.test";
        let user_id = Uuid::new_v4();
        seed_account_and_session(&pool, user_id, email).await;

        let (blocker, blocker_pid) = lock_account_row(&pool, user_id).await;

        let (issuer, issuer_pid) = dedicated_pool(&pool).await;

        let request = Request::delete("/account")
            .header(header::AUTHORIZATION, format!("Bearer {FIXTURE_SESSION}"))
            .body(Body::empty())
            .expect("build delete request");
        let mut deletion = std::pin::pin!(test_app(&pool).oneshot(request));
        tokio::select! {
            _ = &mut deletion => panic!("deletion completed while the account row was locked"),
            () = wait_for_database_lock(&pool, blocker_pid, true) => {}
        }

        let issuer_app = test_app(&issuer);
        let mut issuance = std::pin::pin!(post_json(
            &issuer_app,
            "/auth/request",
            json!({"email": email})
        ));
        let issued_before_delete = tokio::select! {
            response = &mut issuance => {
                assert_eq!(response.status(), StatusCode::OK);
                true
            }
            () = wait_for_database_lock(&pool, issuer_pid, false) => false,
        };

        blocker.commit().await.expect("release account row lock");
        let deleted = deletion.await.expect("delete account");
        assert_eq!(deleted.status(), StatusCode::OK);
        if !issued_before_delete {
            assert_eq!(issuance.await.status(), StatusCode::OK);
        }
        let remaining = count_login_tokens(&pool, email).await;
        assert_eq!(remaining, i64::from(!issued_before_delete));
    }

    #[sqlx::test]
    #[ignore = "requires PostgreSQL (see server/README.md)"]
    async fn account_deletion_wins_against_an_in_flight_sign_in(pool: PgPool) {
        let email = "racing@example.test";
        let user_id = Uuid::new_v4();
        seed_account_and_session(&pool, user_id, email).await;
        insert_login_token(
            &pool,
            "racing-link",
            email,
            Utc::now() + Duration::minutes(15),
        )
        .await;

        let (verifier, _) = dedicated_pool(&pool).await;
        let (deleter, deleter_pid) = dedicated_pool(&pool).await;

        let (blocker, blocker_pid) = lock_account_row(&pool, user_id).await;

        // The sign-in consumes its token, then pauses on the account row lock
        // before it can save the account and session.
        let verifier_app = test_app(&verifier);
        let mut verification = std::pin::pin!(post_json(
            &verifier_app,
            "/auth/verify",
            json!({"token": "racing-link"})
        ));
        tokio::select! {
            _ = &mut verification => panic!("sign-in completed while the account row was locked"),
            () = wait_for_database_lock(&pool, blocker_pid, true) => {}
        }

        // Deletion then pauses on the consumed token the sign-in still holds.
        let delete_request = Request::delete("/account")
            .header(header::AUTHORIZATION, format!("Bearer {FIXTURE_SESSION}"))
            .body(Body::empty())
            .expect("build delete request");
        let mut deletion = std::pin::pin!(test_app(&deleter).oneshot(delete_request));
        tokio::select! {
            _ = &mut deletion => panic!("deletion completed while sign-in held the token"),
            () = wait_for_database_lock(&pool, deleter_pid, false) => {}
        }

        blocker.commit().await.expect("release account row lock");
        let verified = verification.await;
        assert_eq!(verified.status(), StatusCode::OK);
        let body = to_bytes(verified.into_body(), 1024)
            .await
            .expect("read sign-in response");
        let account: Value = serde_json::from_slice(&body).expect("decode sign-in response");
        let session_token = account["sessionToken"]
            .as_str()
            .expect("session token")
            .to_owned();
        let deleted = deletion.await.expect("delete account");
        assert_eq!(deleted.status(), StatusCode::OK);

        let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE email = $1")
            .bind(email)
            .fetch_one(&pool)
            .await
            .expect("count accounts after deletion");
        let tokens = count_login_tokens(&pool, email).await;
        let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
            .fetch_one(&pool)
            .await
            .expect("count sessions after deletion");
        assert_eq!((users, tokens, sessions), (0, 0, 0));

        // The session minted by the in-flight sign-in was cascaded away with
        // the account, so it no longer authenticates.
        let listening_request = Request::get("/listening")
            .header(header::AUTHORIZATION, format!("Bearer {session_token}"))
            .body(Body::empty())
            .expect("build listening request");
        let listening = test_app(&pool)
            .oneshot(listening_request)
            .await
            .expect("read listening total");
        assert_eq!(listening.status(), StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn email_normalization() {
        assert_eq!(normalize_email("  Foo@Bar.COM "), Some("foo@bar.com".into()));
        assert_eq!(normalize_email("no-at-sign"), None);
        assert_eq!(normalize_email("a@b"), None); // no dot in domain
        assert_eq!(normalize_email("@bar.com"), None);
    }

    #[test]
    fn sign_in_link_carries_the_token_only_in_the_fragment() {
        assert_eq!(
            build_sign_in_link("https://cascade.example", "abc123", None),
            "https://cascade.example/auth#token=abc123"
        );
        assert_eq!(
            build_sign_in_link("https://cascade.example", "abc123", Some("macos")),
            "https://cascade.example/auth#token=abc123"
        );
        let windows = build_sign_in_link("https://cascade.example", "abc123", Some("windows"));
        assert_eq!(
            windows,
            "https://cascade.example/auth#token=abc123&app=windows"
        );
        for link in [
            build_sign_in_link("https://cascade.example", "abc123", None),
            windows,
        ] {
            assert!(!link.contains('?'), "no query string to log: {link}");
            let (before_fragment, _) = link.split_once('#').expect("fragment");
            assert!(!before_fragment.contains("abc123"), "{link}");
        }
    }

    #[test]
    fn token_hash_is_stable_and_opaque() {
        let t = generate_token();
        assert_eq!(hash_token(&t), hash_token(&t));
        assert_ne!(hash_token(&t), t.as_bytes().to_vec());
        assert_eq!(hash_token(&t).len(), 32);
    }

    #[test]
    fn tokens_are_unique() {
        assert_ne!(generate_token(), generate_token());
    }

    #[test]
    fn method_label_bounds_cardinality() {
        for (method, expected) in [
            (Method::GET, "GET"),
            (Method::POST, "POST"),
            (Method::PUT, "PUT"),
            (Method::DELETE, "DELETE"),
        ] {
            assert_eq!(method_label(&method), expected);
        }
        // Every other method, standard or custom, is disallowed as a label
        // value and collapses to the single constant.
        for method in [
            Method::HEAD,
            Method::PATCH,
            Method::OPTIONS,
            Method::TRACE,
            Method::CONNECT,
        ] {
            assert_eq!(method_label(&method), "other");
        }
        assert_eq!(
            method_label(&Method::from_bytes(b"BREW").expect("custom method")),
            "other"
        );
    }

    #[tokio::test]
    async fn unknown_method_on_matched_path_is_counted_as_other() {
        use std::io::{Read as _, Write as _};
        use std::sync::OnceLock;

        static HANDLE: OnceLock<PrometheusHandle> = OnceLock::new();
        let handle = HANDLE.get_or_init(|| {
            PrometheusBuilder::new()
                .install_recorder()
                .expect("install test metrics recorder")
        });

        let app = Router::new()
            .route("/health", get(health))
            .route_layer(middleware::from_fn(track_metrics));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test listener");
        let addr = listener.local_addr().expect("test listener addr");
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        // The blocking client must not run on the async runtime thread that
        // also drives the test server. `BREW` is a custom method token and
        // `PATCH` is a standard method outside the allowed label set; both
        // are disallowed as label values.
        let responses = tokio::task::spawn_blocking(move || {
            ["BREW", "PATCH"]
                .into_iter()
                .map(|method| {
                    let mut stream =
                        std::net::TcpStream::connect(addr).expect("connect to test server");
                    stream
                        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                        .expect("set read timeout");
                    stream
                        .write_all(
                            format!(
                                "{method} /health HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
                            )
                            .as_bytes(),
                        )
                        .expect("write request");
                    let mut response = String::new();
                    stream.read_to_string(&mut response).expect("read response");
                    response
                })
                .collect::<Vec<_>>()
        })
        .await
        .expect("client task");
        server.abort();

        for response in &responses {
            assert!(
                response.contains("405"),
                "expected 405 for disallowed method, got: {response}"
            );
        }
        let rendered = handle.render();
        assert!(
            rendered.contains("cascade_sync_http_requests_total"),
            "expected request counter in exposition, got: {rendered}"
        );
        assert!(
            rendered.contains("method=\"other\""),
            "expected method=\"other\" in exposition, got: {rendered}"
        );
        assert!(
            rendered.contains("path=\"/health\""),
            "expected path=\"/health\" in exposition, got: {rendered}"
        );
        assert!(
            !rendered.contains("BREW"),
            "custom method token must not appear as a label value, got: {rendered}"
        );
        assert!(
            !rendered.contains("method=\"PATCH\""),
            "disallowed method must not appear as a label value, got: {rendered}"
        );
    }
}
