// Clicks through the keyboard page. Start it with check-app.ps1 -Keyboard, which gives the app a file in place of a keyboard.
// Usage: node check_keyboard.mjs <that file> <screenshot folder>
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { BOARDS } from "../src/keyboard/boards.ts";
import { factory } from "../src/keyboard/factory.ts";
import { connect, makeChecker, makeHands, sleep } from "./cdp.mjs";

const [file, shots] = process.argv.slice(2);
const { check, finish } = makeChecker();
const app = await connect("tauri.localhost");
await app.send("Page.enable");
await sleep(800);
const { click, clickText, text, slide, press } = makeHands(app);
const shot = async (name) => writeFileSync(join(shots, `${name}.png`), await app.screenshot());
/** What is set on the keyboard. The app may be writing the file right now, so a half written one is read again. */
const onKeyboard = () => {
  for (let tries = 1; ; tries++) {
    try {
      return JSON.parse(readFileSync(file, "utf8"));
    } catch (error) {
      if (tries === 20) throw error;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 10);
    }
  }
};
const plugIn = (id, change = (contents) => contents) => writeFileSync(file, JSON.stringify(change(factory(BOARDS.find((board) => board.id === id)))));
const visible = (selector) => app.eval(`!!document.querySelector(${JSON.stringify(selector)})?.offsetParent`);
const page = () => app.eval(`document.querySelector("#page-keyboard").innerText`);
const key = (row, col) => click(`.key[data-at="${row * 15 + col}"]`);
/** Waits until something is true, up to 5 seconds. */
const until = async (test) => {
  for (let tries = 0; tries < 50; tries++) {
    if (await test()) return true;
    await sleep(100);
  }
  return false;
};
const holds = async (name, read, wanted) => {
  const same = () => existsSync(file) && JSON.stringify(read(onKeyboard())) === JSON.stringify(wanted);
  check(name, await until(async () => same()), read(onKeyboard()));
};
const at = (layer, row, col) => ({ layers }) => layers[layer][row * 15 + col];

// ---- Plugging in
await click("#tab-keyboard");
check("without a keyboard it says so", await until(async () => (await page()).includes("No keyboard found")), await page());
await shot("16-keyboard-missing");
plugIn("wired-us");
check("it finds a keyboard by itself", await until(() => visible(".keyboard")), await page());
check("it knows which one", (await page()).includes("RK R75, wired"), await page());
check("all keys are there", (await app.eval(`document.querySelectorAll(".key").length`)) === 81);

// ---- Keys
await key(3, 0);
await clickText("Press a key");
await press("KeyC", { ctrlKey: true });
await holds("Caps Lock becomes Ctrl + C", at(0, 3, 0), 0x0106);
check("the key shows it", await until(async () => (await text(`.key[data-at="45"]`)) === "Ctrl+C"), await text(`.key[data-at="45"]`));
await clickText("Press a key");
await press("Escape");
await holds("Esc is a key too", at(0, 3, 0), 0x29);
await clickText("Undo");
await clickText("Undo");
await holds("undo brings the old key back", at(0, 3, 0), 0x39);
check("the erase key is pointed out", (await page()).includes("Fn + Space erases everything"), await page());
await clickText("Fn");
await key(1, 5);
await clickText("Music");
await clickText("Volume up");
await holds("Fn + 5 is volume up", at(1, 1, 5), 0xa9);
await shot("17-keyboard-fn-layer");
await clickText("Same as below");
await holds("and the same as below again", at(1, 1, 5), 1);
await clickText("Turn that off");
await holds("the erase key is off", at(1, 5, 5), 0);
check("and the warning is gone", await until(async () => !(await page()).includes("erases everything")), await page());
await clickText("Main");
await click(".knob button:last-child");
await clickText("Shortcuts");
await clickText("Undo (Ctrl+Z)");
await holds("the knob undoes to the right", ({ knob }) => knob[0], [0xaa, 0x011d]);
await clickText("Undo");
await holds("undo works for the knob", ({ knob }) => knob[0], [0xaa, 0xa9]);
await key(0, 14);

