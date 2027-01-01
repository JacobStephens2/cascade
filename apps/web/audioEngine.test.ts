import assert from "node:assert/strict";
import { afterEach, beforeEach, mock, test } from "node:test";

const { WebAudioEngine } = await import("./src/audio/WebAudioEngine.ts");
const { equalPowerLevels } = await import("./src/audio/fade.ts");

// ---- A stand-in for the browser: just enough Web Audio to watch the engine.

class FakeParam {
  value = 0;
  cancelScheduledValues() {}
  setValueAtTime(v: number) {
    this.value = v;
  }
  linearRampToValueAtTime(v: number) {
    this.value = v;
  }
  setTargetAtTime(v: number) {
    this.value = v;
  }
}

class FakeNode {
  gain = new FakeParam();
  frequency = new FakeParam();
  Q = new FakeParam();
  to: unknown = null;
  connect<T>(to: T): T {
    this.to = to;
    return to;
  }
  disconnect() {}
}

class FakeLoop extends FakeNode {
  running = false;
  start() {
    this.running = true;
    loops.push(this);
  }
  stop() {
    this.running = false;
  }
}

class FakeContext extends EventTarget {
  state = "suspended";
  currentTime = 0;
  destination = new FakeNode();
  audioWorklet: { addModule(): Promise<void> } | undefined = {
    addModule: async () => void installed++,
  };
  constructor() {
    super();
    context = this;
    if (!hasWorklet) this.audioWorklet = undefined;
  }
  async resume() {
    if (!mayPlay) await new Promise<void>((r) => (allow = r));
    this.state = "running";
    this.dispatchEvent(new Event("statechange"));
  }
  async suspend() {
    this.state = "suspended";
  }
  createGain() {
    return new FakeNode();
  }
  createBiquadFilter() {
    const filter = new FakeNode();
    filters.push(filter);
    return filter;
  }
  createWaveShaper() {
    return new FakeNode();
  }
  createBufferSource() {
    return new FakeLoop();
  }
  async decodeAudioData() {
    decoded++;
    return {};
  }
}

/** A worklet node that answers "report" the way the real processor does. */
class FakeWorkletNode extends FakeNode {
  onprocessorerror: (() => void) | null = null;
  stopped = false;
  scenes: number[][] = [];
  port = {
    onmessage: null as ((e: { data: unknown }) => void) | null,
    postMessage: (m: { type: string; scene?: number[] }) => {
      if (m.type === "stop") this.stopped = true;
      if (m.type === "scene") this.scenes.push(m.scene!);
      if (m.type !== "report") return;
      if (workletBreaks) this.onprocessorerror?.();
      else if (!workletSilent) this.port.onmessage?.({ data: "sounding" });
    },
  };
  constructor() {
    super();
    worklets.push(this);
  }
}

let context: FakeContext | null;
let loops: FakeLoop[];
let worklets: FakeWorkletNode[];
let filters: FakeNode[];
let fetched: string[];
let decoded: number;
let installed: number;
let hasWorklet: boolean;
let workletBreaks: boolean;
let workletSilent: boolean;
let mayPlay: boolean;
let allow: () => void;
let recordingArrives: Promise<void>;
let recordingStatus: number;

function makeEngine() {
  const seen: string[] = [];
  const engine = new WebAudioEngine(
    { recordingUrl: "/falls.ogg", wasmUrl: "/live.wasm", workletSource: "" },
    {
      onStarted: () => seen.push("started"),
      onFailed: (message) => seen.push(`failed: ${message}`),
      onLost: () => seen.push("lost"),
      onLiveWorks: (works) => seen.push(works ? "live works" : "no live"),
    },
  );
  return { engine, seen };
}

const live = { live: true, height: 0.5, distance: 0.5, rain: 0 };
const recording = { ...live, live: false };

/** Let promises settle; timers stay under the test's control. */
async function settle() {
  for (let i = 0; i < 100; i++) await Promise.resolve();
}

