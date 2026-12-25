/**
 * The versions of the RK R75, and where each key sits. The keyboard numbers its keys by row and column,
 * and every version does that a bit differently. They also share model numbers, so the keys themselves tell them apart.
 */
import type { Contents } from "../backend.ts";

export const COLS = 15;
const VOLUME_UP = 0xa9;
const VOLUME_DOWN = 0xaa;
const Q = 0x14;
/** "Hold for layer n", any n. */
const FN = 0x5220;
const isFn = (code: number) => (code & 0xffe0) === FN;

/** One key: its number in the keyboard, its place in the drawing (1 = one letter key), and what it does from the factory. */
export type Key = { at: number; x: number; y: number; w: number; h: number; first: number };
export type Board = {
  id: string;
  name: string;
  wireless: boolean;
  uk: boolean;
  products: number[];
  /** Which of the knob's two settings is a turn to the right. */
  right: 0 | 1;
  width: number;
  keys: Key[];
  knob: Key;
  /** A key that only some versions have. It is drawn when it does something. */
  spare?: Key;
};

/*
 * The drawings: a number is a column, "1-12" are columns 1 to 12, ":1.5" is the width, "x2" the height,
 * "3.12" is row 3, column 12, ">" is a gap of a quarter key, and "?" is a key that only some versions have.
 */
const ROW_0 = "0 > 1-4 > 5-8 > 9-12 > 13";
const ROW_5 = "0:1.25 1:1.25 2:1.25";
const WIRED_US = [
  `${ROW_0} > 14`,
  "0-12 13:2.25 14",
  "0:1.5 1-12 13:1.75 14",
  "0:1.75 1-11 13:2.5 14",
  "0:2.25 1-10 11:2 13 14?",
  `${ROW_5} 5:6.5 9:1.25 10:1.25 > > 12-14`,
];
const WIRED_UK = [
  WIRED_US[0],
  WIRED_US[1],
  "0:1.5 1-12 > 13:1.5x2 14",
  "0:1.75 1-11 13 > > > > > > 14",
  "0:1.25 1-11 12:2 13 14?",
  WIRED_US[5],
];
const WIRELESS = [
  `${ROW_0} 3.12`,
  "0-12 13:2 14",
  "0:1.5 1-12 13:1.5 14",
  "0:1.75 1-11 13:2.25 14",
  "0:2.25 1-10 11:1.75 13 14?",
  `${ROW_5} 5:6.25 9:1.25 10:1.25 > > 12-14`,
];
const WIRELESS_2 = [
  `${ROW_0} 2.13`,
  WIRELESS[1],
  "0:1.5 1-12 3.12:1.5 14",
  WIRELESS[3],
  "0:2.25 2-11 12:1.75 13 14?",
  WIRELESS[5],
];

/** What the keys do from the factory, in the order of the drawing. */
const TOP = [
  [0x29, 0x3a, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x4c, 0xa8], // Esc, F1 to F12, Del, Mute
  [0x35, 0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2d, 0x2e, 0x2a, 0x4a], // ` 1 to 0 - = Backspace Home
];
const Q_ROW = [0x2b, 0x14, 0x1a, 0x08, 0x15, 0x17, 0x1c, 0x18, 0x0c, 0x12, 0x13, 0x2f, 0x30]; // Tab Q to P [ ]
const A_ROW = [0x39, 0x04, 0x16, 0x07, 0x09, 0x0a, 0x0b, 0x0d, 0x0e, 0x0f, 0x33, 0x34]; // Caps A to L ; '
const Z_ROW = [0x1d, 0x1b, 0x06, 0x19, 0x05, 0x11, 0x10, 0x36, 0x37, 0x38, 0xe5, 0x52]; // Z to / Shift Up
const LAST_ROW = [0xe0, 0xe3, 0xe2, 0x2c, 0xe6, FN, 0x50, 0x51, 0x4f]; // Ctrl Win Alt Space Alt Fn, arrows
const US = [...TOP, [...Q_ROW, 0x31, 0x4b], [...A_ROW, 0x28, 0x4e], [0xe1, ...Z_ROW, 0], LAST_ROW];
const UK = [...TOP, [...Q_ROW, 0x28, 0x4b], [...A_ROW, 0x31, 0x4e], [0xe1, 0x64, ...Z_ROW, 0], LAST_ROW];

