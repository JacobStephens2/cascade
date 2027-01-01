import { useCallback, useEffect, useRef, useState } from "react";
import init, { CascadeCore } from "../wasm/cascade_wasm.js";
import wasmUrl from "../wasm/cascade_wasm_bg.wasm?url";
import liveWasmUrl from "../wasm/cascade_sound_wasm.wasm?url";
import workletSource from "../audio/waterfall.worklet.js?raw";
import { eqGains } from "../audio/Equalizer";
import { WebAudioEngine } from "../audio/WebAudioEngine";
import { carryRequests } from "../sync/carrier";
import type { Command, Effect, Snapshot, TimerKind } from "./types";

const SETTINGS_STORAGE_KEY = "cascade.settings.v1";
// Live session (play state + running timer/stopwatch) so a page reload picks
// up where it left off. Separate from settings, which the Rust core owns.
const SESSION_STORAGE_KEY = "cascade.session.v1";
// Lifetime listening-time ledger (a grow-only counter). Its own blob, owned by
// the Rust core — the shell stores the opaque string and hands it back verbatim.
const LISTENING_STORAGE_KEY = "cascade.listening.v1";
// Where this shell kept its device id before the core owned it. Read once, as
// the restore fallback, so an existing server slot carries over.
const LEGACY_DEVICE_KEY = "cascade.device.v1";
// The account blob, owned by the Rust core. Before the core held the account
// this shell stored `{ sessionToken, email }` here; the core reads that shape
// too, so the stored string is passed through unchanged.
const ACCOUNT_STORAGE_KEY = "cascade.account.v1";
// The live waterfall's equalizer. Web only for now, so the core doesn't know it.
const EQ_STORAGE_KEY = "cascade.eq.v1";
const WATERFALL_URL = "/sounds/waterfall.ogg";

/** A stored string, or `""` if there is none or storage is unavailable. */
function readStorage(key: string): string {
  try {
    return localStorage.getItem(key) ?? "";
  } catch {
    return "";
  }
}

function storedEq(): number[] {
  try {
    return eqGains(JSON.parse(readStorage(EQ_STORAGE_KEY) || "[]"));
  } catch {
    return eqGains([]);
  }
}

interface SessionState {
  isPlaying: boolean;
  timerKind: TimerKind;
  totalMs: number;
  elapsedMs: number;
  savedAt: number;
}

interface UseCascadeResult {
  ready: boolean;
  snapshot: Snapshot | null;
  loadError: string | null;
  /** False once the live waterfall was asked for and couldn't run here, so the
   * recording plays in its place. */
  liveWorks: boolean;
  /** Call when the live waterfall looks about to be chosen. */
  expectLive: () => void;
  /** The equalizer's levels in decibels, one for each of `EQ_BANDS`. */
  eq: readonly number[];
  setEq: (gains: number[]) => void;
  /** Dispatches one command. Its request effects are carried like any
   * dispatch's; `keepalive` lets them outlive a closing page. */
  dispatch: (command: Command, options?: DispatchOptions) => void;
}

export interface DispatchOptions {
  keepalive?: boolean;
}

/**
 * Owns the cascade-core WASM instance, the audio engine, the tick loop, and
 * the localStorage-backed settings persistence. The whole app reads from
 * `snapshot` and pushes commands through `dispatch`. Every dispatch, ticks
 * included, hands its request effects to the one carrier, which settles them
 * through this same dispatch.
 */
