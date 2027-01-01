import assert from "node:assert/strict";
import { test } from "node:test";

const { EQ_BANDS, EQ_RANGE_DB, FLAT, eqGains, limitedLevel } = await import(
  "./src/audio/Equalizer.ts"
);

test("stored levels come back, and anything else comes back flat", () => {
  const kept = [3, -2, 0, 1, 12, -12];
  assert.deepEqual(eqGains(kept), kept);
  for (const broken of [null, undefined, "loud", {}, []]) {
    assert.deepEqual(eqGains(broken), [...FLAT]);
  }
  assert.deepEqual(eqGains([99, -99, NaN, "4", null]), [
    EQ_RANGE_DB,
    -EQ_RANGE_DB,
    0,
    0,
    0,
    0,
  ]);
  assert.equal(FLAT.length, EQ_BANDS.length);
});

test("the limiter leaves normal levels alone and never passes full scale", () => {
  for (const x of [0, 0.1, -0.5, 0.8]) assert.equal(limitedLevel(x), x);
  let last = -1;
  for (let x = -4; x <= 4; x += 0.01) {
    const y = limitedLevel(x);
    assert.ok(Math.abs(y) <= 1 && y >= last, `${x} became ${y}`);
    last = y;
  }
});