function draw(rows: string[], factory: number[][]): Pick<Board, "width" | "keys" | "knob" | "spare"> {
  const keys: Key[] = [];
  let spare: Key | undefined;
  let width = 0;
  rows.forEach((text, row) => {
    const first = [...factory[row]];
    let x = 0;
    for (const word of text.split(" ")) {
      if (word === ">") {
        x += 0.25;
        continue;
      }
      const [, otherRow, from, to, w = "1", h = "1", maybe] = /^(?:(\d+)\.)?(\d+)(?:-(\d+))?(?::([\d.]+))?(?:x(\d))?(\?)?$/.exec(word)!;
      for (let col = Number(from); col <= Number(to ?? from); col++) {
        const at = Number(otherRow ?? row) * COLS + col;
        const key = { at, x, y: row === 0 ? 0 : row + 0.25, w: Number(w), h: Number(h), first: first.shift()! };
        if (maybe) spare = key;
        else keys.push(key);
        x += key.w;
      }
    }
    width = Math.max(width, x);
  });
  return { width, keys, spare, knob: keys.find(({ first }) => first === 0xa8)! };
}

export const BOARDS: Board[] = [
  { id: "wired-us", name: "RK R75, wired", wireless: false, uk: false, products: [0xe484], right: 1, ...draw(WIRED_US, US) },
  { id: "wired-uk", name: "RK R75, wired, UK keys", wireless: false, uk: true, products: [0xe483], right: 1, ...draw(WIRED_UK, UK) },
  { id: "wireless", name: "RK R75, wireless", wireless: true, uk: false, products: [0xe485, 0xe487], right: 0, ...draw(WIRELESS, US) },
  { id: "wireless-2", name: "RK R75, wireless (second version)", wireless: true, uk: false, products: [0xe485, 0xe487], right: 0, ...draw(WIRELESS_2, US) },
];

/** Finds the version whose factory keys fit best. Keys that you changed yourself don't matter, as long as most are still the same. */
export function pickBoard({ product, layers }: Pick<Contents, "product" | "layers">): Board | undefined {
  const score = (board: Board) => {
    let points = board.products.includes(product) ? 0.5 : 0; // only decides when two fit equally well
    for (const { at, first } of board.keys) {
      const code = layers[0]?.[at];
      if (code === first || (isFn(first) && isFn(code ?? 0))) points++;
      else if (layers.every((layer) => !layer[at])) points--; // nothing on any layer: there is no key here
    }
    return points;
  };
  const best = BOARDS.map((board) => ({ board, points: score(board) })).sort((a, b) => b.points - a.points)[0];
  return best.points >= best.board.keys.length / 2 ? best.board : undefined;
}

/** The keys to draw. */
export function drawnKeys(board: Board, layers: number[][]): Key[] {
  const { spare } = board;
  return spare && layers.some((layer) => layer[spare.at] > 1) ? [...board.keys, spare] : board.keys;
}

/** A knob that still changes the volume shows which way is right. If not, it is the usual way for this version. */
export function rightTurn(board: Board, knob: Contents["knob"]): 0 | 1 {
  const [first, second] = knob[0] ?? [];
  if (first === VOLUME_UP && second === VOLUME_DOWN) return 0;
  if (first === VOLUME_DOWN && second === VOLUME_UP) return 1;
  return board.right;
}

/** `name` for the page, and which layer shows through where a key is "the same as below". */
export type Layer = { name: string; below: number };

export function nameLayers(board: Board, layers: number[][]): Layer[] {
  const q = board.keys.find(({ first }) => first === Q)!.at;
  const fn = board.keys.find(({ first }) => isFn(first))!.at;
  const target = (layer: number) => {
    const onFn = layers[layer][fn];
    const code = isFn(onFn) ? onFn : (layers[layer].find(isFn) ?? 0);
    return code & 0x1f; // 0 when there is none
  };
  const named: Layer[] = layers.map((_, layer) => ({ name: `Layer ${layer}`, below: 0 }));
  if (named.length === 0) return named;
  named[0].name = "Main";
  const fnLayer = target(0);
  if (fnLayer && named[fnLayer]) named[fnLayer].name = "Fn";
  // From the factory there is a second full set of keys, for the Mac switch.
  const mac = layers.findIndex((layer, index) => index > 0 && index !== fnLayer && layer[q] === Q);
  if (mac > 0) {
    named[mac].name = "Mac";
    const macFn = target(mac);
    if (macFn && macFn !== fnLayer && named[macFn]) named[macFn] = { name: "Mac Fn", below: mac };
  }
  return named;
}
