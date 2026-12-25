// Clicks through the running app: convert, download, cancel, retry. Start it with check-app.ps1.
// Usage: node check_app.mjs <folder with test files> <output folder> <screenshot folder> [--online]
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

check("both tools are on the left", (await app.eval(`[...document.querySelectorAll("nav button")].map((b) => b.textContent).join()`)) === "Converter,Downloads");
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

await app.send("Emulation.setDeviceMetricsOverride", { width: 704, height: 461, deviceScaleFactor: 1, mobile: false });
await shot("7-smallest-window");
check("nothing sticks out in the smallest window", await app.eval(`document.documentElement.scrollWidth <= innerWidth`));

check("no errors in the page", app.logs.length === 0, app.logs);
finish();
