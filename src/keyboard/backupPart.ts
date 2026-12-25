/** Backup: a copy of all settings in a file, and back to the factory keys. */
import { backend } from "../backend.ts";
import { make, notify } from "../ui/dom.ts";
import { button, say, type Desk, type Part } from "./desk.ts";

export function makeBackupPart(): Part {
  let desk: Desk;
  const save = button("Save a copy", async () => {
    const name = await backend.saveKeyboardCopy(desk.board.id).catch(say);
    if (name) notify(`Saved ${name}`);
  });
  const load = button("Load a copy", async () => {
    const changed = await backend.loadKeyboardCopy(desk.board.id).catch(say);
    // Also after a problem: some of it may be on the keyboard already.
    if (changed !== null) await desk.readAgain();
    if (typeof changed === "number") notify(changed === 0 ? "All keys were already like in the copy." : `Done. Keys changed: ${changed}`);
  });

  const ASK = "Reset all keys";
  let sure = false;
  const reset = button(ASK, async () => {
    if (!sure) return askAgain(true);
    askAgain(false);
    await backend.resetKeys().then(() => notify("All keys are back to how they came."), say);
    await desk.readAgain();
  });
  const askAgain = (on: boolean) => {
    sure = on;
    reset.textContent = on ? "Click again to reset every key" : ASK;
    reset.classList.toggle("alarm", on);
  };
  reset.addEventListener("blur", () => askAgain(false));

  return {
    element: make(
      "div",
      { className: "cards" },
      make(
        "div",
        { className: "card" },
        make("h2", {}, "A copy in a file"),
        make("p", { className: "hint" }, "All keys, the knob, macros and lights. Load it to get them back, or to put them on another R75 of the same version."),
        make("div", { className: "controls" }, save, load),
      ),
      make(
        "div",
        { className: "card" },
        make("h2", {}, "Start over"),
        make("p", { className: "hint" }, "Every key and the knob go back to how the keyboard came, on every layer. Macros and lights stay."),
        make("div", { className: "controls" }, reset),
      ),
    ),
    show: (next) => (desk = next),
  };
}
