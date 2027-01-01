/**
 * Holds the offline copy. Raise the number if the file at the URL changes:
 * the URL itself never does.
 */
export const RECORDING_CACHE = "cascade-recording-v1";

/**
 * The recorded waterfall: one long file, looped.
 *
 * The page keeps the offline copy itself instead of listing the file in the
 * service worker's precache. The worker cannot know which sound was chosen, so
 * it would fetch 9 MB for people on the live waterfall, and for everyone else
 * it would download a second copy alongside the first Play.
 *
 * Looping is `AudioBufferSourceNode.loop = true` on the decoded buffer. With
 * an OGG Vorbis source that needs no encoder padding (MP3 has it).
 */
export class Recording {
  private readonly url: string;
  private download: { bytes: Promise<ArrayBuffer>; abort: AbortController } | null =
    null;
  private wanted = false;
  private buffer: Promise<AudioBuffer> | null = null;
  private source: AudioBufferSourceNode | null = null;
  private gain: GainNode | null = null;

  constructor(url: string) {
    this.url = url;
  }

  /** Save the file on the device ahead of the first Play, if it isn't yet. */
  async keep(): Promise<void> {
    // Without storage the bytes would have to wait in memory. Leave it to Play.
    if (!("caches" in globalThis)) return;
    this.wanted = true;
    if (this.download || this.buffer || (await this.saved())) return;
    if (this.wanted) await this.fetchBytes();
  }

  /** Drop a download nobody wants any more. */
  cancel(): void {
    this.wanted = false;
    this.download?.abort.abort();
    this.download = null;
  }

  /** Decode the file, which takes seconds on a phone. `ctx` need not run. */
  load(ctx: AudioContext): Promise<AudioBuffer> {
    this.buffer ??= this.decode(ctx).catch((err) => {
      this.buffer = null; // Try again next time.
      throw err;
    });
    return this.buffer;
  }

  /** Resolves once the loop is running in `ctx`, which must be running. */
  async start(ctx: AudioContext, out: AudioNode): Promise<GainNode> {
    const buffer = await this.load(ctx);
    if (this.source && this.gain) return this.gain;

    this.gain = ctx.createGain();
    this.gain.gain.value = 0;
    this.gain.connect(out);
    this.source = ctx.createBufferSource();
    this.source.buffer = buffer;
    this.source.loop = true;
    this.source.connect(this.gain);
    this.source.start();
    return this.gain;
  }

  /** Buffer sources are one-shot: the next `start` plays from the top. */
  stop(): void {
    this.source?.stop();
    this.source?.disconnect();
    this.gain?.disconnect();
    this.source = null;
    this.gain = null;
  }

  /** Let go of the decoded sound, some 280 MB. */
  release(): void {
    this.stop();
    this.buffer = null;
  }

  private async decode(ctx: AudioContext): Promise<AudioBuffer> {
    this.wanted = true;
    let bytes: ArrayBuffer;
    if (this.download) {
      bytes = await this.download.bytes;
    } else {
      const saved = await this.saved();
      if (!this.wanted) throw new Error("the recording is no longer wanted");
      bytes = await (saved ? saved.arrayBuffer() : this.fetchBytes());
    }
    try {
      // This takes the bytes away, so nothing holds them afterwards.
      return await ctx.decodeAudioData(bytes);
    } catch (err) {
      // A damaged copy would fail every Play from now on. Fetch a new one.
      await this.forget();
      throw err;
    }
  }

  private async forget(): Promise<void> {
    try {
      await (await caches.open(RECORDING_CACHE)).delete(this.url);
    } catch {
      // No storage, so no copy.
    }
  }

  private async saved(): Promise<Response | undefined> {
    try {
      return await (await caches.open(RECORDING_CACHE)).match(this.url);
    } catch {
      return undefined; // No storage here, as in some private windows.
    }
  }

  private fetchBytes(): Promise<ArrayBuffer> {
    if (this.download) return this.download.bytes;
    const abort = new AbortController();
    const mine = { abort, bytes: this.fetchAndSave(abort.signal) };
    this.download = mine;
    const done = () => {
      if (this.download === mine) this.download = null;
    };
    mine.bytes.then(done, done);
    return mine.bytes;
  }

  private async fetchAndSave(signal: AbortSignal): Promise<ArrayBuffer> {
    const response = await fetch(this.url, { signal });
    if (!response.ok) {
      throw new Error(`failed to fetch ${this.url}: ${response.status}`);
    }
    const headers = {
      "content-type": response.headers.get("content-type") ?? "audio/ogg",
    };
    const bytes = await response.arrayBuffer();
    // A Response copies the bytes, so playing can go ahead of the saving.
    void this.save(new Response(bytes, { headers }));
    return bytes;
  }

  private async save(copy: Response): Promise<void> {
    try {
      await (await caches.open(RECORDING_CACHE)).put(this.url, copy);
    } catch {
      // Storage full or unavailable: it still plays, just not offline.
    }
  }
}
