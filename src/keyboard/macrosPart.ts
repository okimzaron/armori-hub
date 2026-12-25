/** Macros: a few steps that one key plays. */
import { backend } from "../backend.ts";
import { icon, make, notify } from "../ui/dom.ts";
import { button, recordKey, say, type Desk, type Part } from "./desk.ts";
import { describe, takeApart } from "./keycodes.ts";
import { LONGEST_WAIT, toBytes, toSteps, typable, usedRoom, type Step } from "./macros.ts";

const LETTER_A = 0x04;
const isHold = (step: Step): step is Step & { kind: "down" } => step.kind === "down";

export function makeMacrosPart(): Part {
  let desk: Desk;
  let chosen = 0;
  let steps: Step[] = [];
  let changed = false;

  const chips = make("div", { className: "choice" });
  chips.setAttribute("role", "group");
  chips.setAttribute("aria-label", "Macro");
  const list = make("ol", { className: "steps" });
  const room = make("p", { className: "hint" });
  const save = button("Save macro", () => store(), "main");
  const add = (step: Step) => {
    steps.push(step);
    changed = true;
    paint();
    list.querySelector<HTMLElement>("li:last-child :is(input, textarea, button)")?.focus();
  };
  const element = make(
    "div",
    { className: "card" },
    chips,
    list,
    make(
      "div",
      { className: "controls" },
      button("+ Text", () => add({ kind: "text", text: "" })),
      button("+ Keys", () => add({ kind: "keys", keys: [LETTER_A] })),
      button("+ Hold a key", () => add({ kind: "down", key: LETTER_A })),
      button("+ Let go", () => add({ kind: "up", key: steps.findLast(isHold)?.key ?? LETTER_A })),
      button("+ Wait", () => add({ kind: "wait", ms: 500 })),
      save,
    ),
    room,
    make("p", { className: "hint" }, "To use a macro, pick it for a key under Keys, Macros. No passwords here: anyone with the keyboard can read and play them."),
  );

  /** All macros, with the open one the way it looks now. */
  const withChanges = () => desk.contents.macros.map((bytes, at) => (at === chosen && changed ? toBytes(steps) : bytes));
  const showRoom = () => {
    const left = desk.contents.macro_room - usedRoom(withChanges());
    room.textContent = left < 0 ? `Too long by ${-left}. Make a macro shorter.` : `Room for about ${left} more letters in all macros together.`;
    room.classList.toggle("bad", left < 0);
    save.disabled = !changed || left < 0;
  };
  const store = async () => {
    const macros = withChanges();
    try {
      await backend.setMacros(macros);
    } catch (error) {
      say(error);
      return;
    }
    desk.contents.macros = macros;
    open(chosen);
    notify(`Macro ${chosen + 1} is on the keyboard.`);
  };
  const open = (macro: number) => {
    chosen = macro;
    steps = toSteps(desk.contents.macros[macro] ?? []);
    changed = false;
    paint();
  };

  const touch = () => {
    changed = true;
    showRoom();
  };
  const keyButton = (code: string, set: (code: number) => void) => {
    const element = button(code, () => {}, "keycap");
    element.title = "Click, then press the key";
    recordKey(element, (code) => {
      set(code);
      changed = true;
      paint();
    });
    return element;
  };
  const shortName = (key: number) => describe(key, desk.around).short;

  /** The middle of a row: what the step does, and how to change it. */
  function edit(step: Step): (Node | string)[] {
    switch (step.kind) {
      case "text": {
        const text = make("textarea", { value: step.text, rows: Math.min(4, step.text.split("\n").length), placeholder: "Text to type. Enter is part of it." });
        text.setAttribute("aria-label", "Text to type");
        text.addEventListener("input", () => {
          const { text: usable, lost } = typable(text.value);
          if (lost.length > 0) {
            text.value = usable;
            notify(`A keyboard macro can't type ${lost.join(" ")}`);
          }
          step.text = usable;
          text.rows = Math.min(4, usable.split("\n").length);
          touch();
        });
        return ["Type", text];
      }
      case "keys":
        return ["Press", keyButton(step.keys.map(shortName).join(" + "), (code) => (step.keys = takeApart(code)))];
      case "down":
      case "up":
        return [step.kind === "down" ? "Hold" : "Let go of", keyButton(shortName(step.key), (code) => (step.key = takeApart(code).at(-1)!))];
      case "wait": {
        const input = make("input", { type: "number", min: "1", max: String(LONGEST_WAIT), value: String(step.ms) });
        input.setAttribute("aria-label", "Milliseconds to wait");
        input.addEventListener("input", () => {
          step.ms = Math.round(Math.min(LONGEST_WAIT, Math.max(1, input.valueAsNumber || 1)));
          touch();
        });
        input.addEventListener("change", () => (input.value = String(step.ms)));
        return ["Wait", input, "ms (1000 is a second)"];
      }
      case "other":
        return ["Something made in another app. It stays as it is."];
    }
  }

  const iconButton = (name: "up" | "down" | "close", title: string, onClick: () => void) => {
    const element = make("button", { type: "button", className: "quiet icon", title }, icon(name));
    element.setAttribute("aria-label", title);
    element.addEventListener("click", () => {
      onClick();
      changed = true;
      paint();
    });
    return element;
  };
  function row(step: Step, at: number): HTMLLIElement {
    const swap = (other: number) => ([steps[at], steps[other]] = [steps[other], steps[at]]);
    const up = iconButton("up", "Move up", () => swap(at - 1));
    const down = iconButton("down", "Move down", () => swap(at + 1));
    up.disabled = at === 0;
    down.disabled = at === steps.length - 1;
    return make("li", {}, make("div", { className: "step" }, ...edit(step)), up, down, iconButton("close", "Take out", () => steps.splice(at, 1)));
  }

  function paint(): void {
    chips.replaceChildren(
      ...desk.contents.macros.map((bytes, macro) => {
        const chip = button(`M${macro + 1}${bytes.length > 0 ? " •" : ""}`, () => {
          if (macro === chosen) return;
          if (changed) notify(`Macro ${chosen + 1} was not saved, so your changes to it are gone.`);
          open(macro);
        }, "chip");
        chip.title = bytes.length > 0 ? "Has something in it" : "Empty";
        chip.setAttribute("aria-pressed", String(macro === chosen));
        return chip;
      }),
    );
    list.replaceChildren(...steps.map(row));
    if (steps.length === 0) list.append(make("li", { className: "hint" }, "Empty. Add a step below."));
    showRoom();
  }

  return {
    element,
    show(next) {
      const other = desk?.board.id !== next.board.id;
      desk = next;
      if (chosen >= desk.contents.macros.length) chosen = 0;
      // Plugging the keyboard in again must not throw away a macro you are writing.
      if (changed && !other) paint();
      else open(chosen);
    },
  };
}
