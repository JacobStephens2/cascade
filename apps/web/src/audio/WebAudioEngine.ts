import { Equalizer, FLAT, makeLimiter } from "./Equalizer.ts";
import { equalPowerLevels, rampThrough } from "./fade.ts";
import { LiveWaterfall } from "./LiveWaterfall.ts";
import type { LiveWaterfallFiles, Scene } from "./LiveWaterfall.ts";
import { Recording } from "./Recording.ts";

const FADE_MS = 400;
/** From one waterfall to the other, mid-play. */
const CROSSFADE_MS = 800;

/** What to play: the live waterfall set by its scene, or the recording. */
export interface SoundChoice extends Scene {
  live: boolean;
}

export interface EngineFiles extends LiveWaterfallFiles {
  recordingUrl: string;
}

export interface EngineEvents {
  /** Sound is really running, after a `start` or a change of source. */
  onStarted(): void;
  /** Nothing can play; the engine has stopped. */
  onFailed(message: string): void;
  /** The sound died by itself. `start` again to play what still works. */
  onLost(): void;
  /** Whether the live waterfall works here. Until it does, its place is taken
   * by the recording. */
  onLiveWorks(works: boolean): void;
}

type Source = Pick<LiveWaterfall | Recording, "start" | "stop">;

/**
 * Web Audio playback engine. The cascade-core never touches this — it just
 * tells us, via `Effect`s, when to start / pause / set volume and which sound
 * to use, and hands us the final output gain (0–1, mute and curve already
 * applied). We own the AudioContext, the two sources, and the fade ramps.
 *
 * The context runs only while something plays. Suspended, it costs no CPU.
 */
export class WebAudioEngine {
  private readonly live: LiveWaterfall;
  private readonly recording: Recording;
  private readonly events: EngineEvents;
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  /** Between the live waterfall and `master`; the recording goes past it. */
  private eq: Equalizer | null = null;
  private eqGains: readonly number[] = FLAT;
  private level = 0;
  private playing = false;
  private choice: SoundChoice = { live: false, height: 0.5, distance: 0.5, rain: 0 };
  private liveWorks = true;
  /** The source being heard, or the last one heard. */
  private current: { source: Source; gain: GainNode } | null = null;
  /** Counts requests, so an overtaken one can tell and bow out. */
  private turn = 0;
  private halting: ReturnType<typeof setTimeout> | undefined;

  constructor(files: EngineFiles, events: EngineEvents) {
    this.events = events;
    this.live = new LiveWaterfall(files);
    this.recording = new Recording(files.recordingUrl);
    this.live.onLost = () => this.loseLive();
  }

  /** Fetch the live waterfall's small engine, before the choice is known. */
  warmUp(): void {
    // A failure shows, and is retried, when the engine is needed.
    this.live.load().catch(() => {});
  }

  /** The live waterfall may be chosen any moment now: do the slow part. */
  expectLive(): void {
    if (this.useLive || !this.liveWorks) return;
    void (async () => {
      try {
        await this.live.install(this.open().ctx);
      } catch {
        // Shows, and is retried, if it is chosen.
      }
    })();
  }

  /** Make the chosen sound ready ahead of the tap. */
  prepare(): void {
    if (this.playing) return;
    if (!this.useLive) {
      this.recording.keep().catch(() => {});
      return;
    }
    void (async () => {
      try {
        const { ctx, eq } = this.open();
        await this.live.prepare(ctx, eq.input);
      } catch {
        // `start` tries again and falls back if it must.
      }
      if (!this.useLive) this.live.stop();
    })();
  }

  setSound(choice: SoundChoice): void {
    const switched = choice.live !== this.choice.live;
    this.choice = choice;
    if (choice.live) this.live.setScene(choice);
    if (!switched) return;

    if (choice.live) {
      this.recording.cancel();
      this.setLiveWorks(true); // Asked for again, so give it another try.
    }
    if (this.playing) {
      void this.bring();
      return;
    }
    if (choice.live) this.recording.release();
    else this.live.stop();
    this.prepare();
  }

  /** Call in the tap itself: Safari only lets a tap start sound. */
  start(gain: number): void {
    this.level = gain;
    this.playing = true;
    clearTimeout(this.halting);
    void this.bring();
  }

  pause(): void {
    if (!this.playing) return;
    this.playing = false;
    this.turn++;
    if (!this.ctx) return;
    this.rampMaster(0, FADE_MS);
    // Stop once the fade is over, so nothing keeps running silently.
    this.halting = setTimeout(() => this.halt(), FADE_MS + 50);
  }

  setVolume(gain: number): void {
    this.level = gain;
    if (this.playing) this.rampMaster(gain, 80);
  }

  /** Shape the live waterfall's tone: decibels for each of `EQ_BANDS`. */
  setEq(gains: readonly number[]): void {
    this.eqGains = gains;
    this.eq?.set(gains);
  }

