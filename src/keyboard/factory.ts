/** Makes a keyboard the way it comes from the factory. Only the tests use this. */
import type { Contents } from "../backend.ts";
import { COLS, type Board } from "./boards.ts";
import { ERASE, holdLayer, SAME } from "./keycodes.ts";

const [SPACE, FN, WIN] = [0x2c, 0x5220, 0xe3];

export function factory(board: Board): Contents {
  const layer = (codeOf: (first: number) => number) => {
    const codes: number[] = Array(6 * COLS).fill(0);
    for (const { at, first } of board.keys) codes[at] = codeOf(first);
    return codes;
  };
  const main = (fnLayer: number) => layer((first) => (first === FN ? holdLayer(fnLayer) : first));
  const fn = () => layer((first) => (first === SPACE ? ERASE : first === WIN ? 0x700b : SAME));
  const empty = () => layer(() => SAME);
  const volume: [number, number] = board.right ? [0xaa, 0xa9] : [0xa9, 0xaa];
  return {
    product: board.products.at(-1)!,
    layers: board.wireless ? [main(1), fn(), main(3), fn(), empty()] : [main(1), fn(), empty(), empty()],
    knob: [volume, ...Array.from({ length: board.wireless ? 4 : 3 }, (): [number, number] => [SAME, SAME])],
    macros: Array.from({ length: 16 }, () => []),
    macro_room: 600,
    lights: { brightness: 255, effect: 13, speed: 128, hue: 0, saturation: 255 },
  };
}
