// Clicks through the running app: convert, download, cancel, retry. Start it with check-app.ps1.
// Usage: node check_app.mjs <folder with test files> <output folder> <screenshot folder> [--online] [--first-start]
// At the end the mic is muted, unless it was already, so check-app.ps1 can test the question about it.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, makeChecker, sleep } from "./cdp.mjs";

const [input, output, shots] = process.argv.slice(2);
const online = process.argv.includes("--online");
const { check, finish } = makeChecker();
const app = await connect("tauri.localhost");

await app.send("Page.enable");
await sleep(800);

const shot = async (name) => writeFileSync(join(shots, `${name}.png`), await app.screenshot());
const click = (selector) => app.eval(`document.querySelector(${JSON.stringify(selector)}).click()`);
const clickText = (text) => app.eval(`[...document.querySelectorAll("button")].find((b) => b.offsetParent && b.textContent === ${JSON.stringify(text)}).click()`);
const jobs = () => app.eval(`[...document.querySelectorAll("section:not([hidden]) > .job-area article")].map((row) => ({ state: row.dataset.state, name: row.querySelector("strong").textContent, text: row.querySelector("p").textContent }))`);
const until = async (test, seconds) => {
  const end = Date.now() + seconds * 1000;
  let list = await jobs();
  while (!test(list) && Date.now() < end) { await sleep(150); list = await jobs(); }
  return list;
};
const settled = (list) => list.length > 0 && list.every((job) => !["waiting", "working"].includes(job.state));
// Drops files without a mouse: finds the listener that Tauri keeps for this event and calls it.
const drop = (paths) => app.eval(`(() => {
  const event = "tauri://drag-drop";
  const lists = Object.getOwnPropertyNames(window).filter((name) => !name.startsWith("webkit")).map((name) => window[name]?.[event]).filter(Boolean);
  for (const id of Object.getOwnPropertyNames(lists[0])) if (lists[0][id].handlerId) __TAURI_INTERNALS__.runCallback(lists[0][id].handlerId, { event, id: 0, payload: { paths: ${JSON.stringify(paths)}, position: { x: 10, y: 10 } } });
})()`);

// ---- The first start: the app gets its tools while you can already use it
const setup = () => app.eval(`({ hidden: document.querySelector("#setup").hidden, text: document.querySelector("#setup-text").textContent })`);
if (process.argv.includes("--first-start")) {
  check("the bar on top shows the download", /ready: \d+%/.test((await setup()).text), await setup());
  await drop([join(input, "photo one.png")]);
  await sleep(400);
  await clickText("Convert");
  await sleep(1500);
  check("a job waits for the tools", (await jobs())[0]?.text === "Waiting for the tools", await jobs());
  await shot("0-first-start");
  const start = Date.now();
  while (!(await setup()).hidden && Date.now() - start < 400_000) await sleep(500);
  console.log(`tools ready after ${Math.round((Date.now() - start) / 1000)} s`);
  const [job] = await until(settled, 20);
  check("then the job runs", job.state === "done", job);
  check("no errors in the page", app.logs.length === 0, app.logs);
  finish();
}
check("no bar on top when the tools are there", (await setup()).hidden, await setup());

check("all tools are on the left", (await app.eval(`[...document.querySelectorAll("nav button")].map((b) => b.textContent).join()`)) === "Converter,Downloads,Mic");
check("the output folder is shown", (await app.eval(`document.querySelector("#folder").textContent`)) === output);
await shot("1-converter-empty");

// ---- Converter
await click("#tab-download");
await drop([join(input, "clip.mp4"), join(input, "song.wav"), join(input, "photo one.png"), join(input, "notes.txt")]);
await sleep(500);
check("dropped files open the converter", await app.eval(`!document.querySelector("#page-convert").hidden`));
const groups = await app.eval(`[...document.querySelectorAll(".group:not([hidden]) label strong")].map((s) => s.textContent).join()`);
check("files are sorted by kind", groups === "1 video,1 sound,1 picture", groups);
check("a wrong file is mentioned", (await app.eval(`document.querySelector("#notice").textContent`)).includes("can't convert"));
await shot("2-converter-ready");
await clickText("Convert");
let list = await until(settled, 40);
check("all three are done", list.length === 3 && list.every((job) => job.state === "done"), list);
for (const name of ["clip.mp4", "song.mp3", "photo one.jpg"]) check(`${name} exists`, existsSync(join(output, name)));
check("no work folders left", readdirSync(output).every((name) => !name.startsWith(".")), readdirSync(output));

// ---- Cancel and try again
await drop([join(input, "long.mp4")]);
await sleep(400);
await clickText("Convert");
list = await until((now) => /\d+%/.test(now[0]?.text ?? "") && now[0].state === "working", 25);
check("progress is shown", /Converting \d+%/.test(list[0]?.text), list[0]);
await shot("3-converter-working");
await click('article[data-state="working"] .icon');
list = await until(settled, 10);
check("cancel works", list[0].state === "cancelled", list[0]);
check("cancel leaves nothing behind", !readdirSync(output).some((name) => name.includes("long") || name.startsWith(".")), readdirSync(output));
await clickText("Clear finished");
check("clear empties the list", (await jobs()).length === 0);

