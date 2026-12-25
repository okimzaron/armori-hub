/** What the numbers on a key mean. The list comes from QMK, the software inside the keyboard. */

/** `short` goes on the drawn key, `long` explains it. */
export type Words = { short: string; long: string };
export type Group = { name: string; codes: number[] };

export const NOTHING = 0x0000;
/** "See-through": the key does what it does on the layer below. */
export const SAME = 0x0001;
/** Erases everything that is set on the keyboard. It comes on a key from the factory. */
export const ERASE = 0x7c03;
export const holdLayer = (layer: number) => 0x5220 + layer;
export const goToLayer = (layer: number) => 0x5200 + layer;
export const toggleLayer = (layer: number) => 0x5260 + layer;
export const playMacro = (macro: number) => 0x7700 + macro;

type Row = [code: number, short: string, long?: string, event?: string];

const LETTERS: Row[] = [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map((letter, at) => [0x04 + at, letter, letter, `Key${letter}`]);
const DIGITS: Row[] = [..."1234567890"].map((digit, at) => [0x1e + at, digit, digit, `Digit${digit}`]);
const fKeys = (from: number, to: number, code: number): Row[] =>
  Array.from({ length: to - from + 1 }, (_, at) => [code + at, `F${from + at}`, `F${from + at}`, `F${from + at}`]);

const SIGNS: Row[] = [
  [0x2d, "-", "Minus", "Minus"],
  [0x2e, "=", "Equals", "Equal"],
  [0x2f, "[", "Left bracket", "BracketLeft"],
  [0x30, "]", "Right bracket", "BracketRight"],
  [0x31, "\\", "Backslash", "Backslash"],
  [0x33, ";", "Semicolon", "Semicolon"],
  [0x34, "'", "Quote", "Quote"],
  [0x35, "`", "Backquote", "Backquote"],
  [0x36, ",", "Comma", "Comma"],
  [0x37, ".", "Period", "Period"],
  [0x38, "/", "Slash", "Slash"],
  [0x64, "\\ UK", "The extra key next to the left Shift of UK keyboards", "IntlBackslash"],
  [0x32, "# UK", "The # key of UK keyboards"],
];
const CONTROL: Row[] = [
  [0x29, "Esc", "Escape", "Escape"],
  [0x2b, "Tab", "Tab", "Tab"],
  [0x39, "Caps", "Caps Lock", "CapsLock"],
  [0x28, "Enter", "Enter", "Enter"],
  [0x2a, "Back", "Backspace", "Backspace"],
  [0x2c, "Space", "Space", "Space"],
  [0xe1, "Shift", "Left Shift", "ShiftLeft"],
  [0xe5, "RShift", "Right Shift", "ShiftRight"],
  [0xe0, "Ctrl", "Left Ctrl", "ControlLeft"],
  [0xe4, "RCtrl", "Right Ctrl", "ControlRight"],
  [0xe2, "Alt", "Left Alt", "AltLeft"],
  [0xe6, "RAlt", "Right Alt", "AltRight"],
  [0xe3, "Win", "Windows key", "MetaLeft"],
  [0xe7, "RWin", "Right Windows key", "MetaRight"],
  [0x65, "Menu", "Menu key, like a right-click", "ContextMenu"],
];
const MOVING: Row[] = [
  [0x50, "←", "Arrow left", "ArrowLeft"],
  [0x51, "↓", "Arrow down", "ArrowDown"],
  [0x52, "↑", "Arrow up", "ArrowUp"],
  [0x4f, "→", "Arrow right", "ArrowRight"],
  [0x49, "Ins", "Insert", "Insert"],
  [0x4c, "Del", "Delete", "Delete"],
  [0x4a, "Home", "Home", "Home"],
  [0x4d, "End", "End", "End"],
  [0x4b, "PgUp", "Page up", "PageUp"],
  [0x4e, "PgDn", "Page down", "PageDown"],
  [0x46, "PrtSc", "Print Screen", "PrintScreen"],
  [0x47, "ScrLk", "Scroll Lock", "ScrollLock"],
  [0x48, "Pause", "Pause", "Pause"],
];
const NUMPAD: Row[] = [
  [0x53, "Num", "Num Lock", "NumLock"],
  [0x54, "Num /", "Numpad /", "NumpadDivide"],
  [0x55, "Num *", "Numpad *", "NumpadMultiply"],
  [0x56, "Num -", "Numpad -", "NumpadSubtract"],
  [0x57, "Num +", "Numpad +", "NumpadAdd"],
  [0x58, "Num ⏎", "Numpad Enter", "NumpadEnter"],
  ...[..."1234567890"].map((digit, at): Row => [0x59 + at, `Num ${digit}`, `Numpad ${digit}`, `Numpad${digit}`]),
  [0x63, "Num .", "Numpad .", "NumpadDecimal"],
];
const MEDIA: Row[] = [
  [0xae, "Play", "Play or pause"],
  [0xac, "Prev", "Previous song"],
  [0xab, "Next", "Next song"],
  [0xad, "Stop", "Stop the music"],
  [0xa8, "Mute", "Mute the sound"],
  [0xaa, "Vol−", "Volume down"],
  [0xa9, "Vol+", "Volume up"],
  [0xbe, "Dim", "Darker screen (laptops)"],
  [0xbd, "Bright", "Brighter screen (laptops)"],
];
const APPS: Row[] = [
  [0xaf, "Player", "Open the music player"],
  [0xb1, "Mail", "Open mail"],
  [0xb2, "Calc", "Open the calculator"],
  [0xb3, "Files", "Open This PC"],
  [0xb5, "Web", "Browser: home page"],
  [0xb4, "Find", "Browser: search"],
  [0xb6, "Web ←", "Browser: back"],
  [0xb7, "Web →", "Browser: forward"],
  [0xb8, "Web x", "Browser: stop loading"],
  [0xb9, "Reload", "Browser: reload"],
  [0xba, "Favs", "Browser: favorites"],
  [0xa6, "Sleep", "Put the PC to sleep"],
  [0xa7, "Wake", "Wake the PC up"],
  [0xa5, "Power", "Turn the PC off"],
];
const MOUSE: Row[] = [
  [0xd1, "Click", "Mouse: left click"],
  [0xd2, "Right click", "Mouse: right click"],
  [0xd3, "Middle click", "Mouse: middle click"],
  [0xd4, "Mouse 4", "Mouse: back button"],
  [0xd5, "Mouse 5", "Mouse: forward button"],
  [0xcd, "Mouse ↑", "Mouse: move up"],
  [0xce, "Mouse ↓", "Mouse: move down"],
  [0xcf, "Mouse ←", "Mouse: move left"],
  [0xd0, "Mouse →", "Mouse: move right"],
  [0xd9, "Wheel ↑", "Mouse: scroll up"],
  [0xda, "Wheel ↓", "Mouse: scroll down"],
  [0xdb, "Wheel ←", "Mouse: scroll left"],
  [0xdc, "Wheel →", "Mouse: scroll right"],
];
const LIGHTS: Row[] = [
  [0x7820, "Light", "Lights on or off"],
  [0x7821, "Effect +", "Next light effect"],
  [0x7822, "Effect −", "Previous light effect"],
  [0x7827, "Light +", "Brighter lights"],
  [0x7828, "Light −", "Darker lights"],
  [0x7829, "Speed +", "Faster light effect"],
  [0x782a, "Speed −", "Slower light effect"],
  [0x7823, "Color +", "Next light color"],
  [0x7824, "Color −", "Previous light color"],
  [0x7825, "Sat +", "Stronger light color"],
  [0x7826, "Sat −", "Paler light color"],
];
/** Newer keyboard software has a second set of numbers for the same light keys. */
const LIGHTS_AGAIN = [
  [0x7842, 0x7820], [0x7843, 0x7821], [0x7844, 0x7822], [0x7845, 0x7823], [0x7846, 0x7824], [0x7847, 0x7825],
  [0x7848, 0x7826], [0x7849, 0x7827], [0x784a, 0x7828], [0x784b, 0x7829], [0x784c, 0x782a],
];
/** The wireless R75 has its own keys to pick what it is connected to. */
const WIRELESS: Row[] = [
  ...[1, 2, 3, 4, 5].map((device): Row => [0x7dff + device, `BT ${device}`, `Bluetooth device ${device}`]),
  [0x7e05, "2.4G", "Use the USB receiver"],
  [0x7e06, "USB", "Use the cable"],
];
const REST: Row[] = [
  [NOTHING, "", "Nothing"],
  [SAME, "Same", "The same as on the layer below"],
  [0x700b, "Win lock", "Windows key on or off, for games"],
  [0x7013, "N-key", "Many keys at once, on or off"],
  [0x7c00, "Update", "Starts the keyboard's update mode. Unplug the keyboard to get out of it"],
  [ERASE, "Erase", "Erases everything you set on the keyboard"],
];

const F_KEYS = [...fKeys(1, 12, 0x3a), ...fKeys(13, 24, 0x68)];
const ALL = [LETTERS, DIGITS, SIGNS, CONTROL, MOVING, F_KEYS, NUMPAD, MEDIA, APPS, MOUSE, LIGHTS, WIRELESS, REST].flat();
const NAMES = new Map<number, Words>(ALL.map(([code, short, long = short]) => [code, { short, long }]));
for (const [again, code] of LIGHTS_AGAIN) NAMES.set(again, NAMES.get(code)!);
const EVENTS = new Map(ALL.flatMap(([code, , , event]) => (event ? [[event, code] as const] : [])));

const CTRL = 0x100;
const SHIFT = 0x200;
const ALT = 0x400;
const WIN = 0x800;
const SHORTCUTS: [number, string][] = [
  [CTRL | 0x06, "Copy"],
  [CTRL | 0x19, "Paste"],
  [CTRL | 0x1b, "Cut"],
  [CTRL | 0x1d, "Undo"],
  [CTRL | 0x1c, "Redo"],
  [CTRL | 0x04, "Select all"],
  [CTRL | 0x16, "Save"],
  [WIN | SHIFT | 0x16, "Snip a picture of the screen"],
  [WIN | 0x07, "Show the desktop"],
  [WIN | 0x08, "Open File Explorer"],
  [WIN | 0x0f, "Lock the PC"],
  [WIN | 0x19, "Clipboard history"],
  [WIN | 0x37, "Emojis"],
  [ALT | 0x2b, "Switch windows"],
  [ALT | 0x3d, "Close the window"],
  [CTRL | SHIFT | 0x29, "Task Manager"],
];
const SHORTCUT_NAMES = new Map(SHORTCUTS);

/** What depends on the keyboard: names of its layers, and if it has the UK keys. */
export type Around = { layers: string[]; uk?: boolean };

export function describe(code: number, { layers, uk }: Around): Words {
  if (uk && (code === 0x31 || code === 0x32)) return { short: "#", long: "# (UK)" };
  if (uk && code === 0x64) return { short: "\\", long: "Backslash (UK)" };
  const known = NAMES.get(code);
  if (known) return known;
  const layer = layers[code & 0x1f] ?? `Layer ${code & 0x1f}`;
  switch (code & 0xffe0) {
    case 0x5200: return { short: `Go ${layer}`, long: `Go to ${layer} and stay there` };
    case 0x5220: return { short: layer, long: `Hold for ${layer}` };
    case 0x5240: return { short: `Use ${layer}`, long: `Makes ${layer} the main one` };
    case 0x5260: return { short: `${layer} on/off`, long: `${layer} on or off` };
    case 0x5280: return { short: `${layer} once`, long: `${layer} for the next key only` };
    case 0x52c0: return { short: layer, long: `Hold for ${layer}, or tap many times to stay there` };
  }
  if (code >= 0x7700 && code < 0x7780) return { short: `M${code - 0x76ff}`, long: `Macro ${code - 0x76ff}` };
  const key = describeKnown(code & 0xff, { layers, uk });
  if (code >= 0x0100 && code < 0x2000 && key) {
    const held = heldKeys(code >> 8).map((name) => `${name}+`).join("");
    const keys = `${held}${code & 0xff ? key.short : ""}`.replace(/\+$/, "");
    const use = SHORTCUT_NAMES.get(code);
    return { short: keys, long: use ? `${use} (${keys})` : keys };
  }
  if (code >= 0x2000 && code < 0x4000 && key) {
    const held = heldKeys((code >> 8) & 0x1f).join("+");
    return { short: `${key.short} / ${held}`, long: `Tap for ${key.long}, hold for ${held}` };
  }
  if (code >= 0x4000 && code < 0x5000 && key) {
    const name = layers[(code >> 8) & 0xf] ?? `Layer ${(code >> 8) & 0xf}`;
    return { short: `${key.short} / ${name}`, long: `Tap for ${key.long}, hold for ${name}` };
  }
  const number = code.toString(16).padStart(4, "0");
  return { short: "?", long: `A special key of this keyboard (${number})` };
}

const describeKnown = (code: number, around: Around): Words | undefined => (NAMES.has(code) ? describe(code, around) : undefined);

function heldKeys(bits: number): string[] {
  const right = bits & 0x10 ? "R" : "";
  return [[1, "Ctrl"], [2, "Shift"], [4, "Alt"], [8, "Win"]].filter(([bit]) => bits & Number(bit)).map(([, name]) => `${right}${name}`);
}

/** Everything a key can do, sorted for the page. */
export function makeGroups(layers: string[], macros: number, wireless: boolean): Group[] {
  const codes = (...rows: Row[][]) => rows.flat().map(([code]) => code);
  const others = layers.map((_, layer) => layer).slice(1);
  const groups: Group[] = [
    { name: "Typing", codes: codes(LETTERS, DIGITS, SIGNS, CONTROL) },
    { name: "Moving", codes: codes(MOVING) },
    { name: "F keys", codes: codes(F_KEYS) },
    { name: "Numpad", codes: codes(NUMPAD) },
    { name: "Music", codes: codes(MEDIA) },
    { name: "Shortcuts", codes: SHORTCUTS.map(([code]) => code) },
    { name: "Macros", codes: Array.from({ length: macros }, (_, macro) => playMacro(macro)) },
    { name: "Layers", codes: [...others.map(holdLayer), ...others.map(toggleLayer), goToLayer(0), ...others.map(goToLayer)] },
    { name: "Lights", codes: codes(LIGHTS) },
    { name: "Apps", codes: codes(APPS) },
    { name: "Mouse", codes: codes(MOUSE) },
    { name: "More", codes: [0x700b, 0x7013, ...(wireless ? codes(WIRELESS) : [])] },
  ];
  return groups.filter((group) => group.codes.length > 0);
}

export const keyOfEvent = (event: string): number | undefined => EVENTS.get(event);
export const isHeldKey = (code: number): boolean => code >= 0xe0 && code <= 0xe7;

/** A key with the ones that are held, as one number. Shift alone is just Shift. */
export function combine(code: number, held: Pick<KeyboardEvent, "ctrlKey" | "shiftKey" | "altKey" | "metaKey">): number {
  if (isHeldKey(code)) return code;
  return code | (held.ctrlKey ? CTRL : 0) | (held.shiftKey ? SHIFT : 0) | (held.altKey ? ALT : 0) | (held.metaKey ? WIN : 0);
}

/** The other way round: 0x0106 becomes Ctrl and C. */
export function takeApart(code: number): number[] {
  const right = code & 0x1000 ? 4 : 0;
  const held = [0, 1, 2, 3].filter((bit) => code & (0x100 << bit)).map((bit) => 0xe0 + bit + right);
  return code & 0xff ? [...held, code & 0xff] : held;
}
