/** Lights: the effect, its color, brightness and speed. */
import { backend, type Lights } from "../backend.ts";
import { makeSlider, sendLatest } from "../ui/controls.ts";
import { make } from "../ui/dom.ts";
import { say, type Part } from "./desk.ts";
import { EFFECTS, fromHex, toHex } from "./lights.ts";

/** The keyboard shows changes at once, and stores them when your hand rests this long. Storing wears its memory a tiny bit. */
const REST_MS = 800;

export function makeLightsPart(): Part {
  let lights: Lights | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const sender = sendLatest(({ wanted, keep }: { wanted: Lights; keep: boolean }) => backend.setLights(wanted, keep).catch(say));
  const change = (part: Partial<Lights>) => {
    if (!lights) return Promise.resolve();
    lights = { ...lights, ...part };
    clearTimeout(timer);
    timer = setTimeout(() => lights && sender.push({ wanted: lights, keep: true }), REST_MS);
    paint();
    return sender.push({ wanted: lights, keep: false });
  };

  const effect = make("select", {}, ...EFFECTS.map(({ name }, number) => make("option", { value: String(number) }, name)));
  effect.addEventListener("change", () => change({ effect: Number(effect.value) }));
  const color = make("input", { type: "color" });
  color.addEventListener("input", () => change(fromHex(color.value)));
  const words = (value: number) => `${Math.round((value / 255) * 100)}%`;
  const brightness = makeSlider("Brightness", (value) => change({ brightness: value }), { max: 255, words });
  const speed = makeSlider("Speed", (value) => change({ speed: value }), { max: 255, words });
  const colorRow = make("label", { className: "slide" }, "Color", color);
  const speedRow = make("label", { className: "slide" }, "Speed", speed.input, speed.number);

  const controls = make(
    "div",
    { className: "card" },
    make("label", { className: "slide" }, "Effect", effect),
    colorRow,
    make("label", { className: "slide" }, "Brightness", brightness.input, brightness.number),
    speedRow,
  );
  const missing = make("p", { className: "card hint", hidden: true }, "This keyboard does not let other apps change its lights.");

  function paint(): void {
    controls.hidden = !lights;
    missing.hidden = lights !== null;
    if (!lights) return;
    const known = EFFECTS[lights.effect];
    if (!effect.querySelector(`[value="${lights.effect}"]`)) effect.append(make("option", { value: String(lights.effect) }, `Effect ${lights.effect}`));
    effect.value = String(lights.effect);
    colorRow.hidden = known?.color === false;
    speedRow.hidden = known?.speed === false;
    if (document.activeElement !== color) color.value = toHex(lights.hue, lights.saturation);
    brightness.show(lights.brightness);
    speed.show(lights.speed);
  }

  return {
    element: make("div", { className: "cards" }, controls, missing),
    show({ contents }) {
      clearTimeout(timer);
      lights = contents.lights;
      paint();
    },
  };
}