  /**
   * Resume the AudioContext if it isn't running. On a page reload the
   * browser's autoplay policy can leave a restored "playing" session silent
   * until the user interacts; calling this from a gesture lets the waiting
   * `start` finish. Safe to call when idle.
   */
  resumeContext(): void {
    if (!this.playing || !this.ctx || this.ctx.state === "running") return;
    // Still blocked: the next gesture tries again.
    this.ctx.resume().catch(() => {});
  }

  private get useLive(): boolean {
    return this.choice.live && this.liveWorks;
  }

  private open(): { ctx: AudioContext; master: GainNode; eq: Equalizer } {
    if (!this.ctx || !this.master || !this.eq) {
      this.ctx = new AudioContext();
      this.master = this.ctx.createGain();
      this.master.gain.value = 0;
      this.master.connect(makeLimiter(this.ctx, this.ctx.destination));
      this.eq = new Equalizer(this.ctx, this.master, this.eqGains);
      // A browser that knows this site may start a context by itself.
      if (!this.playing) this.ctx.suspend().catch(() => {});
    }
    return { ctx: this.ctx, master: this.master, eq: this.eq };
  }

  /** Resolves when the context renders, however long autoplay rules hold it. */
  private async running(ctx: AudioContext): Promise<void> {
    try {
      await ctx.resume();
    } catch {
      // Refused for now, for example during a call.
    }
    if (ctx.state === "running") return;
    await new Promise<void>((resolve) => {
      const check = () => {
        if (ctx.state !== "running") return;
        ctx.removeEventListener("statechange", check);
        resolve();
      };
      ctx.addEventListener("statechange", check);
    });
  }

  /** Bring in the chosen source, over whatever is playing now. */
  private async bring(): Promise<void> {
    const turn = ++this.turn;
    const overtaken = () => turn !== this.turn;
    let running: Promise<void> | null = null;
    for (;;) {
      const source: Source = this.useLive ? this.live : this.recording;
      try {
        const { ctx, master, eq } = this.open();
        running ??= this.running(ctx);
        // Ready by the time autoplay rules let the context run.
        if (source === this.recording) this.recording.load(ctx).catch(() => {});
        await running;
        if (overtaken()) {
          this.tidy(source);
          return;
        }
        const out = source === this.live ? eq.input : master;
        const gain = await source.start(ctx, out);
        if (overtaken()) {
          // Paused meanwhile: a loop that never sounded must not wait around.
          if (!this.playing && !this.current) this.recording.stop();
          this.tidy(source);
          return;
        }
        this.crossTo(source, gain);
        this.events.onStarted();
        return;
      } catch (err) {
        if (overtaken()) return;
        if (source === this.live) {
          console.warn("Live waterfall unavailable, using the recording", err);
          this.live.stop();
          this.setLiveWorks(false);
          continue;
        }
        this.playing = false;
        this.halt();
        this.events.onFailed(err instanceof Error ? err.message : String(err));
        return;
      }
    }
  }

  private crossTo(source: Source, gain: GainNode): void {
    const now = this.ctx!.currentTime;
    const before = this.current;
    this.current = { source, gain };
    this.rampMaster(this.level, FADE_MS);
    if (!before || before.source === source) {
      gain.gain.cancelScheduledValues(now);
      gain.gain.value = 1;
      return;
    }
    const fade = (param: AudioParam, to: number) =>
      rampThrough(param, now, equalPowerLevels(param.value, to), CROSSFADE_MS);
    fade(gain.gain, 1);
    fade(before.gain.gain, 0);
    setTimeout(() => this.tidy(before.source), CROSSFADE_MS + 50);
  }

  /** Stop a source unless it is the one playing or about to. */
  private tidy(source: Source): void {
    const next: Source = this.useLive ? this.live : this.recording;
    if (source === next || source === this.current?.source) return;
    if (source === this.recording) this.recording.release();
    else source.stop();
  }

  /** Everything off. The live waterfall keeps its node for the next tap. */
  private halt(): void {
    this.recording.stop();
    if (!this.useLive) this.live.stop();
    this.current = null;
    this.ctx?.suspend().catch(() => {});
  }

  private loseLive(): void {
    if (this.current?.source !== this.live) return; // `start` makes a new one.
    this.current = null;
    this.setLiveWorks(false);
    if (this.playing) this.events.onLost();
  }

  private setLiveWorks(works: boolean): void {
    if (works === this.liveWorks) return;
    this.liveWorks = works;
    this.events.onLiveWorks(works);
  }

  private rampMaster(target: number, fadeMs: number): void {
    if (!this.ctx || !this.master) return;
    const level = Number.isFinite(target) ? target : 0;
    rampThrough(this.master.gain, this.ctx.currentTime, [level], fadeMs);
  }
}
