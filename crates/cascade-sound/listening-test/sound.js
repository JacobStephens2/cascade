// The live waterfall for this page. window.ENGINE is the compiled engine, base64.
const Sound = (() => {
  let ctx, bytes, module, workletReady, live;
  const seed = () => crypto.getRandomValues(new Uint32Array(2));
  const engine = () => (bytes ??= Uint8Array.from(atob(window.ENGINE), (c) => c.charCodeAt(0)));

  function context() {
    if (!ctx) {
      ctx = new (window.AudioContext || window.webkitAudioContext)({ latencyHint: "playback" });
      workletReady = ctx.audioWorklet
        ? ctx.audioWorklet.addModule("worklet.js").then(() => true, () => false)
        : Promise.resolve(false);
    }
    return ctx;
  }

  // Where worklets are not allowed: make half a second at a time and queue it.
  function queued(scene, out) {
    module ??= new WebAssembly.Module(engine());
    const x = new WebAssembly.Instance(module, {}).exports;
    x.start(ctx.sampleRate, ...seed());
    x.scene(...scene);
    let next = 0, on = true;
    const fill = () => {
      if (!on) return;
      while (next < ctx.currentTime + 1.2) {
        const n = 12 * 1024, b = ctx.createBuffer(2, n, ctx.sampleRate), at = x.output() >> 2;
        for (let i = 0; i < n; i += 1024) {
          x.render(1024);
          const m = new Float32Array(x.memory.buffer);
          b.copyToChannel(m.slice(at, at + 1024), 0, i);
          b.copyToChannel(m.slice(at + 1024, at + 2048), 1, i);
        }
        const s = ctx.createBufferSource();
        s.buffer = b;
        s.connect(out);
        next = Math.max(next, ctx.currentTime + 0.05);
        s.start(next);
        next += n / ctx.sampleRate;
      }
      setTimeout(fill, 250);
    };
    fill();
    return { scene: (v) => x.scene(...v), stop: () => (on = false) };
  }

  async function play(scene) {
    const tapped = performance.now();
    context();
    const resumed = ctx.resume();
    const gain = ctx.createGain();
    gain.gain.value = 0;
    const meter = ctx.createAnalyser();
    meter.fftSize = 2048;
    gain.connect(meter).connect(ctx.destination);
    const mine = (live = { gain, meter, dead: false });
    let src;
    if (await workletReady) {
      const node = new AudioWorkletNode(ctx, "waterfall", {
        numberOfInputs: 0, outputChannelCount: [2],
        processorOptions: { bytes: engine(), seed: seed(), scene },
      });
      node.connect(gain);
      src = { scene: (v) => node.port.postMessage(v), stop: () => { node.port.postMessage("stop"); node.disconnect(); } };
    } else src = queued(scene, gain);
    mine.src = src;
    if (mine.dead) return src.stop();
    await resumed;
    gain.gain.linearRampToValueAtTime(1, ctx.currentTime + 0.25);
    const buf = new Float32Array(2048);
    return new Promise((done) => {
      const look = () => {
        meter.getFloatTimeDomainData(buf);
        if (buf.some((v) => Math.abs(v) > 1e-4)) done(performance.now() - tapped);
        else if (performance.now() - tapped < 8000 && !mine.dead) setTimeout(look, 4);
        else done(null);
      };
      look();
    });
  }

  function stop() {
    if (!live) return;
    const l = live;
    live = null;
    l.dead = true;
    l.gain.gain.cancelScheduledValues(0);
    l.gain.gain.setTargetAtTime(0, ctx.currentTime, 0.08);
    setTimeout(() => { l.src?.stop(); l.gain.disconnect(); }, 500);
  }

  const scene = (v) => live?.src?.scene(v);
  return { play, stop, scene, context, get on() { return !!live; } };
})();
