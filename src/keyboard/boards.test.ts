import assert from "node:assert/strict";
import { test } from "node:test";
import { BOARDS, COLS, drawnKeys, nameLayers, pickBoard, rightTurn } from "./boards.ts";
import { factory } from "./factory.ts";
import { holdLayer } from "./keycodes.ts";

const board = (id: string) => BOARDS.find((one) => one.id === id)!;

test("the drawings have all keys, once, inside the frame and not on top of each other", () => {
  for (const { id, keys, width, uk } of BOARDS) {
    assert.equal(keys.length, uk ? 82 : 81, id);
    assert.equal(new Set(keys.map(({ at }) => at)).size, keys.length, id);
    for (const key of keys) {
      assert.ok(key.first > 0 && key.x + key.w <= width, `${id} ${key.at}`);
      for (const other of keys) {
        const apart = key === other || key.x + key.w <= other.x || other.x + other.w <= key.x || key.y + key.h <= other.y || other.y + other.h <= key.y;
        assert.ok(apart, `${id}: ${key.at} is on top of ${other.at}`);
      }
    }
    const end = (y: number) => Math.max(...keys.filter((key) => key.y === y).map((key) => key.x + key.w));
    for (const y of [0, 1.25, 2.25, 3.25, 5.25]) assert.equal(end(y), width, `${id}, row at ${y}`);
  }
});

test("every version is found by its keys, even when the model number is another one", () => {
  for (const one of BOARDS) {
    const contents = factory(one);
    assert.equal(pickBoard(contents)?.id, one.id);
    assert.equal(pickBoard({ ...contents, product: 0xe499 })?.id, one.id);
  }
});

test("changed keys don't make it another version, and other keyboards are not an R75", () => {
  for (const one of BOARDS) {
    const { product, layers } = factory(one);
    one.keys.forEach(({ at }, index) => {
      if (index % 3 === 0) layers[0][at] = 0x68;
    });
    layers[0][one.knob.at] = 0xae;
    assert.equal(pickBoard({ product, layers })?.id, one.id);
  }
  assert.equal(pickBoard({ product: 0xe484, layers: [Array(6 * COLS).fill(4)] }), undefined);
  assert.equal(pickBoard({ product: 0xe484, layers: [] }), undefined);
});

test("layers are called what they are for", () => {
  const names = (id: string, change: (layers: number[][]) => void = () => {}) => {
    const { layers } = factory(board(id));
    change(layers);
    return nameLayers(board(id), layers).map(({ name }) => name);
  };
  assert.deepEqual(names("wired-us"), ["Main", "Fn", "Layer 2", "Layer 3"]);
  assert.deepEqual(names("wireless"), ["Main", "Fn", "Mac", "Mac Fn", "Layer 4"]);
  assert.equal(nameLayers(board("wireless"), factory(board("wireless")).layers)[3].below, 2);
  // Fn moved to Caps Lock, and to another layer
  const moved = names("wired-us", ([main]) => {
    main[5 * COLS + 10] = 4;
    main[3 * COLS] = holdLayer(2);
  });
  assert.deepEqual(moved, ["Main", "Layer 1", "Fn", "Layer 3"]);
});

test("the volume tells which way the knob turns", () => {
  assert.equal(rightTurn(board("wired-us"), [[0xaa, 0xa9]]), 1);
  assert.equal(rightTurn(board("wired-us"), [[0xa9, 0xaa]]), 0);
  assert.equal(rightTurn(board("wireless"), [[4, 5]]), 0);
  assert.equal(rightTurn(board("wired-us"), []), 1);
});

test("the key that only some versions have shows up when it does something", () => {
  const one = board("wired-us");
  const { layers } = factory(one);
  assert.equal(drawnKeys(one, layers).length, 81);
  layers[1][4 * COLS + 14] = 0x4d;
  assert.equal(drawnKeys(one, layers).length, 82);
});
