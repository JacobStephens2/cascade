// The live waterfall inside the audio thread: one `cascade-sound-wasm`
// instance per node. Loaded as text and handed to `addModule` as a blob, so it
// can import nothing. The module arrives as bytes because Safari does not pass
// a compiled WebAssembly.Module into a worklet.
class WaterfallProcessor extends AudioWorkletProcessor {
  constructor({ processorOptions: { wasm, seed, scene } }) {
    super();
    // Compiling here blocks this thread for a moment, but the node is made
    // before the tap, and the module is small.
    const module = new WebAssembly.Module(wasm);
    this.engine = new WebAssembly.Instance(module).exports;
    this.engine.start(sampleRate, seed[0], seed[1]);
    this.engine.scene(...scene);
    this.report = false;
    this.stopped = false;
    this.port.onmessage = ({ data }) => {
      if (data.type === "scene") this.engine.scene(...data.scene);
      else if (data.type === "report") this.report = true;
      else if (data.type === "stop") this.stopped = true;
    };
  }

  process(_inputs, [output]) {
    // Returning false lets the browser drop the node: no more work.
    if (this.stopped) return false;
    const frames = output[0].length;
    this.engine.render(frames);
    const { buffer } = this.engine.memory;
    const start = this.engine.output();
    // Left, then right 1024 samples later.
    for (let side = 0; side < output.length; side++) {
      output[side].set(new Float32Array(buffer, start + side * 4096, frames));
    }
    if (this.report) {
      this.report = false;
      this.port.postMessage("sounding");
    }
    return true;
  }
}

registerProcessor("cascade-waterfall", WaterfallProcessor);