export function useCascade(): UseCascadeResult {
  const coreRef = useRef<CascadeCore | null>(null);
  const audioRef = useRef<WebAudioEngine | null>(null);
  // Session captured from localStorage at boot (before any dispatch can
  // overwrite it), replayed once the core is ready.
  const pendingSessionRef = useRef<SessionState | null>(null);
  const sessionReplayedRef = useRef(false);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [ready, setReady] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [liveWorks, setLiveWorks] = useState(true);
  const [eq, setEqState] = useState(storedEq);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const audio = new WebAudioEngine(
          { recordingUrl: WATERFALL_URL, wasmUrl: liveWasmUrl, workletSource },
          {
            onStarted: () => dispatchInternal({ type: "platformPlaybackStarted" }),
            onFailed: (message) =>
              dispatchInternal({ type: "platformPlaybackError", message }),
            // Stop counting listening time, then play what still works.
            onLost: () => {
              dispatchInternal({ type: "platformPlaybackPaused" });
              dispatchInternal({ type: "play" });
            },
            onLiveWorks: setLiveWorks,
          },
        );
        audio.setEq(storedEq());
        // Alongside the core, so a tap on a fresh page finds it here.
        audio.warmUp();
        await init({ module_or_path: wasmUrl });
        if (cancelled) return;

        // Capture the live session now, before the persist effect can rewrite it.
        try {
          const sessionJson = localStorage.getItem(SESSION_STORAGE_KEY);
          pendingSessionRef.current = sessionJson
            ? (JSON.parse(sessionJson) as SessionState)
            : null;
        } catch {
          pendingSessionRef.current = null;
        }

        // Boot is one step: a fresh core, then one `restore` carrying the
        // persisted blobs (empty = none) and a fallback device id. The core
        // ignores a missing/incompatible blob and only adopts the fallback id
        // if the listening blob has none.
        coreRef.current = new CascadeCore();
        audioRef.current = audio;
        dispatchInternal({
          type: "restore",
          settingsJson: readStorage(SETTINGS_STORAGE_KEY),
          listeningJson: readStorage(LISTENING_STORAGE_KEY),
          fallbackDeviceId:
            readStorage(LEGACY_DEVICE_KEY) || crypto.randomUUID(),
          accountJson: readStorage(ACCOUNT_STORAGE_KEY),
        });
        audio.prepare();
        setReady(true);
      } catch (err) {
        setLoadError(err instanceof Error ? err.message : String(err));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const runEffects = useCallback((effects: Effect[]) => {
    const audio = audioRef.current;
    if (!audio) return;
    for (const effect of effects) {
      switch (effect.type) {
        case "startPlayback":
          // Reports back through `onStarted` or `onFailed`.
          audio.start(effect.gain);
          break;
        case "pausePlayback":
          audio.pause();
          break;
        case "setSound":
          audio.setSound(effect);
          break;
        case "setPlatformVolume":
          audio.setVolume(effect.gain);
          break;
        case "persistSettings":
          try {
            localStorage.setItem(SETTINGS_STORAGE_KEY, effect.json);
          } catch (err) {
            console.warn("Could not persist settings", err);
          }
          break;
        case "persistListening":
          try {
            localStorage.setItem(LISTENING_STORAGE_KEY, effect.json);
          } catch (err) {
            console.warn("Could not persist listening data", err);
          }
          break;
        case "persistAccount":
          try {
            if (effect.json) localStorage.setItem(ACCOUNT_STORAGE_KEY, effect.json);
            else localStorage.removeItem(ACCOUNT_STORAGE_KEY);
          } catch (err) {
            console.warn("Could not persist the account", err);
          }
          break;
      }
    }
  }, []);

  // `dispatch` from inside async effects needs a stable reference; the
  // exported `dispatch` (below) just delegates.
  const dispatchInternal = useCallback(
    (command: Command, options?: DispatchOptions): void => {
      const core = coreRef.current;
      if (!core) return;
      const updateJson = core.dispatch(JSON.stringify(command));
      const update = JSON.parse(updateJson) as {
        snapshot: Snapshot;
        effects: Effect[];
      };
      setSnapshot(update.snapshot);
      runEffects(update.effects);
      carryRequests(update.effects, (outcome) => dispatchInternal(outcome), options);
    },
    [runEffects],
  );

  const dispatch = useCallback(
    (command: Command, options?: DispatchOptions) =>
      dispatchInternal(command, options),
    [dispatchInternal],
  );

  const expectLive = useCallback(() => audioRef.current?.expectLive(), []);

  const setEq = useCallback((next: number[]) => {
    const gains = eqGains(next);
    setEqState(gains);
    audioRef.current?.setEq(gains);
    try {
      localStorage.setItem(EQ_STORAGE_KEY, JSON.stringify(gains));
    } catch (err) {
      console.warn("Could not persist the equalizer", err);
    }
  }, []);

  // Tick loop. The core decides the cadence (`tickIntervalMs`, 0 = parked);
  // the shell only owns the clock. Restarts only when the interval changes.
  const interval = snapshot?.tickIntervalMs ?? 0;
  useEffect(() => {
    if (!ready || interval <= 0) return;

    let last = performance.now();
    let frame: number;
    const tick = () => {
      const now = performance.now();
      const elapsed = Math.round(now - last);
      if (elapsed >= interval) {
        last = now;
        dispatchInternal({ type: "tick", elapsedMs: elapsed });
      }
      frame = window.setTimeout(tick, interval);
    };
    frame = window.setTimeout(tick, interval);
    return () => window.clearTimeout(frame);
  }, [ready, interval, dispatchInternal]);

  // Media Session: lets macOS route the keyboard's play/pause media key (and
  // Control Center / Now Playing) to the app. The OS decides whether to send
  // "play" or "pause" based on the playbackState we report below.
  const live = snapshot?.sound.live === true && liveWorks;
  useEffect(() => {
    if (!ready || !("mediaSession" in navigator)) return;
    const ms = navigator.mediaSession;
    ms.metadata = new MediaMetadata({
      title: "Cascade",
      artist: live ? "Live waterfall" : "The Falls",
      artwork: [
        { src: "/icon-192.png", sizes: "192x192", type: "image/png" },
        { src: "/icon-512.png", sizes: "512x512", type: "image/png" },
      ],
    });
    ms.setActionHandler("play", () => dispatchInternal({ type: "play" }));
    ms.setActionHandler("pause", () => dispatchInternal({ type: "pause" }));
    ms.setActionHandler("stop", () => dispatchInternal({ type: "pause" }));
    return () => {
      ms.setActionHandler("play", null);
      ms.setActionHandler("pause", null);
      ms.setActionHandler("stop", null);
    };
  }, [ready, live, dispatchInternal]);

  // Keep the OS Now Playing state in sync so the media key toggles correctly.
  useEffect(() => {
    if (!ready || !("mediaSession" in navigator)) return;
    navigator.mediaSession.playbackState = snapshot?.isPlaying
      ? "playing"
      : "paused";
  }, [ready, snapshot?.isPlaying]);

  // Restore the session (running timer/stopwatch + play state) once, after the
  // core is ready. Runs exactly once; the saved blob was captured at boot.
  useEffect(() => {
    if (!ready || sessionReplayedRef.current) return;
    sessionReplayedRef.current = true;
    const r = pendingSessionRef.current;
    pendingSessionRef.current = null;
    if (!r) return;

    // Catch the stopwatch/countdown up for the time the page was gone.
    const offline = Math.max(0, Date.now() - (r.savedAt ?? Date.now()));
    if (r.timerKind === "stopwatch") {
      dispatchInternal({ type: "startStopwatch" });
      dispatchInternal({ type: "tick", elapsedMs: r.elapsedMs + offline });
    } else if (r.timerKind === "sleep" || r.timerKind === "pomodoro") {
      const minutes = Math.max(1, Math.round(r.totalMs / 60000));
      dispatchInternal({
        type: r.timerKind === "sleep" ? "startSleepTimer" : "startPomodoro",
        minutes,
      });
      dispatchInternal({ type: "tick", elapsedMs: r.elapsedMs + offline });
    }
    // Reconcile playback to what it was before the reload.
    dispatchInternal({ type: r.isPlaying ? "play" : "pause" });
  }, [ready, dispatchInternal]);

  // Persist the live session on every change so a reload can resume it.
  useEffect(() => {
    if (!ready || !snapshot) return;
    const t = snapshot.timer;
    const elapsedMs =
      t.kind === "stopwatch"
        ? t.remainingMs
        : t.kind === "sleep" || t.kind === "pomodoro"
          ? Math.max(0, t.totalMs - t.remainingMs)
          : 0;
    const session: SessionState = {
      isPlaying: snapshot.isPlaying,
      timerKind: t.kind,
      totalMs: t.totalMs,
      elapsedMs,
      savedAt: Date.now(),
    };
    try {
      localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(session));
    } catch {
      // Storage full / unavailable — non-fatal.
    }
  }, [ready, snapshot]);

  // Autoplay policy can leave a restored "playing" session suspended until the
  // user interacts. Resume the audio context on a gesture; Safari counts the
  // click, not the pointerdown. Does nothing once sound is running.
  useEffect(() => {
    if (!ready) return;
    const resume = () => audioRef.current?.resumeContext();
    const gestures = ["pointerdown", "click", "keydown"];
    for (const g of gestures) window.addEventListener(g, resume);
    return () => {
      for (const g of gestures) window.removeEventListener(g, resume);
    };
  }, [ready]);

  return {
    ready,
    snapshot,
    loadError,
    liveWorks,
    expectLive,
    eq,
    setEq,
    dispatch,
  };
}
