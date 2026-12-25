// Checks that an installed copy updates itself. check-update.ps1 installs the copy and starts this.
// Usage: node check_update.mjs <folder with both installers> <the installed exe> <screenshot folder>
// It plays the part of GitHub: a tiny web server on this PC with latest.json and the new installer.
import { execFileSync, spawn } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { basename, join } from "node:path";
import { connect, makeChecker, makeHands, sleep } from "./cdp.mjs";

const [folder, exe, shots] = process.argv.slice(2);
const { check, finish } = makeChecker();
const installer = readFileSync(join(folder, "new.exe"));
const signature = readFileSync(join(folder, "new.exe.sig"), "utf8").trim();
const broken = Buffer.from(installer);
broken[broken.length >> 1] ^= 1; // one changed bit
let sent = broken;
let downloads = 0;

const server = createServer((request, reply) => {
  if (request.url === "/new.exe") {
    downloads++;
    return reply.end(sent);
  }
  const url = `http://127.0.0.1:${server.address().port}/new.exe`;
  reply.end(JSON.stringify({ version: "0.0.2", platforms: { "windows-x86_64": { url, signature } } }));
});
await new Promise((resolve) => server.listen(9445, "127.0.0.1", resolve));

const powershell = (command) => execFileSync("powershell", ["-NoProfile", "-Command", command], { encoding: "utf8" }).trim();
// Never look into the exe itself here: the installer gives up when another program has it open.
const installed = () => powershell(`(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Armori Hub Test' -ErrorAction SilentlyContinue).DisplayVersion`);
const running = () => powershell(`@(Get-Process '${basename(exe, ".exe")}' -ErrorAction SilentlyContinue).Count`) !== "0";
const until = async (test, seconds) => {
  const end = Date.now() + seconds * 1000;
  while (Date.now() < end) {
    if (await test()) return true;
    await sleep(300);
  }
  return false;
};
const open = async () => {
  spawn(exe, { detached: true, stdio: "ignore" }).unref();
  const app = await connect("tauri.localhost");
  await sleep(800);
  return { ...app, ...makeHands(app) };
};
const version = (app) => app.text("#version");
const tray = (what) => powershell(`& '${join(import.meta.dirname, "tray.ps1")}' (Get-Process '${basename(exe, ".exe")}').Id ${what}`);

// ---- A changed installer is refused, and the Update button installs the right one
let app = await open();
check("the old version is shown", (await version(app)) === "Version 0.0.1", await version(app));
await app.click("#version");
await until(async () => (await version(app)) !== "Looking…", 20);
check("a changed installer is refused", downloads > 0 && (await version(app)) === "Version 0.0.1", await version(app));
check("and it says that it did not work", (await app.text("#notice")).startsWith("Could not"), await app.text("#notice"));

sent = installer;
await app.click("#version");
check("the update is ready", await until(async () => (await version(app)) === "Update to 0.0.2", 20), await version(app));
const before = downloads;
await sleep(12_000); // the first look by itself comes 10 seconds after the start
check("the same version is not downloaded twice", downloads === before, downloads);
await app.send("Emulation.setDeviceMetricsOverride", { width: 704, height: 461, deviceScaleFactor: 1, mobile: false });
writeFileSync(join(shots, "update-ready.png"), await app.screenshot());
await app.click("#version");
check("the old app closes and the new one is installed", await until(() => installed().startsWith("0.0.2"), 40), installed());
app = await connect("tauri.localhost", 40_000);
await sleep(800);
app = { ...app, ...makeHands(app) };
check("the new version opens by itself", (await version(app)) === "Version 0.0.2", await version(app));
await app.click("#version");
await until(async () => (await version(app)) !== "Looking…", 20);
check("it knows it is the newest", (await app.text("#notice")) === "You have the newest version.", await app.text("#notice"));

// ---- Quitting installs it too. Nothing is clicked in the window this time.
tray("quit");
check("quitting without an update just closes", await until(() => !running(), 10));
execFileSync(join(folder, "old.exe"), ["/S"]);
check("the old version is back for the second round", installed().startsWith("0.0.1"), installed());
app = await open();
check("it finds the update by itself", await until(async () => (await version(app)) === "Update to 0.0.2", 30), await version(app));
tray("quit");
check("quitting installs the update", await until(() => installed().startsWith("0.0.2"), 40), installed());
await sleep(4000);
check("and the app stays closed", !running());

// ---- The installer starts while the app is still closing. It has to wait, or the update is lost.
app = await open();
spawn(join(folder, "old.exe"), ["/S", "/UPDATE"], { stdio: "ignore" });
await sleep(2500);
check("the installer waits for the app to close", running() && installed().startsWith("0.0.2"), installed());
tray("quit");
check("and then installs", await until(() => installed().startsWith("0.0.1"), 20), installed());
finish();