beforeEach(() => {
  mock.timers.enable({ apis: ["setTimeout"] });
  mock.method(console, "warn", () => {});
  context = null;
  loops = [];
  worklets = [];
  filters = [];
  fetched = [];
  decoded = 0;
  installed = 0;
  hasWorklet = true;
  workletBreaks = false;
  workletSilent = false;
  mayPlay = true;
  recordingArrives = Promise.resolve();
  recordingStatus = 200;
  Object.assign(globalThis, {
    AudioContext: FakeContext,
    AudioWorkletNode: FakeWorkletNode,
    fetch: async (url: string, init?: { signal?: AbortSignal }) => {
      fetched.push(url);
      const ogg = url.endsWith(".ogg");
      if (ogg) {
        await Promise.race([
          recordingArrives,
          new Promise((_, reject) =>
            init?.signal?.addEventListener("abort", () =>
              reject(new Error("aborted")),
            ),
          ),
        ]);
      }
      const status = ogg ? recordingStatus : 200;
      return {
        ok: status === 200,
        status,
        headers: new Headers(),
        arrayBuffer: async () => new ArrayBuffer(8),
      };
    },
  });
});

afterEach(() => {
  mock.timers.reset();
  mock.restoreAll();
});

test("choosing live never fetches the recording", async () => {
  const { engine, seen } = makeEngine();
  engine.setSound(live);
  engine.prepare();
  await settle();
  engine.start(0.4);
  await settle();
  assert.deepEqual(seen, ["started"]);
  assert.deepEqual(new Set(fetched), new Set(["/live.wasm"]));
  assert.equal(loops.length, 0);
});

test("the recording plays without waking the live waterfall", async () => {
  const { engine, seen } = makeEngine();
  engine.prepare();
  engine.start(0.4);
  await settle();
  assert.deepEqual(seen, ["started"]);
  assert.deepEqual(fetched, ["/falls.ogg"]);
  assert.equal(loops[0].running, true);
  assert.equal(worklets.length, 0);
});

test("live is ready before the tap, in a context that isn't running", async () => {
  const { engine, seen } = makeEngine();
  engine.setSound(live);
  await settle();
  assert.equal(worklets.length, 1);
  assert.equal(context!.state, "suspended");
  assert.deepEqual(seen, []);
});

test("nothing is reported started while autoplay rules hold the sound back", async () => {
  mayPlay = false;
  const { engine, seen } = makeEngine();
  engine.setSound(live);
  engine.start(0.4);
  await settle();
  assert.deepEqual(seen, []);
  allow();
  await settle();
  assert.deepEqual(seen, ["started"]);
});

test("the recording is decoded while autoplay rules hold it back", async () => {
  mayPlay = false;
  const { engine, seen } = makeEngine();
  engine.start(0.4);
  await settle();
  assert.equal(decoded, 1);
  assert.equal(loops.length, 0);
  assert.deepEqual(seen, []);
  allow();
  await settle();
  assert.equal(loops[0].running, true);
  assert.equal(decoded, 1);
});

test("reaching for the switch readies live and leaves the recording alone", async () => {
  const { engine, seen } = makeEngine();
  engine.start(0.4);
  await settle();
  engine.expectLive();
  engine.expectLive();
  await settle();
  assert.equal(installed, 1);
  assert.equal(worklets.length, 0);
  assert.equal(loops[0].running, true);
  engine.setSound(live);
  await settle();
  assert.equal(installed, 1);
  assert.deepEqual(seen, ["started", "started"]);
});

test("reaching for the switch while stopped starts nothing", async () => {
  const { engine, seen } = makeEngine();
  engine.expectLive();
  await settle();
  assert.equal(context!.state, "suspended");
  assert.equal(worklets.length, 0);
  assert.deepEqual(seen, []);
});

test("a pause while loading wins: no sound, nothing reported", async () => {
  let arrive = () => {};
  recordingArrives = new Promise((r) => (arrive = r));
  const { engine, seen } = makeEngine();
  engine.start(0.4);
  await settle();
  engine.pause();
  mock.timers.tick(1000);
  arrive();
  await settle();
  assert.deepEqual(seen, []);
  assert.ok(!loops.some((loop) => loop.running));
  assert.equal(context!.state, "suspended");
});

test("pausing suspends the context, and Play picks the same waterfall up", async () => {
  const { engine, seen } = makeEngine();
  engine.setSound(live);
  engine.start(0.4);
  await settle();
  engine.pause();
  assert.equal(context!.state, "running", "fading out");
  mock.timers.tick(1000);
  assert.equal(context!.state, "suspended");
  engine.start(0.4);
  await settle();
  assert.deepEqual(seen, ["started", "started"]);
  assert.equal(worklets.length, 1);
});

