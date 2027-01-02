type Press = Pick<KeyboardEvent, "key" | "code"> &
  Partial<Pick<KeyboardEvent, "repeat" | "metaKey" | "ctrlKey" | "altKey">>;

type Focused = { tagName: string; type?: string; isContentEditable?: boolean };

/** Inputs that take no letters, so P stays free while one has the focus. */
const NO_LETTERS = ["range", "checkbox"];

/**
 * Whether a key press plays or pauses: P or the space bar, anywhere except
 * while typing. A slider keeps the focus after it is moved, so P works there
 * too. Space doesn't, because it ticks a focused checkbox.
 */
export function togglesPlayback(press: Press, focused: Focused | null): boolean {
  // Leave Cmd+P and Ctrl+P to the browser.
  if (press.repeat || press.metaKey || press.ctrlKey || press.altKey) return false;
  const p = press.key.toLowerCase() === "p";
  if (!p && press.code !== "Space" && press.key !== " ") return false;
  if (!focused) return true;
  if (focused.tagName === "INPUT") {
    return p && NO_LETTERS.includes(focused.type ?? "");
  }
  return !(
    focused.tagName === "TEXTAREA" ||
    focused.tagName === "SELECT" ||
    focused.isContentEditable
  );
}