// ---- Downloads
await click("#tab-download");
await app.eval(`document.querySelector("textarea").value = "hello"`);
await clickText("Download");
await sleep(200);
check("no link, no download", (await app.eval(`document.querySelector("#notice").textContent`)).includes("Paste a link"));
await shot("4-downloads-empty");
if (online) {
  const add = async (link, type) => {
    await clickText(type);
    await app.eval(`document.querySelector("textarea").value = ${JSON.stringify(link)}`);
    await clickText("Download");
    await sleep(300);
  };
  const film = "https://www.youtube.com/watch?v=YE7VzlLtp-4"; // Big Buck Bunny, a free film by Blender
  await clickText("Video (MP4)");
  await clickText("360p");
  await add(film, "Video (MP4)");
  await add(film, "Sound (MP3)");
  await add("https://www.twitch.tv/nasa/clip/CheerfulBlazingMeatloafOneHand-NJofsCsfbdpdF97d", "Video (MP4)");
  await add("https://x.com/NASAScience_/status/2122389237131526273", "Video (MP4)");
  await add("https://www.youtube.com/watch?v=AAAAAAAAAAA", "Video (MP4)");
  list = await until((now) => now.some((job) => /[1-9]\d?%/.test(job.text)), 40);
  await shot("5-downloads-working");
  list = await until(settled, 100);
  console.log(list);
  check("the missing video says so", list[0].text.startsWith("This video is gone"), list[0]);
  check("the video, the sound, the Twitch clip and the X video are done", list.slice(1).every((job) => job.state === "done"), list);
  await shot("6-downloads-done");
  await clickText("Update downloader");
  const news = () => app.eval(`document.querySelector("#notice").textContent`);
  for (let i = 0; i < 60 && !/downloader/i.test(await news()); i++) await sleep(500);
  check("the downloader updates", /\d{4}\.\d\d\.\d\d/.test(await news()), await news());
}

// ---- Mic. Uses the real one, and puts its volume and mute back at the end.
const ask = (command, args = {}) => app.eval(`__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`);
const before = await ask("mic_state");
console.log("mic before:", before.name, before.volume, before.muted ? "muted" : "on");
const text = (selector) => app.eval(`document.querySelector(${JSON.stringify(selector)}).textContent`);
const page = "#page-mic";
try {
if (before.muted) await ask("set_mic_muted", { muted: false });
await click("#tab-mic");
await sleep(500);
check("the mic page shows the volume of Windows", (await text(`${page} output`)) === `${before.volume}%`, await text(`${page} output`));
check("both device lists are filled", await app.eval(`[...document.querySelectorAll("#page-mic select")].every((list) => list.options.length >= 2)`));
await shot("8-mic");
await app.eval(`(() => { const slider = document.querySelector("#page-mic input[type=range]"); slider.value = 42; slider.dispatchEvent(new Event("input")); })()`);
await sleep(300);
check("the slider sets the volume", (await ask("mic_state")).volume === 42);
await click(".mute");
await sleep(300);
check("the button mutes", (await ask("mic_state")).muted && (await text(".mute")).startsWith("Muted"));
await click("#tab-download");
check("every page shows that you are muted", (await text("#tab-mic .badge")) === "Muted");
await shot("9-muted-on-another-page");
await click("#tab-mic");
await click(".mute");

const press = (code, held = {}) => app.eval(`window.dispatchEvent(new KeyboardEvent("keydown", ${JSON.stringify({ code, cancelable: true, ...held })}))`);
const pressForReal = (keys) => execFileSync("powershell", ["-NoProfile", "-File", join(import.meta.dirname, "press-keys.ps1"), ...keys.map(String)]);
await clickText("Set a hotkey");
await press("KeyM");
check("a key you type with is refused", (await text("#notice")).includes("You type with that key"));
await press("F11", { ctrlKey: true, altKey: true, shiftKey: true });
await sleep(400);
check("the hotkey is shown", (await text("#page-mic strong")) === "Ctrl + Alt + Shift + F11", await text("#page-mic strong"));
pressForReal([0x11, 0x12, 0x10, 0x7a]);
await sleep(500);
check("the hotkey mutes", (await ask("mic_state")).muted);
await shot("10-mic-muted");
pressForReal([0x11, 0x12, 0x10, 0x7a]);
await sleep(500);
check("the hotkey unmutes", !(await ask("mic_state")).muted);
await clickText("Remove");
await sleep(300);
pressForReal([0x11, 0x12, 0x10, 0x7a]);
await sleep(300);
check("a removed hotkey does nothing", !(await ask("mic_state")).muted);

await app.eval(`(() => { const slider = document.querySelectorAll("#page-mic input[type=range]")[1]; slider.value = 1; slider.dispatchEvent(new Event("input")); })()`);
await sleep(300);
await clickText("Hear yourself");
let loudest = 0;
for (let i = 0; i < 15; i++) { await sleep(100); loudest = Math.max(loudest, (await ask("mic_state")).peak); }
const hearing = await ask("mic_state");
check("hear yourself runs", hearing.hearing && !hearing.problem, hearing);
check("the level bar gets sound", loudest > 0, loudest);
await shot("11-hear-yourself");
await clickText("Stop");
await sleep(300);
check("hear yourself stops", !(await ask("mic_state")).hearing);
} finally {
  await ask("set_mic_volume", { volume: before.volume });
  await ask("set_mic_muted", { muted: before.muted });
}
await app.send("Emulation.setDeviceMetricsOverride", { width: 704, height: 461, deviceScaleFactor: 1, mobile: false });
await shot("12-smallest-window");
for (const page of ["mic", "download", "convert"]) {
  await click(`#tab-${page}`);
  const size = await app.eval(`(() => { const main = document.querySelector("main"); return { needs: main.scrollWidth, has: main.clientWidth }; })()`);
  check(`nothing sticks out in the smallest window: ${page}`, size.needs <= size.has, size);
}
await shot("7-smallest-window");

check("no errors in the page", app.logs.length === 0, app.logs);
await ask("set_mic_muted", { muted: false });
await ask("set_mic_muted", { muted: true }); // check-app.ps1 answers the question about it
finish();