test("switching mid-play overlaps the two, then ends the old one", async () => {
  const { engine } = makeEngine();
  engine.start(0.4);
  await settle();
  engine.setSound(live);
  await settle();
  assert.equal(loops[0].running, true, "still fading out");
  mock.timers.tick(1000);
  assert.equal(loops[0].running, false);

  engine.setSound(recording);
  await settle();
  assert.equal(loops[1].running, true);
  assert.equal(worklets[0].stopped, false, "still fading out");
  mock.timers.tick(1000);
  assert.equal(worklets[0].stopped, true);
});

test("switching there and back during the crossfade keeps what is chosen", async () => {
  const { engine } = makeEngine();
  engine.setSound(live);
  engine.start(0.4);
  await settle();
  engine.setSound(recording);
  await settle();
  engine.setSound(live);
  await settle();
  mock.timers.tick(2000);
  assert.equal(worklets[0].stopped, false);
  assert.equal(loops[0].running, false);
});

test("choosing live while the recording downloads drops it and plays at once", async () => {
  recordingArrives = new Promise(() => {});
  const { engine, seen } = makeEngine();
  engine.start(0.4);
  await settle();
  engine.setSound(live);
  await settle();
  assert.deepEqual(seen, ["started"]);
  assert.equal(loops.length, 0);
});

test("switching to the recording while stopped ends the live waterfall", async () => {
  const { engine } = makeEngine();
  engine.setSound(live);
  await settle();
  engine.setSound(recording);
  await settle();
  assert.equal(worklets[0].stopped, true);
});

for (const [why, spoil] of [
  ["there is no AudioWorklet", () => (hasWorklet = false)],
  ["the worklet breaks", () => (workletBreaks = true)],
  ["the worklet stays silent", () => (workletSilent = true)],
] as const) {
  test(`the recording takes over when ${why}`, async () => {
    spoil();
    const { engine, seen } = makeEngine();
    engine.setSound(live);
    engine.start(0.4);
    await settle();
    mock.timers.tick(5000);
    await settle();
    assert.deepEqual(seen, ["no live", "started"]);
    assert.equal(loops[0].running, true);
  });
}

test("a live waterfall that dies mid-play says so, then the recording plays", async () => {
  const { engine, seen } = makeEngine();
  engine.setSound(live);
  engine.start(0.4);
  await settle();
  worklets[0].onprocessorerror!();
  assert.deepEqual(seen, ["started", "no live", "lost"]);
  engine.start(0.4);
  await settle();
  assert.deepEqual(seen.at(-1), "started");
  assert.equal(loops[0].running, true);
});

test("a recording that can't be fetched is reported and stops the engine", async () => {
  recordingStatus = 404;
  const { engine, seen } = makeEngine();
  engine.start(0.4);
  await settle();
  assert.deepEqual(seen, ["failed: failed to fetch /falls.ogg: 404"]);
  assert.equal(context!.state, "suspended");
});

test("moving a slider reaches the waterfall that is playing", async () => {
  const { engine } = makeEngine();
  engine.setSound(live);
  await settle();
  engine.setSound({ ...live, rain: 1 });
  assert.deepEqual(worklets[0].scenes.at(-1), [0.5, 0.5, 1]);
  assert.equal(worklets.length, 1);
});

test("the equalizer shapes the live waterfall and leaves the recording alone", async () => {
  const { engine } = makeEngine();
  engine.setEq([6, 0, 0, 0, 0, -3]);
  engine.setSound(live);
  engine.start(1);
  await settle();
  assert.deepEqual(filters.map((f) => f.gain.value), [6, 0, 0, 0, 0, -3]);
  const liveGain = worklets[0].to as FakeNode;
  assert.equal(liveGain.to, filters[0]);

  engine.setEq([-12, 0, 0, 0, 0, 0]);
  assert.equal(filters[0].gain.value, -12, "a moved slider is heard at once");

  engine.setSound(recording);
  await settle();
  const recordingGain = loops[0].to as FakeNode;
  assert.equal(recordingGain.to, filters.at(-1)!.to, "straight to the master");
});

test("a crossfade keeps the same loudness throughout", () => {
  const up = equalPowerLevels(0, 1);
  const down = equalPowerLevels(1, 0);
  up.forEach((u, i) => assert.ok(Math.abs(u * u + down[i] ** 2 - 1) < 1e-9));
  assert.ok(Math.abs(up.at(-1)! - 1) < 1e-9);
  assert.ok(Math.abs(down.at(-1)!) < 1e-9);
});