// ---- Macros. Two buttons have this name: the first is the part, the last is the list for a key.
await clickText("Macros");
check("the macro part opens", await until(() => visible(".steps")));
await clickText("+ Text");
const type = (selector, value) => app.eval(`(() => { const field = document.querySelector(${JSON.stringify(selector)}); field.value = ${JSON.stringify(value)}; field.dispatchEvent(new Event("input")); })()`);
await type(".steps textarea", "good gamé");
check("signs that can't be typed are left out", (await text("#notice")).includes("é"), await text("#notice"));
await clickText("+ Wait");
await type(".steps input", "250");
await clickText("+ Keys");
await click(".steps li:last-child .keycap");
await press("KeyS", { ctrlKey: true });
await click(`.steps li:last-child button[title="Move up"]`);
await shot("18-keyboard-macro");
await clickText("Save macro");
const wanted = [..."good gam"].map((sign) => sign.charCodeAt(0)).concat([1, 2, 0xe0, 1, 1, 0x16, 1, 3, 0xe0], [1, 4, 50, 53, 48, 124]);
await holds("the macro is saved", ({ macros }) => macros[0], wanted);
await clickText("M2");
await clickText("+ Hold a key");
await clickText("M1 •");
check("a macro comes back as the same steps", (await app.eval(`document.querySelectorAll(".steps li").length`)) === 3);
await click(`.steps li:last-child button[title="Take out"]`);
await clickText("Save macro");
await holds("a step can be taken out", ({ macros }) => macros[0], wanted.slice(0, -6));
await clickText("+ Text");
await type(".steps li:last-child textarea", "x".repeat(600));
check("too much text can't be saved", (await page()).includes("Too long") && (await app.eval(`[...document.querySelectorAll("button")].find((b) => b.textContent === "Save macro").disabled`)));
await clickText("Keys");
await app.eval(`[...document.querySelectorAll("button")].findLast((b) => b.offsetParent && b.textContent === "Macros").click()`);
await clickText("M1");
await holds("a macro on the knob press", at(0, 0, 14), 0x7700);

// ---- Lights
await clickText("Lights");
await sleep(200);
await app.eval(`(() => { const effect = document.querySelector("#page-keyboard select"); effect.value = "5"; effect.dispatchEvent(new Event("change")); })()`);
await slide("Brightness", 100);
await slide("Speed", 40);
await type(`input[type="color"]`, "#00ff00");
check("nothing is stored while your hand moves", onKeyboard().lights.effect === 13, onKeyboard().lights);
await holds("the lights are stored after a moment", ({ lights }) => lights, { brightness: 100, effect: 5, speed: 40, hue: 85, saturation: 255 });
await shot("19-keyboard-lights");

// ---- Backup
await clickText("Backup");
await sleep(200);
await shot("20-keyboard-backup");
await clickText("Reset all keys");
await sleep(300);
check("a reset asks first", at(0, 0, 14)(onKeyboard()) === 0x7700);
await clickText("Click again to reset every key");
await holds("then all keys are back", at(0, 0, 14), 0xa8);
await holds("and the macros stay", ({ macros }) => macros[0], wanted.slice(0, -6));

// ---- Other keyboards
rmSync(file);
check("it notices when you unplug it", await until(async () => (await page()).includes("No keyboard found")), await page());
plugIn("wireless", (contents) => ({ ...contents, knob: [[0x7827, 0x7828], ...contents.knob.slice(1)] }));
await clickText("Try again");
check("the wireless one is found", await until(async () => (await page()).includes("RK R75, wireless")), await page());
await clickText("Keys");
check("with its Mac layers", (await page()).includes("Mac Fn"), await page());
check("its knob turns the other way", (await text(".knob button:last-child")) === "Turn right: Light +", await text(".knob button:last-child"));
await key(2, 1);
await clickText("More");
check("and it has keys for Bluetooth", (await page()).includes("Bluetooth device 1"));
await app.send("Emulation.setDeviceMetricsOverride", { width: 704, height: 461, deviceScaleFactor: 1, mobile: false });
for (const part of ["Keys", "Macros", "Lights", "Backup"]) {
  await clickText(part);
  await sleep(150);
  const size = await app.eval(`(() => { const main = document.querySelector("main"); return { needs: main.scrollWidth, has: main.clientWidth }; })()`);
  check(`nothing sticks out in the smallest window: ${part}`, size.needs <= size.has, size);
}
await clickText("Keys");
await sleep(150);
await shot("21-keyboard-smallest-window");
const cut = await app.eval(`[...document.querySelectorAll(".key")].filter((key) => key.scrollWidth > key.clientWidth + 1 || key.scrollHeight > key.clientHeight + 1).map((key) => key.textContent).join()`);
check("the names fit on the keys", cut === "", cut);
const broken = await app.eval(`[...document.querySelectorAll(".key span")].filter((name) => /^\\w+$/.test(name.textContent) && name.offsetHeight > 1.5 * parseFloat(getComputedStyle(name).fontSize)).map((name) => name.textContent).join()`);
check("no word is broken in two", broken === "", broken);
await app.send("Emulation.clearDeviceMetricsOverride");
rmSync(file);
await sleep(2500);
plugIn("wired-uk", (contents) => ({ ...contents, layers: contents.layers.map((layer) => layer.fill(4)) }));
check("a strange keyboard is left alone", await until(async () => (await page()).includes("I don't know this keyboard")), await page());

check("no errors in the page", app.logs.length === 0, app.logs);
finish();
