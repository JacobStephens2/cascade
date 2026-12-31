// Plays the live waterfall. The engine's bytes arrive with the node.
class Waterfall extends AudioWorkletProcessor {
  constructor(o) {
    super();
    const { bytes, seed, scene } = o.processorOptions;
    this.x = new WebAssembly.Instance(new WebAssembly.Module(bytes), {}).exports;
    this.x.start(sampleRate, seed[0], seed[1]);
    this.x.scene(...scene);
    this.on = true;
    this.port.onmessage = ({ data }) => {
      if (data === "stop") this.on = false;
      else this.x.scene(...data);
    };
  }
  process(_, [out]) {
    if (!this.on) return false;
    const n = out[0].length, at = this.x.output() >> 2;
    this.x.render(n);
    const mem = new Float32Array(this.x.memory.buffer);
    out[0].set(mem.subarray(at, at + n));
    if (out[1]) out[1].set(mem.subarray(at + 1024, at + 1024 + n));
    return true;
  }
}
registerProcessor("waterfall", Waterfall);
