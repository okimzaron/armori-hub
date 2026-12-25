/** What all parts of the keyboard page share: the keyboard that is plugged in, and small helpers. */
import type { Contents } from "../backend.ts";
import { make, notify } from "../ui/dom.ts";
import type { Board, Layer } from "./boards.ts";
import { combine, isHeldKey, keyOfEvent, type Around } from "./keycodes.ts";

export type Desk = {
  contents: Contents;
  board: Board;
  layers: Layer[];
  around: Around;
  /** Finds out again what the layers are called, after a key changed. */
  nameLayers: () => void;
  /** Reads everything from the keyboard again. */
  readAgain: () => Promise<void>;
};

/** One part of the page. `show` gets the keyboard every time it was read. */
export type Part = { element: HTMLElement; show: (desk: Desk) => void };

export const say = (error: unknown) => notify(String(error));

export function button(text: string, onClick: () => void, className = ""): HTMLButtonElement {
  const element = make("button", { type: "button", className }, text);
  element.addEventListener("click", onClick);
  return element;
}

/**
 * After a click the button waits for a key, alone or with Ctrl, Shift, Alt or Win.
 * A second click, or a click somewhere else, stops it. Esc is a key like any other here.
 */
export function recordKey(element: HTMLButtonElement, save: (code: number) => void): void {
  const text = element.textContent;
  let recording = false;
  const record = (on: boolean) => {
    recording = on;
    element.textContent = on ? "Press it now" : text;
    element.setAttribute("aria-pressed", String(on));
  };
  const done = (event: KeyboardEvent) => {
    const code = keyOfEvent(event.code);
    if (code === undefined) return notify("Pick that one from the list below.");
    record(false);
    save(combine(code, event));
  };
  element.addEventListener("click", () => {
    element.focus();
    record(!recording);
  });
  element.addEventListener("blur", () => recording && record(false));
  element.addEventListener("keydown", (event) => {
    if (!recording) return;
    event.preventDefault();
    if (!event.repeat && !isHeldKey(keyOfEvent(event.code) ?? 0)) done(event);
  });
  // Ctrl, Shift, Alt and Win count when you let go of them without another key.
  element.addEventListener("keyup", (event) => {
    if (!recording) return;
    event.preventDefault();
    if (isHeldKey(keyOfEvent(event.code) ?? 0)) done(event);
  });
}
