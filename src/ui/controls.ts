/** Controls that more than one tool uses. */
import { readHotkey } from "../tools/hotkey.ts";
import { make, notify } from "./dom.ts";

type SliderOptions = { min?: number; max?: number; words?: (value: number) => string };

/** Sends one value at a time, and skips the ones that are old by then. */
export function sendLatest<T>(send: (value: T) => Promise<unknown>) {
  let wanted: { value: T } | undefined;
  let sending = false;
  return {
    busy: () => sending,
    async push(value: T) {
      wanted = { value };
      if (sending) return;
      sending = true;
      while (wanted) {
        const next: T = wanted.value;
        wanted = undefined;
        await send(next);
      }
      sending = false;
    },
  };
}

/** A slider with its value next to it. It stays where your hand is while you drag. */
export function makeSlider(label: string, send: (value: number) => Promise<unknown>, options: SliderOptions = {}) {
  const { min = 0, max = 100, words = (value) => `${value}%` } = options;
  const input = make("input", { type: "range", min: String(min), max: String(max) });
  input.setAttribute("aria-label", label);
  const number = make("output");
  const sender = sendLatest(send);
  const paint = () => (number.textContent = words(input.valueAsNumber));
  input.addEventListener("input", () => {
    paint();
    sender.push(input.valueAsNumber);
  });
  return {
    input,
    number,
    show(value: number) {
      if (sender.busy() || input.matches(":active")) return;
      input.valueAsNumber = value;
      paint();
    },
  };
}

/** The bar that moves with the sound. */
export function makeLevel() {
  const bar = make("div");
  return {
    element: make("div", { className: "level" }, bar),
    show: (peak: number) => (bar.style.width = `${loudnessPercent(peak)}%`),
  };
}

/** Ears hear a curve: -60 dB is about silence, 0 dB is the loudest there is. */
function loudnessPercent(peak: number): number {
  return peak <= 0 ? 0 : Math.min(100, Math.max(0, 100 + (20 * Math.log10(peak) * 100) / 60));
}

/** After a click the button waits for a hotkey, until it gets one, or Esc, or a click somewhere else. */
export function recordHotkey(button: HTMLButtonElement, show: (recording: boolean) => void, save: (hotkey: string) => void): void {
  let recording = false;
  const record = (on: boolean) => {
    recording = on;
    show(on);
  };
  button.addEventListener("click", () => {
    button.focus();
    record(!recording);
  });
  button.addEventListener("blur", () => recording && record(false));
  button.addEventListener("keydown", (event) => {
    if (!recording) return;
    event.preventDefault();
    if (event.code === "Escape") return record(false);
    const read = readHotkey(event);
    if (!read) return;
    if ("problem" in read) return notify(read.problem);
    record(false);
    save(read.hotkey);
  });
}
