//! Magic-link delivery.
//!
//! In production this sends through SMTP (credentials from the environment). In
//! development, or when SMTP isn't configured, it falls back to logging the
//! link so the flow is exercisable without a mail server.

use anyhow::Context;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

#[derive(Clone)]
pub enum Mailer {
    Smtp {
        transport: AsyncSmtpTransport<Tokio1Executor>,
        from: String,
    },
    /// No SMTP configured — log the link instead of sending it.
    LogOnly,
    /// Test double: every send fails, as a broken SMTP server would.
    #[cfg(test)]
    Failing,
}

impl Mailer {
    /// Build an SMTP mailer from explicit settings, or a log-only mailer if
    /// `host` is empty.
    pub fn from_settings(
        host: &str,
        port: u16,
        username: &str,
        password: &str,
        from: &str,
    ) -> anyhow::Result<Self> {
        if host.is_empty() {
            tracing::warn!("SMTP_HOST not set — magic links will be logged, not emailed");
            return Ok(Mailer::LogOnly);
        }
        let creds = Credentials::new(username.to_string(), password.to_string());
        // Port 465 is implicit TLS (SMTPS); 587 (submission) and anything else
        // negotiate TLS via STARTTLS after a plaintext greeting. Using the wrong
        // one yields "received corrupt message of type InvalidContentType".
        let builder = if port == 465 {
            AsyncSmtpTransport::<Tokio1Executor>::relay(host).context("invalid SMTP host")?
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
                .context("invalid SMTP host")?
        };
        let transport = builder.port(port).credentials(creds).build();
        Ok(Mailer::Smtp {
            transport,
            from: from.to_string(),
        })
    }

    /// Send a sign-in link to `to`. `link` is the full URL; `token` is the bare
    /// code from that URL, offered separately so it can be copied without the
    /// surrounding URL (which some mail clients render in copy-unfriendly ways).
    pub async fn send_login_link(&self, to: &str, link: &str, token: &str) -> anyhow::Result<()> {
        match self {
            #[cfg(test)]
            Mailer::Failing => Err(anyhow::anyhow!("test mailer always fails")),
            Mailer::LogOnly => {
                tracing::info!(%to, %link, "magic link (log-only mailer)");
                Ok(())
            }
            Mailer::Smtp { transport, from } => {
                // Three ways to use this, in order of convenience: click the link
                // (works in the browser and on devices set up to open the app);
                // paste the whole link into the app's box; or paste just the code.
                // The web, Android, and Apple apps all accept either a full link
                // or a bare token in "paste the sign-in link".
                let body = format!(
                    "Hi,\n\nClick to sign in to Cascade and sync your listening time:\n\n{link}\n\n\
                     If that doesn't open the app, open Cascade yourself and paste the whole \
                     link above into the \"paste the sign-in link\" box — or paste just this code:\n\n\
                     {token}\n\n\
                     This link expires in 15 minutes and can only be used once. \
                     If you didn't request it, you can ignore this email.\n\n— Cascade"
                );
                let email = Message::builder()
                    .from(from.parse().context("invalid From address")?)
                    .to(to.parse().context("invalid recipient address")?)
                    .subject("Your Cascade sign-in link")
                    .body(body)
                    .context("could not build email")?;
                transport.send(email).await.context("SMTP send failed")?;
                Ok(())
            }
        }
    }
}
