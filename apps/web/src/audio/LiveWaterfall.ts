/** The live waterfall's sliders, each 0–1. */
export interface Scene {
  height: number;
  distance: number;
  rain: number;
}

export interface LiveWaterfallFiles {
  /** Where `cascade-sound-wasm` is served. */
  wasmUrl: string;
  /** The source of `waterfall.worklet.js`. */
  workletSource: string;
}

/** How long a running context may take to give the first sound. */
const START_LIMIT_MS = 4000;

const slidersOf = (s: Scene) => [s.height, s.distance, s.rain];

/**
 * The waterfall made as you listen, by `cascade-sound` in an AudioWorklet.
 * `load` and `prepare` do everything slow ahead of the tap; a prepared node in
 * a suspended context costs nothing until the context runs.
 */
export class LiveWaterfall {
  /** Called if the sound dies after it started. */
  onLost: () => void = () => {};

  private readonly files: LiveWaterfallFiles;
  private wasm: Promise<ArrayBuffer> | null = null;
  private module: Promise<void> | null = null;
  private node: AudioWorkletNode | null = null;
  private gain: GainNode | null = null;
  private scene: Scene = { height: 0.5, distance: 0.5, rain: 0 };
  private started = false;
  /** Settles the `start` in progress. */
  private waiting: { resolve(): void; reject(err: Error): void } | null = null;

  constructor(files: LiveWaterfallFiles) {
    this.files = files;
  }

  /** Fetch the engine. Small, and safe to call before any context exists. */
  load(): Promise<ArrayBuffer> {
    this.wasm ??= this.fetchWasm().catch((err) => {
      this.wasm = null; // Try again next time.
      throw err;
    });
    return this.wasm;
  }

  private async fetchWasm(): Promise<ArrayBuffer> {
    const response = await fetch(this.files.wasmUrl);
    if (!response.ok) {
      throw new Error(`failed to fetch ${this.files.wasmUrl}: ${response.status}`);
    }
    return response.arrayBuffer();
  }

  /** Bring the code into `ctx`: the slow part of `prepare`. */
  async install(ctx: AudioContext): Promise<void> {
    if (!ctx.audioWorklet) throw new Error("AudioWorklet is not available");
    await this.load();
    this.module ??= this.addModule(ctx).catch((err) => {
      this.module = null;
      throw err;
    });
    await this.module;
  }

  /** Get a node ready in `ctx`, routed to `out` but silent. */
  async prepare(ctx: AudioContext, out: AudioNode): Promise<void> {
    await this.install(ctx);
    const wasm = await this.load();
    if (this.node) return;

    const node = new AudioWorkletNode(ctx, "cascade-waterfall", {
      numberOfInputs: 0,
      outputChannelCount: [2],
      processorOptions: {
        wasm,
        seed: crypto.getRandomValues(new Uint32Array(2)),
        scene: slidersOf(this.scene),
      },
    });
    node.onprocessorerror = () => this.fail(node);
    node.port.onmessage = ({ data }) => {
      if (data !== "sounding" || node !== this.node) return;
      this.started = true;
      this.waiting?.resolve();
      this.waiting = null;
    };
    this.gain = ctx.createGain();
    this.gain.gain.value = 0;
    node.connect(this.gain).connect(out);
    this.node = node;
  }

  private async addModule(ctx: AudioContext): Promise<void> {
    const url = URL.createObjectURL(
      new Blob([this.files.workletSource], { type: "text/javascript" }),
    );
    try {
      await ctx.audioWorklet.addModule(url);
    } finally {
      URL.revokeObjectURL(url);
    }
  }

  /**
   * Resolves once the audio thread has rendered a block. `ctx` must be
   * running. The returned node is this source's own level, for fading.
   */
  async start(ctx: AudioContext, out: AudioNode): Promise<GainNode> {
    // The engine first: a slow network must not count as a broken worklet.
    await this.load();
    let timer: ReturnType<typeof setTimeout> | undefined;
    const limit = new Promise<never>((_, reject) => {
      timer = setTimeout(
        () => reject(new Error("the live waterfall gave no sound")),
        START_LIMIT_MS,
      );
    });
    try {
      await Promise.race([this.hearFirstBlock(ctx, out), limit]);
      return this.gain!;
    } finally {
      clearTimeout(timer);
    }
  }

  private async hearFirstBlock(ctx: AudioContext, out: AudioNode): Promise<void> {
    await this.prepare(ctx, out);
    await new Promise<void>((resolve, reject) => {
      const earlier = this.waiting;
      this.waiting = {
        resolve: () => (earlier?.resolve(), resolve()),
        reject: (err) => (earlier?.reject(err), reject(err)),
      };
      this.node!.port.postMessage({ type: "report" });
    });
  }

  setScene(scene: Scene): void {
    this.scene = scene;
    this.node?.port.postMessage({ type: "scene", scene: slidersOf(scene) });
  }

  /** End the node for good; the next `prepare` makes a new waterfall. */
  stop(): void {
    this.node?.port.postMessage({ type: "stop" });
    this.node?.disconnect();
    this.gain?.disconnect();
    this.node = null;
    this.gain = null;
    this.started = false;
    this.waiting?.reject(new Error("the live waterfall was stopped"));
    this.waiting = null;
  }

  private fail(node: AudioWorkletNode): void {
    if (node !== this.node) return;
    // A `start` in progress hears about it from `stop` instead.
    const lost = this.started && !this.waiting;
    this.stop();
    if (lost) this.onLost();
  }
}
