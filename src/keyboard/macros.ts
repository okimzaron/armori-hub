/** A macro as steps for the page, and as the bytes that the keyboard keeps. */
export type Step =
  | { kind: "text"; text: string }
  /** Pressed together, like Ctrl and C. */
  | { kind: "keys"; keys: number[] }
  | { kind: "down" | "up"; key: number }
  | { kind: "wait"; ms: number }
  /** Something this app doesn't know. It stays the way it is. */
  | { kind: "other"; bytes: number[] };

export const LONGEST_WAIT = 60_000;
const [TAP, DOWN, UP, WAIT] = [1, 2, 3, 4];
/** Every action starts with this byte. All others are letters to type. */
const ACTION = 1;
const END_OF_WAIT = "|".charCodeAt(0);
/** What the keyboard can type: the plain signs of a US keyboard, Enter and Tab. */
const TYPABLE = /^[\n\t\x20-\x7e]$/;

/** Splits text into what the keyboard can type and what it can't, like é. */
export function typable(text: string): { text: string; lost: string[] } {
  const signs = [...text.replace(/\r\n?/g, "\n")];
  return { text: signs.filter((sign) => TYPABLE.test(sign)).join(""), lost: [...new Set(signs.filter((sign) => !TYPABLE.test(sign)))] };
}

export function toBytes(steps: Step[]): number[] {
  return steps.flatMap((step): number[] => {
    switch (step.kind) {
      case "text":
        return [...step.text].map((sign) => sign.charCodeAt(0));
      case "keys": {
        const held = step.keys.slice(0, -1);
        const last = step.keys.slice(-1);
        return [
          ...held.flatMap((key) => [ACTION, DOWN, key]),
          ...last.flatMap((key) => [ACTION, TAP, key]),
          ...held.reverse().flatMap((key) => [ACTION, UP, key]),
        ];
      }
      case "down":
        return [ACTION, DOWN, step.key];
      case "up":
        return [ACTION, UP, step.key];
      case "wait":
        return [ACTION, WAIT, ...[...String(step.ms)].map((digit) => digit.charCodeAt(0)), END_OF_WAIT];
      case "other":
        return step.bytes;
    }
  });
}

export function toSteps(bytes: number[]): Step[] {
  const steps: Step[] = [];
  let at = 0;
  while (at < bytes.length) {
    const last = steps.at(-1);
    const sign = String.fromCharCode(bytes[at]);
    const [, action, key] = bytes.slice(at, at + 3);
    if (TYPABLE.test(sign)) {
      if (last?.kind === "text") last.text += sign;
      else steps.push({ kind: "text", text: sign });
      at++;
    } else if (bytes[at] === ACTION && action === WAIT && bytes.indexOf(END_OF_WAIT, at) > at + 2) {
      const end = bytes.indexOf(END_OF_WAIT, at);
      steps.push({ kind: "wait", ms: Number(String.fromCharCode(...bytes.slice(at + 2, end))) || 0 });
      at = end + 1;
    } else if (bytes[at] === ACTION && key !== undefined && [TAP, DOWN, UP].includes(action)) {
      steps.push(action === TAP ? { kind: "keys", keys: [key] } : { kind: action === DOWN ? "down" : "up", key });
      at += 3;
    } else {
      if (last?.kind === "other") last.bytes.push(bytes[at]);
      else steps.push({ kind: "other", bytes: [bytes[at]] });
      at++;
    }
  }
  return joinKeys(steps);
}

/** Ctrl down, C, Ctrl up becomes one step: Ctrl + C. */
function joinKeys(steps: Step[]): Step[] {
  const joined: Step[] = [];
  for (let at = 0; at < steps.length; ) {
    let next = at;
    const held: number[] = [];
    for (let step = steps[next]; step?.kind === "down"; step = steps[++next]) held.push(step.key);
    const tap = steps[next];
    const taps = held.length > 0 && tap?.kind === "keys" && tap.keys.length === 1 ? tap.keys : [];
    next += taps.length;
    const released = steps.slice(next, next + held.length);
    const all = held.every((key) => released.some((step) => step.kind === "up" && step.key === key));
    if (held.length > 0 && all) {
      joined.push({ kind: "keys", keys: [...held, ...taps] });
      at = next + held.length;
    } else joined.push(steps[at++]);
  }
  return joined;
}

/** How much of the keyboard's macro memory is used. Every macro also needs one byte for its end. */
export const usedRoom = (macros: number[][]): number => macros.reduce((sum, bytes) => sum + bytes.length + 1, 0);
