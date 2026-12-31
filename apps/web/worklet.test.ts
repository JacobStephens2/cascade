import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";

// `npm run wasm:sound` builds this. The other tests don't need it.
const WASM = new URL("./src/wasm/cascade_sound_wasm.wasm", import.meta.url);

interface Processor {
  port: { onmessage(e: { data: unknown }): void; postMessage(m: unknown): void };
  process(inputs: [], outputs: Float32Array[][]): boolean;
}
type ProcessorClass = new (options: unknown) => Processor;

/** Load the real worklet as an audio thread would. */
async function loadProcessor(): Promise<ProcessorClass> {
  let registered: ProcessorClass | undefined;
  Object.assign(globalThis, {
    sampleRate: 48_000,
    AudioWorkletProcessor: class {
      port = { onmessage: null, postMessage: () => {} };
    },
    registerProcessor: (_: string, c: ProcessorClass) => (registered = c),
  });
  await import("./src/audio/waterfall.worklet.js" as string);
  return registered!;
}

test(
  "the worklet renders stereo, reports its first block, and ends when told",
  { skip: !existsSync(WASM) && "run `npm run wasm:sound` first" },
  async () => {
    const Waterfall = await loadProcessor();
    const make = (seed: number) => {
      const bytes = readFileSync(WASM);
      const processorOptions = { wasm: bytes, seed: [seed, 0], scene: [0.5, 0.5, 0] };
      return new Waterfall({ processorOptions });
    };
    const block = () => [new Float32Array(128), new Float32Array(128)];
    const node = make(1);
    const said: unknown[] = [];
    node.port.postMessage = (m) => said.push(m);

    const [left, right] = block();
    assert.equal(node.process([], [[left, right]]), true);
    assert.ok(left.some((x) => x !== 0) && right.some((x) => x !== 0));
    assert.notDeepEqual(left, right);
    assert.deepEqual(said, []);

    node.port.onmessage({ data: { type: "report" } });
    node.process([], [block()]);
    node.process([], [block()]);
    assert.deepEqual(said, ["sounding"]);

    const [other] = block();
    make(2).process([], [[other, block()[1]]]);
    assert.notDeepEqual(other, left, "a new seed is a new waterfall");

    node.port.onmessage({ data: { type: "stop" } });
    assert.equal(node.process([], [block()]), false);
  },
);
