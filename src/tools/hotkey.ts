/** Turns pressed keys into a hotkey, like "Control+Shift+KeyM", and into words, like "Ctrl + Shift + M". */
export type Keys = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

/** Keys that nobody types with, so they can be a hotkey alone. */
const ALONE = /^(F\d+|Pause|ScrollLock|Insert|Numpad\w+)$/;
const USABLE = /^(F\d+|Pause|ScrollLock|Insert|Numpad\w+|Key[A-Z]|Digit\d|Arrow\w+|Home|End|PageUp|PageDown|Delete|Space|Backquote|Minus|Equal|Bracket\w+|Backslash|Semicolon|Quote|Comma|Period|Slash)$/;
/** With only Ctrl these copy, paste, save and so on. A hotkey would take them away from every app. */
const NEEDED = /^Key[ACFNOPRSTVWXYZ]$/;

/** Nothing: keep waiting, only Ctrl or Shift is down so far. */
export function readHotkey(keys: Keys): { hotkey: string } | { problem: string } | undefined {
  const { code, ctrlKey, altKey, shiftKey, metaKey } = keys;
  if (/^(Control|Shift|Alt|Meta)/.test(code)) return undefined;
  if (!USABLE.test(code)) return { problem: "That key can't be a hotkey. Try another one." };
  if (metaKey) return { problem: "Windows keeps the Windows key for itself. Use Ctrl, Alt or Shift." };
  if (!ctrlKey && !altKey && !ALONE.test(code)) return { problem: "You type with that key. Hold Ctrl or Alt too, or use a key like F9." };
  if (ctrlKey && !altKey && !shiftKey && NEEDED.test(code)) return { problem: "Other apps need that one. Hold Shift or Alt too." };
  if (altKey && !ctrlKey && code === "F4") return { problem: "Alt + F4 closes apps. Pick another one." };
  return { hotkey: [ctrlKey && "Control", altKey && "Alt", shiftKey && "Shift", code].filter(Boolean).join("+") };
}

export function describeHotkey(hotkey: string): string {
  const words = (part: string) =>
    part
      .replace("Control", "Ctrl")
      .replace(/^(Key|Digit|Arrow)(?=.)/, "")
      .replace(/^Numpad(?=.)/, "Numpad ")
      .replace(/^Page/, "Page ");
  return hotkey.split("+").map(words).join(" + ");
}
