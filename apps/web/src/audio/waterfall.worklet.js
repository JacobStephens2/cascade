// The live waterfall inside the audio thread: one `cascade-sound-wasm`
// instance per node. Loaded as text and handed to `addModule` as a blob, so it
// can import nothing. The module arrives as bytes: a compiled one does not
// reach a worklet in every browser.

/** The engine's output buffer, per side. */
const MAX_FRAMES = 1024;

class WaterfallProcessor extends AudioWorkletProcessor {
  constructor({ processorOptions: { wasm, seed, scene } }) {
    super();
    // Compiling here blocks this thread for a moment, but the node is made
    // before the tap, and the module is small.
    const module = new WebAssembly.Module(wasm);
    this.engine = new WebAssembly.Instance(module).exports;
    this.engine.start(sampleRate, seed[0], seed[1]);
    this.engine.scene(...scene);
    // The engine's memory never grows, so these stay valid. Making them once
    // keeps garbage off the audio thread.
    const { memory, output } = this.engine;
    const [left, right] = [output(), output() + MAX_FRAMES * 4];
    this.left = new Float32Array(memory.buffer, left, MAX_FRAMES);
    this.right = new Float32Array(memory.buffer, right, MAX_FRAMES);
    this.report = false;
    this.stopped = false;
    this.port.onmessage = ({ data }) => {
      if (data.type === "scene") this.engine.scene(...data.scene);
      else if (data.type === "report") this.report = true;
      else if (data.type === "stop") this.stopped = true;
    };
  }

  process(_inputs, [[left, right]]) {
    // Returning false lets the browser drop the node: no more work.
    if (this.stopped) return false;
    const frames = left.length;
    this.engine.render(frames);
    // Browsers ask for 128 at a time; copying by hand allocates nothing.
    for (let i = 0; i < frames; i++) {
      left[i] = this.left[i];
      right[i] = this.right[i];
    }
    if (this.report) {
      this.report = false;
      this.port.postMessage("sounding");
    }
    return true;
  }
}

registerProcessor("cascade-waterfall", WaterfallProcessor);
