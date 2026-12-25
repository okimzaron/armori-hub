/** The keyboard page: finds the RK R75 and shows its parts, one at a time. */
import { backend } from "../backend.ts";
import { makeBackupPart } from "../keyboard/backupPart.ts";
import { nameLayers, pickBoard } from "../keyboard/boards.ts";
import { button, type Desk } from "../keyboard/desk.ts";
import { makeKeysPart } from "../keyboard/keysPart.ts";
import { makeLightsPart } from "../keyboard/lightsPart.ts";
import { makeMacrosPart } from "../keyboard/macrosPart.ts";
import { make, makeChoice } from "../ui/dom.ts";
import type { Tool } from "./tool.ts";

const LOOK_AGAIN_MS = 2000;
const HELP = "Plug your RK R75 in with its USB cable. If it is wireless, also set its switch to USB. Close usevia.app if it is open.";
const UNKNOWN = "This keyboard is not a version of the R75 that I know, so I leave it alone. usevia.app may work.";

export const keyboard: Tool = {
  id: "keyboard",
  name: "Keyboard",
  icon: "keyboard",
  build(page) {
    const parts = { keys: makeKeysPart(), macros: makeMacrosPart(), lights: makeLightsPart(), backup: makeBackupPart() };
    const options = [["keys", "Keys"], ["macros", "Macros"], ["lights", "Lights"], ["backup", "Backup"]] as const;
    const showPart = () => {
      for (const [name, part] of Object.entries(parts)) part.element.hidden = name !== choice.value();
    };
    const choice = makeChoice<keyof typeof parts>("Part of the keyboard page", "keyboard.part", options, "keys", showPart);
    const name = make("p", { className: "hint" });
    const connected = make("div", { className: "cards", hidden: true }, make("div", { className: "controls" }, choice.row, name), ...Object.values(parts).map(({ element }) => element));
    const state = make("strong", {}, "Looking for the keyboard");
    const help = make("p", { className: "hint" }, HELP);
    const missing = make("div", { className: "card" }, state, help, make("div", { className: "controls" }, button("Try again", () => read())));
    state.setAttribute("role", "status");

    const showMissing = (text: string, more = "") => {
      state.textContent = text;
      help.textContent = more;
      missing.hidden = false;
      connected.hidden = true;
    };

    /** Reads the whole keyboard, which takes a moment, and fills all parts. */
    const read = async () => {
      try {
        const contents = await backend.readKeyboard();
        const board = pickBoard(contents);
        if (!board) return showMissing("I don't know this keyboard", UNKNOWN);
        const desk: Desk = {
          contents,
          board,
          layers: [],
          around: { layers: [], uk: board.uk },
          nameLayers() {
            desk.layers = nameLayers(board, contents.layers);
            desk.around.layers = desk.layers.map(({ name }) => name);
          },
          readAgain: read,
        };
        desk.nameLayers();
        name.textContent = board.name;
        for (const part of Object.values(parts)) part.show(desk);
        missing.hidden = true;
        connected.hidden = false;
      } catch (error) {
        showMissing(String(error), HELP);
      }
    };

    let last = "";
    let looking = false;
    const look = async () => {
      if (looking || page.hidden || document.hidden) return;
      looking = true;
      const found = JSON.stringify(await backend.findKeyboards().catch(() => []));
      if (found !== last) {
        last = found;
        if (found === "[]") showMissing("No keyboard found", HELP);
        else await read();
      } else if (found === "[]") showMissing("No keyboard found", HELP);
      looking = false;
    };
    setInterval(look, LOOK_AGAIN_MS);

    page.append(make("h1", {}, "Keyboard"), make("p", { className: "hint" }, "Change what every key, the knob and the lights of your RK R75 do."), missing, connected);
    showPart();
    return { opened: look };
  },
};
