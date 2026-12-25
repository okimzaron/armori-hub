import assert from "node:assert/strict";
import { test } from "node:test";
import { fromHex, toHex } from "./lights.ts";
import { combine, describe, keyOfEvent, makeGroups, takeApart } from "./keycodes.ts";

const around = { layers: ["Main", "Fn", "Mac"] };
const words = (code: number) => describe(code, around);
const none = { ctrlKey: false, shiftKey: false, altKey: false, metaKey: false };

test("codes have names", () => {
  assert.equal(words(0x04).short, "A");
  assert.equal(words(0x27).short, "0");
  assert.equal(words(0x45).short, "F12");
  assert.equal(words(0x73).short, "F24");
  assert.equal(words(0x62).long, "Numpad 0");
  assert.equal(words(0).long, "Nothing");
  assert.equal(words(0x5221).long, "Hold for Fn");
  assert.equal(words(0x5200).long, "Go to Main and stay there");
  assert.equal(words(0x5267).long, "Layer 7 on or off");
  assert.equal(words(0x7702).short, "M3");
  assert.equal(words(0x7842).long, "Lights on or off");
  assert.equal(words(0x0106).long, "Copy (Ctrl+C)");
  assert.equal(words(0x0307).short, "Ctrl+Shift+D");
  assert.equal(words(0x1107).short, "RCtrl+D");
  assert.equal(words(0x0300).short, "Ctrl+Shift");
  assert.equal(words(0x2129).long, "Tap for Escape, hold for Ctrl");
  assert.equal(words(0x412c).long, "Tap for Space, hold for Fn");
  assert.match(words(0x7e2a).long, /7e2a/);
  assert.equal(describe(0x31, { ...around, uk: true }).short, "#");
});

test("everything in the list has a name of its own", () => {
  for (const wireless of [true, false]) {
    const names = makeGroups(around.layers, 16, wireless).flatMap(({ codes }) => codes.map((code) => words(code).long));
    assert.ok(!names.some((name) => name.includes("special key")));
    assert.equal(new Set(names).size, names.length);
    assert.equal(names.includes("Bluetooth device 1"), wireless);
  }
  assert.ok(!makeGroups(["Main"], 0, false).some(({ name }) => name === "Macros"));
});

test("nothing in the list erases the keyboard or starts its update mode", () => {
  const codes = makeGroups(around.layers, 16, true).flatMap((group) => group.codes);
  assert.ok(codes.every((code) => code < 0x7c00 || code > 0x7cff));
});

test("pressed keys become codes, and codes keys again", () => {
  assert.equal(keyOfEvent("KeyC"), 0x06);
  assert.equal(keyOfEvent("Digit0"), 0x27);
  assert.equal(keyOfEvent("Numpad0"), 0x62);
  assert.equal(keyOfEvent("BrowserBack"), undefined);
  assert.equal(combine(0x06, { ...none, ctrlKey: true }), 0x0106);
  assert.equal(combine(0x29, { ...none, ctrlKey: true, shiftKey: true }), 0x0329);
  assert.equal(combine(0xe1, { ...none, shiftKey: true }), 0xe1);
  assert.deepEqual(takeApart(0x0306), [0xe0, 0xe1, 0x06]);
  assert.deepEqual(takeApart(0x1406), [0xe6, 0x06]);
  assert.deepEqual(takeApart(0x06), [0x06]);
});

test("colors survive the way to the keyboard and back", () => {
  assert.equal(toHex(0, 255), "#ff0000");
  assert.equal(toHex(100, 0), "#ffffff");
  assert.deepEqual(fromHex("#00ff00"), { hue: 85, saturation: 255 });
  assert.deepEqual(fromHex("#808080"), { hue: 0, saturation: 0 });
  for (let hue = 0; hue < 256; hue++) {
    const back = fromHex(toHex(hue, 255));
    assert.ok(Math.abs(back.hue - hue) <= 1 && back.saturation === 255, `${hue} came back as ${back.hue}`);
  }
});
