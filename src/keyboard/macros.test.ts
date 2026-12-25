import assert from "node:assert/strict";
import { test } from "node:test";
import { toBytes, toSteps, typable, usedRoom, type Step } from "./macros.ts";

const ascii = (text: string) => [...text].map((sign) => sign.charCodeAt(0));

test("steps become the bytes that the keyboard plays", () => {
  assert.deepEqual(toBytes([{ kind: "text", text: "Hi\n" }]), ascii("Hi\n"));
  assert.deepEqual(toBytes([{ kind: "keys", keys: [0x28] }]), [1, 1, 0x28]);
  assert.deepEqual(toBytes([{ kind: "keys", keys: [0xe0, 0xe1, 0x06] }]), [1, 2, 0xe0, 1, 2, 0xe1, 1, 1, 0x06, 1, 3, 0xe1, 1, 3, 0xe0]);
  assert.deepEqual(toBytes([{ kind: "wait", ms: 1500 }]), [1, 4, ...ascii("1500|")]);
});

test("steps are the same after a trip to the keyboard", () => {
  const steps: Step[] = [
    { kind: "text", text: "gg ~|\t\n" },
    { kind: "wait", ms: 250 },
    { kind: "keys", keys: [0xe0, 0xe1, 0x29] },
    { kind: "keys", keys: [0xe3] },
    { kind: "down", key: 0x1a },
    { kind: "wait", ms: 2000 },
    { kind: "up", key: 0x1a },
    { kind: "text", text: "|" },
  ];
  assert.deepEqual(toSteps(toBytes(steps)), steps);
  assert.ok(!toBytes(steps).includes(0));
});

test("macros from usevia.app become easy steps too", () => {
  // It presses all keys down and lets them go in any order.
  assert.deepEqual(toSteps([1, 2, 0xe0, 1, 2, 0x06, 1, 3, 0x06, 1, 3, 0xe0]), [{ kind: "keys", keys: [0xe0, 0x06] }]);
  assert.deepEqual(toSteps([1, 2, 0xe0, 1, 2, 0x06, 1, 3, 0xe0, 1, 3, 0x06]), [{ kind: "keys", keys: [0xe0, 0x06] }]);
  assert.deepEqual(toSteps([1, 2, 0xe1, ...ascii("a"), 1, 3, 0xe1]).map(({ kind }) => kind), ["down", "text", "up"]);
});

test("unknown and broken bytes stay as they are", () => {
  for (const bytes of [[1], [1, 1], [1, 9, 4], [200, 7], [1, 4, 50], [...ascii("a"), 1, 2, 4, 1], [1, 4, 0x7c]]) {
    assert.deepEqual(toBytes(toSteps(bytes)), bytes, String(bytes));
  }
});

test("only signs that a keyboard can type are kept", () => {
  assert.deepEqual(typable("né\r\nok é€"), { text: "n\nok ", lost: ["é", "€"] });
});

test("every macro also needs room for its end", () => {
  assert.equal(usedRoom([[1, 1, 4], [], []]), 6);
});
