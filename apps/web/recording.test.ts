import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";

const { Recording, RECORDING_CACHE } = await import("./src/audio/Recording.ts");

const URL_ = "/falls.ogg";
let fetches: number;
let store: Map<string, Response>;
const ctx = {
  createGain: () => ({ gain: {}, connect() {}, disconnect() {} }),
  createBufferSource: () => ({ connect() {}, start() {}, stop() {}, disconnect() {} }),
  decodeAudioData: async (bytes: ArrayBuffer) => ({ length: bytes.byteLength }),
} as unknown as AudioContext;

const tasks = () => new Promise((r) => setTimeout(r, 5));

beforeEach(() => {
  fetches = 0;
  store = new Map();
  Object.assign(globalThis, {
    fetch: async (_: string, { signal }: { signal: AbortSignal }) => {
      fetches++;
      await tasks();
      signal.throwIfAborted();
      return new Response(new Uint8Array(1000));
    },
    caches: {
      open: async (name: string) => {
        assert.equal(name, RECORDING_CACHE);
        return {
          match: async (url: string) => store.get(url)?.clone(),
          put: async (url: string, r: Response) => void store.set(url, r),
          delete: async (url: string) => store.delete(url),
        };
      },
    },
  });
});

test("the offline copy is saved ahead of Play, and Play uses it", async () => {
  await new Recording(URL_).keep();
  await tasks();
  assert.equal((await store.get(URL_)!.clone().arrayBuffer()).byteLength, 1000);

  const next = new Recording(URL_);
  await next.keep();
  await next.start(ctx, {} as AudioNode);
  assert.equal(fetches, 1);
});

test("Play joins a download already under way", async () => {
  const recording = new Recording(URL_);
  void recording.keep();
  await recording.start(ctx, {} as AudioNode);
  assert.equal(fetches, 1);
});

test("a cancelled download saves nothing, and a later one still works", async () => {
  const recording = new Recording(URL_);
  const kept = recording.keep();
  await Promise.resolve();
  recording.cancel();
  await kept.catch(() => {});
  await tasks();
  assert.equal(store.size, 0);
  await recording.keep();
  await tasks();
  assert.equal(store.size, 1);
});

test("a damaged offline copy is fetched again on the next Play", async () => {
  store.set(URL_, new Response(new Uint8Array(3)));
  const picky = {
    ...ctx,
    decodeAudioData: async (bytes: ArrayBuffer) => {
      if (bytes.byteLength < 1000) throw new Error("cannot decode");
      return {};
    },
  } as unknown as AudioContext;
  const recording = new Recording(URL_);
  await assert.rejects(recording.start(picky, {} as AudioNode), /cannot decode/);
  await recording.start(picky, {} as AudioNode);
  assert.equal(fetches, 1);
});

test("it plays, online, where nothing can be stored", async () => {
  Object.assign(globalThis, {
    caches: { open: async () => Promise.reject(new Error("private window")) },
  });
  await new Recording(URL_).start(ctx, {} as AudioNode);
  assert.equal(fetches, 1);
});
