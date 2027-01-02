import assert from "node:assert/strict";
import { test } from "node:test";

const { togglesPlayback } = await import("./src/core/playbackKey.ts");

const press = (key: string, more = {}) => ({ key, code: key === " " ? "Space" : `Key${key.toUpperCase()}`, ...more });
const input = (type: string) => ({ tagName: "INPUT", type });
const BUTTON = { tagName: "BUTTON" };

test("P and the space bar play and pause", () => {
  for (const key of ["p", "P", " "]) {
    assert.equal(togglesPlayback(press(key), null), true, key);
    assert.equal(togglesPlayback(press(key), BUTTON), true, key);
  }
  assert.equal(togglesPlayback(press("o"), null), false);
});

test("holding the key down toggles once", () => {
  assert.equal(togglesPlayback(press("p", { repeat: true }), null), false);
  assert.equal(togglesPlayback(press(" ", { repeat: true }), null), false);
});

test("typing is left alone", () => {
  for (const at of [
    input("email"),
    input("number"),
    input("text"),
    { tagName: "TEXTAREA" },
    { tagName: "SELECT" },
    { tagName: "DIV", isContentEditable: true },
  ]) {
    assert.equal(togglesPlayback(press("p"), at), false, JSON.stringify(at));
    assert.equal(togglesPlayback(press(" "), at), false, JSON.stringify(at));
  }
});

test("P still works after moving a slider or ticking a box; space is theirs", () => {
  for (const at of [input("range"), input("checkbox")]) {
    assert.equal(togglesPlayback(press("p"), at), true, at.type);
    assert.equal(togglesPlayback(press(" "), at), false, at.type);
  }
});

test("browser shortcuts such as print are left alone", () => {
  for (const held of ["metaKey", "ctrlKey", "altKey"]) {
    assert.equal(togglesPlayback(press("p", { [held]: true }), null), false, held);
  }
});
