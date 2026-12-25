/** Finds an element that index.html must contain. */
export function byId<T extends HTMLElement = HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) throw new Error(`index.html has no #${id}`);
  return element as T;
}

/** Makes an element. Text goes in as text, so file names can never become HTML. */
export function make<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> = {},
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const element = Object.assign(document.createElement(tag), props);
  element.append(...children);
  return element;
}

const ICONS = {
  convert: "M4 9h13M13 5l4 4-4 4M20 15H7M11 11l-4 4 4 4",
  download: "M12 4v11M7.5 10.5 12 15l4.5-4.5M5 20h14",
  close: "M6 6l12 12M18 6 6 18",
  mic: "M12 4a3 3 0 0 0-3 3v4a3 3 0 0 0 6 0V7a3 3 0 0 0-3-3M6 11a6 6 0 0 0 12 0M12 17v3",
  micOff: "M12 4a3 3 0 0 0-3 3v4a3 3 0 0 0 6 0V7a3 3 0 0 0-3-3M6 11a6 6 0 0 0 12 0M12 17v3M4 4l16 16",
  voice: "M4 10v4M8 7v10M12 4v16M16 7v10M20 10v4",
  keyboard: "M4 7h16v10H4zM7.5 10.5h.01M10.5 10.5h.01M13.5 10.5h.01M16.5 10.5h.01M8 13.8h8",
  up: "M7 14l5-5 5 5",
  down: "M7 10l5 5 5-5",
  keyOff: "M10 6h10v12H10l-6-6zM13 10l4 4M17 10l-4 4",
} as const;
export type IconName = keyof typeof ICONS;

export function icon(name: IconName): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  path.setAttribute("d", ICONS[name]);
  svg.append(path);
  return svg;
}

/** A row of buttons where one is chosen. The choice is remembered under `key`. */
export function makeChoice<T extends string>(
  label: string,
  key: string,
  options: readonly (readonly [T, string])[],
  start: T,
  onChange: (value: T) => void = () => {},
): { row: HTMLElement; value: () => T } {
  const saved = localStorage.getItem(key);
  let current = options.find(([value]) => value === saved)?.[0] ?? start;
  const row = make("div", { className: "choice" });
  row.setAttribute("role", "group");
  row.setAttribute("aria-label", label);
  const buttons = options.map(([value, text]) => {
    const button = make("button", { type: "button", className: "chip" }, text);
    button.addEventListener("click", () => {
      current = value;
      localStorage.setItem(key, value);
      show();
      onChange(value);
    });
    return { value, button };
  });
  const show = () => {
    for (const { value, button } of buttons) button.setAttribute("aria-pressed", String(value === current));
  };
  row.append(...buttons.map(({ button }) => button));
  show();
  return { row, value: () => current };
}

let noticeTimer: ReturnType<typeof setTimeout> | undefined;
/** A short message at the bottom of the window. */
export function notify(text: string): void {
  const notice = byId("notice");
  notice.textContent = text;
  notice.hidden = false;
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => (notice.hidden = true), 6000);
}
