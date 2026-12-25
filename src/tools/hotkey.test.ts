import assert from "node:assert/strict";
import { test } from "node:test";
import { describeHotkey, readHotkey } from "./hotkey.ts";

const press = (code: string, held = "") =>
  readHotkey({ code, ctrlKey: held.includes("c"), altKey: held.includes("a"), shiftKey: held.includes("s"), metaKey: held.includes("w") });

test("good hotkeys are read and shown in plain words", () => {
  assert.deepEqual(press("KeyM", "cs"), { hotkey: "Control+Shift+KeyM" });
  assert.deepEqual(press("F9"), { hotkey: "F9" });
  assert.equal(describeHotkey("Control+Shift+KeyM"), "Ctrl + Shift + M");
  assert.equal(describeHotkey("Alt+Numpad0"), "Alt + Numpad 0");
  assert.equal(describeHotkey("Control+PageUp"), "Ctrl + Page Up");
});

test("keys that people need stay free", () => {
  assert.equal(press("ControlLeft", "c"), undefined);
  for (const [code, held] of [["KeyM", ""], ["KeyM", "s"], ["Space", ""], ["KeyC", "c"], ["F4", "a"], ["KeyM", "cw"], ["CapsLock", ""]]) {
    assert.ok("problem" in press(code, held)!, `${held} ${code}`);
  }
});
