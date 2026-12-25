// Clicks through the voice page. Start it with check-app.ps1 -Voice, which makes the speaker play the part of VB-CABLE.
// Usage: node check_voice.mjs <folder with test files> <screenshot folder> <first | again> [leave-muted]
// The mic is muted the whole time and sounds play very softly, or else the speaker would squeal.
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { connect, makeChecker, makeHands, sleep } from "./cdp.mjs";

const [input, shots, round, after] = process.argv.slice(2);
const { check, finish } = makeChecker();
const app = await connect("tauri.localhost");
await app.send("Page.enable");
await sleep(800);
const { click, clickText, text, ask, slide, press, drop } = makeHands(app);
const shot = async (name) => writeFileSync(join(shots, `${name}.png`), await app.screenshot());
const pressForReal = (keys) => execFileSync("powershell", ["-NoProfile", "-File", join(import.meta.dirname, "press-keys.ps1"), ...keys.map(String)]);
const HOTKEY = [0x11, 0x12, 0x10, 0x79]; // Ctrl + Alt + Shift + F10
const notice = () => text("#notice");
const saved = async () => (await ask("load_state")).voice;
const names = () => app.eval(`[...document.querySelectorAll(".sounds li span")].map((name) => name.textContent).join()`);
const plays = () => app.eval(`[...document.querySelectorAll(".sounds .play")].map((button) => button.textContent).join()`);
const pressed = () => app.eval(`[...document.querySelectorAll('#page-voice .chip[aria-pressed="true"]')].map((chip) => chip.textContent).join()`);

if (round === "again") {
  try {
    await click("#tab-convert");
    await sleep(1200);
    const now = await ask("voice_now");
    check("after a restart the voice is on by itself", now.on && now.problem === null, now);
    check("every page shows that it is on", (await text("#tab-voice .badge")) === "On", await text("#tab-voice .badge"));
    pressForReal(HOTKEY);
    await sleep(700);
    check("the sound hotkey still works, on any page", (await ask("voice_now")).playing?.endsWith("song.wav"), await ask("voice_now"));
    check("no errors in the page", app.logs.length === 0, app.logs);
  } finally {
    await ask("set_mic_muted", { muted: after === "leave-muted" });
  }
  finish();
}

const before = await ask("mic_state");
console.log("mic before:", before.name, before.volume, before.muted ? "muted" : "on");
await ask("set_mic_muted", { muted: true });
await click("#tab-voice");
await sleep(500);
const cards = await app.eval(`[...document.querySelectorAll("#page-voice .card")].map((card) => !!card.offsetParent).join()`);
check("no install card, a warning about the output, and the three cards", cards === "false,true,true,true,true", cards);

await slide("How loud the sounds are", 5);
await drop([join(input, "song.wav"), join(input, "clip.mp4"), join(input, "photo one.png")]);
await sleep(600);
check("dropped sounds and videos are added", (await names()) === "song,clip", await names());
check("a picture is refused", (await notice()).includes("Only sounds"), await notice());
await drop([join(input, "song.wav")]);
await sleep(300);
check("the same sound is not added twice", (await names()) === "song,clip", await names());
await click(".sounds .play");
await sleep(300);
check("a sound needs the voice changer", (await notice()).startsWith("Turn the voice changer on"), await notice());

await click(".power");
await sleep(900);
const now = await ask("voice_now");
check("it turns on", now.on && now.problem === null && (await text(".power")).startsWith("On"), now);
await click(".sounds .play");
// The tools were copied a moment ago, so Windows still checks FFmpeg. That can take a few seconds, once.
let loudest = 0;
const clicked = Date.now();
while (loudest < 0.0001 && Date.now() - clicked < 8000) {
  await sleep(30);
  loudest = Math.max(loudest, (await ask("voice_now")).level);
}
console.log(`the first sound came after ${Date.now() - clicked} ms`);
check("the sound goes out", loudest > 0.0001, loudest);
check("its button says Stop", (await plays()) === "Stop,Play", await plays());
await sleep(3200);
check("at the end it says Play again", (await plays()) === "Play,Play", await plays());
await click(".sounds li:nth-child(2) .play");
await sleep(500);
check("a video plays too", (await plays()) === "Play,Stop", await plays());
await click(".sounds .play");
await sleep(400);
check("another sound takes over", (await plays()) === "Stop,Play", await plays());
await click(".sounds .play");
await sleep(400);
check("a second click stops it", (await plays()) === "Play,Play", await plays());

const setKey = async (row) => {
  await click(`.sounds li:nth-child(${row}) button[title="Set a hotkey"]`);
  await press("F10", { ctrlKey: true, altKey: true, shiftKey: true });
  await sleep(500);
};
await setKey(1);
check("a sound gets a hotkey", (await text(`.sounds li:nth-child(1) button[title="Set a hotkey"]`)) === "Ctrl + Alt + Shift + F10");
pressForReal(HOTKEY);
await sleep(600);
check("the hotkey plays it", (await plays()) === "Stop,Play", await plays());
await shot("14-voice-playing");
pressForReal(HOTKEY);
await sleep(500);
check("the hotkey stops it", (await plays()) === "Play,Play", await plays());
await setKey(2);
check("the same hotkey twice is refused", (await notice()).includes("already used") && (await saved()).sounds[1].hotkey === "", await notice());
pressForReal(HOTKEY);
await sleep(600);
check("and the first one still works", (await plays()) === "Stop,Play", await plays());
await click(".sounds .play");

for (const name of ["Normal", "Deep", "High", "Chipmunk", "Monster", "Robot", "Radio", "Cave", "E-girl", "Goth mommy", "Normal mommy"]) {
  await clickText(name);
  await sleep(250);
  check(`voice: ${name}`, (await pressed()) === name && (await ask("voice_now")).problem === null, await pressed());
}
await clickText("Robot");
await sleep(250);
await slide("Pitch", 3);
await sleep(400);
const settings = await saved();
check("robot with your own pitch", settings.voice === "robot" && settings.pitch === 3 && (await pressed()) === "Robot", settings);
await clickText("Deep");
await sleep(250);
await slide("Pitch", -5);
await sleep(400);
check("your own pitch is not Deep any more", (await pressed()) === "" && (await text("#page-voice output")) === "-5", await pressed());

await click("#page-voice input[type=checkbox]");
await sleep(300);
check("your own voice in your headphones", (await saved()).hear);
const twice = await app.eval(`__TAURI_INTERNALS__.invoke("hear_myself", { on: true }).then(() => "allowed", String)`);
check("you never hear yourself twice", twice.includes("already hear yourself"), twice);
await click("#page-voice input[type=checkbox]");
await sleep(300);

await click(`.sounds li:nth-child(2) button[title="Take out"]`);
await sleep(300);
check("a sound can be taken out", (await names()) === "song", await names());
await clickText("Monster");
await sleep(300);
await app.send("Emulation.setDeviceMetricsOverride", { width: 704, height: 461, deviceScaleFactor: 1, mobile: false });
await sleep(200);
const size = await app.eval(`(() => { const main = document.querySelector("main"); return { needs: main.scrollWidth, has: main.clientWidth }; })()`);
check("nothing sticks out in the smallest window", size.needs <= size.has, size);
await shot("15-voice-smallest-window");
await app.send("Emulation.clearDeviceMetricsOverride");
await click(".power");
await sleep(400);
check("it turns off", !(await ask("voice_now")).on);
await click(".power"); // the next round looks if it comes back on
await sleep(500);
check("no errors in the page", app.logs.length === 0, app.logs);
finish();
