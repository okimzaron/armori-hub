/** Keys: the drawn keyboard, the knob, and the list of everything a key can do. */
import { backend } from "../backend.ts";
import { make } from "../ui/dom.ts";
import { COLS, drawnKeys, rightTurn, type Key } from "./boards.ts";
import { button, recordKey, say, type Desk, type Part } from "./desk.ts";
import { describe, ERASE, makeGroups, NOTHING, SAME, type Words } from "./keycodes.ts";

/** A key by its number, or a turn of the knob. */
type Spot = { key: number } | { turn: 0 | 1 };
type Change = { layer: number; spot: Spot; code: number };

const sameSpot = (a: Spot, b: Spot) => JSON.stringify(a) === JSON.stringify(b);

export function makeKeysPart(): Part {
  let desk: Desk;
  let layer = 0;
  let spot: Spot | undefined;
  let group = "Typing";
  let undo: Change[] = [];
  let boardId = "";

  // ---- Reading and changing one spot
  const codeAt = (on: number, at: Spot): number => {
    const { layers, knob } = desk.contents;
    return ("key" in at ? layers[on]?.[at.key] : knob[on]?.[at.turn]) ?? NOTHING;
  };
  /** What a spot does in the end, when it is "the same as below". */
  const seenAt = (on: number, at: Spot): number => {
    const code = codeAt(on, at);
    return code === SAME && on > 0 ? seenAt(desk.layers[on].below, at) : code;
  };
  const write = async ({ layer, spot, code }: Change) => {
    if ("key" in spot) {
      await backend.setKey(layer, Math.floor(spot.key / COLS), spot.key % COLS, code);
      desk.contents.layers[layer][spot.key] = code;
    } else {
      await backend.setKnob(layer, spot.turn, code);
      desk.contents.knob[layer][spot.turn] = code;
    }
  };
  const change = async (code: number) => {
    if (!spot) return;
    const before: Change = { layer, spot, code: codeAt(layer, spot) };
    if (before.code === code) return;
    try {
      await write({ layer, spot, code });
      undo.push(before);
    } catch (error) {
      say(error);
    }
    paint();
  };
  const takeBack = async () => {
    const last = undo.pop();
    if (!last) return;
    await write(last).catch(say);
    layer = last.layer;
    spot = last.spot;
    paint();
  };

  // ---- The fixed parts of the page
  const layerRow = make("div", { className: "choice" });
  layerRow.setAttribute("role", "group");
  layerRow.setAttribute("aria-label", "Layer");
  const back = button("Undo", takeBack);
  const drawing = make("div", { className: "keyboard" });
  const knobRow = make("div", { className: "controls knob" });
  const danger = make("p");
  const dangerCard = make("div", { className: "card note", hidden: true }, danger, button("Turn that off", () => turnOffErase()));
  const title = make("h2");
  const now = make("strong");
  const record = button("Press a key", () => {});
  recordKey(record, change);
  const same = button("Same as below", () => change(SAME));
  const nothing = button("Nothing", () => change(NOTHING));
  const groupRow = make("div", { className: "choice" });
  groupRow.setAttribute("role", "group");
  groupRow.setAttribute("aria-label", "Kind of action");
  const list = make("div", { className: "actions" });
  const hint = make("p", { className: "hint" });
  const picker = make(
    "div",
    { className: "card", hidden: true },
    make("div", { className: "controls" }, make("div", { className: "picked" }, title, now), record, same, nothing),
    groupRow,
    list,
  );
  const element = make(
    "div",
    { className: "cards" },
    make("div", { className: "card" }, make("div", { className: "controls" }, layerRow, back), drawing, knobRow, hint),
    dangerCard,
    picker,
  );

  // ---- Keys that erase the whole keyboard. They come from the factory, right next to normal ones.
  const erasers = () => desk.contents.layers.flatMap((codes, on) => desk.board.keys.filter(({ at }) => codes[at] === ERASE).map((key) => ({ on, key })));
  const turnOffErase = async () => {
    try {
      for (const { on, key } of erasers()) await write({ layer: on, spot: { key: key.at }, code: NOTHING });
    } catch (error) {
      say(error);
    }
    paint();
  };

  // ---- Drawing
  const chip = (text: string, on: boolean, onClick: () => void) => {
    const element = button(text, onClick, "chip");
    element.setAttribute("aria-pressed", String(on));
    return element;
  };
  const pick = (next: Spot) => {
    spot = next;
    paint();
  };
  const nameOf = (key: Key) => (key === desk.board.knob ? "Knob press" : describe(key.first, desk.around).long);
  const mark = (element: HTMLElement, at: Spot, name: string): Words => {
    const own = codeAt(layer, at);
    const words = describe(seenAt(layer, at), desk.around);
    const long = own === SAME && layer > 0 ? `${words.long}, same as on ${desk.layers[desk.layers[layer].below].name}` : words.long;
    element.classList.toggle("through", own === SAME && layer > 0);
    element.title = `${name}: ${long}`;
    element.setAttribute("aria-label", element.title);
    element.setAttribute("aria-pressed", String(spot !== undefined && sameSpot(spot, at)));
    return { short: words.short, long };
  };
  const drawKey = (key: Key) => {
    const at: Spot = { key: key.at };
    const element = button("", () => pick(at), key === desk.board.knob ? "key round" : "key");
    element.dataset.at = String(key.at);
    element.append(make("span", {}, mark(element, at, nameOf(key)).short));
    for (const [name, value] of Object.entries({ "--x": key.x, "--y": key.y, "--w": key.w, "--h": key.h })) element.style.setProperty(name, String(value));
    return element;
  };

  function paint(): void {
    desk.nameLayers();
    const { board, contents, layers, around } = desk;
    layerRow.replaceChildren(...layers.map(({ name }, on) => chip(name, on === layer, () => ((layer = on), paint()))));
    back.disabled = undo.length === 0;
    drawing.style.setProperty("--units", String(board.width));
    const focused = document.activeElement instanceof HTMLElement && drawing.contains(document.activeElement) ? document.activeElement.dataset.at : undefined;
    drawing.replaceChildren(...drawnKeys(board, contents.layers).map(drawKey));
    if (focused) drawing.querySelector<HTMLElement>(`[data-at="${focused}"]`)?.focus();

    const right = rightTurn(board, contents.knob);
    const turns = contents.knob.length === 0 ? [] : ([["Turn left", right ? 0 : 1], ["Turn right", right]] as const);
    knobRow.replaceChildren(
      ...turns.map(([name, turn]) => {
        const element = button("", () => pick({ turn }));
        element.append(`${name}: `, make("strong", {}, mark(element, { turn }, name).short || "Nothing"));
        return element;
      }),
    );
    if (turns.length > 0) knobRow.prepend(make("h2", {}, "Knob"));
    hint.textContent =
      layer === 0
        ? "Click a key to change it. The change is on the keyboard right away and stays there, also on other PCs."
        : `These work ${around.layers[layer] === "Fn" ? "while you hold Fn" : `on ${around.layers[layer]}`}. Gray keys do the same as on ${layers[layers[layer].below].name}.`;

    const dangers = erasers().map(({ on, key }) => `${layers[on].name} + ${describe(key.first, around).short}`);
    dangerCard.hidden = dangers.length === 0;
    danger.textContent = `${dangers.join(" and ")} ${dangers.length > 1 ? "erase" : "erases"} everything you set on this keyboard. It came like that from the factory.`;

    picker.hidden = !spot;
    if (spot) paintPicker(spot);
  }

  function paintPicker(at: Spot): void {
    const { board, contents, layers, around } = desk;
    const key = "key" in at ? drawnKeys(board, contents.layers).find((one) => one.at === at.key) : undefined;
    const name = key ? nameOf(key) : "turn" in at && at.turn === rightTurn(board, contents.knob) ? "Knob, turn right" : "Knob, turn left";
    const code = codeAt(layer, at);
    title.textContent = `${name}, on ${layers[layer].name}`;
    now.textContent = mark(make("i"), at, name).long;
    same.hidden = layer === 0;
    const groups = makeGroups(around.layers, contents.macros.length, board.wireless);
    groupRow.replaceChildren(...groups.map((one) => chip(one.name, one.name === group, () => ((group = one.name), paint()))));
    list.replaceChildren(
      ...(groups.find((one) => one.name === group) ?? groups[0]).codes.map((action) => {
        const { short, long } = describe(action, around);
        // Names that say everything on their own are short. The others show what they do.
        const element = button(["Typing", "Moving", "F keys", "Numpad", "Macros"].includes(group) ? short : long, () => change(action));
        element.title = long;
        element.setAttribute("aria-pressed", String(action === code));
        return element;
      }),
    );
  }

  return {
    element,
    show(next) {
      desk = next;
      if (boardId !== desk.board.id) spot = undefined;
      boardId = desk.board.id;
      undo = [];
      if (layer >= desk.layers.length) layer = 0;
      paint();
    },
  };
}
