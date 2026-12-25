// Puts the signed installer in release/ and writes latest.json, the file that installed copies read
// to see if there is a newer version. Run it after a signed build (see .github/workflows/release.yml).
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";

const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const { plugins } = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
// ".../releases/latest/download/latest.json" -> ".../releases/download/v1.2.3"
const downloads = plugins.updater.endpoints[0].replace("latest/download/latest.json", `download/v${version}`);

const built = `src-tauri/target/release/bundle/nsis/Armori Hub_${version}_x64-setup.exe`;
const name = `Armori-Hub_${version}_x64-setup.exe`; // GitHub does not keep spaces in names

rmSync("release", { recursive: true, force: true });
mkdirSync("release");
copyFileSync(built, `release/${name}`);
const signature = readFileSync(`${built}.sig`, "utf8").trim();
const platforms = { "windows-x86_64": { url: `${downloads}/${name}`, signature } };
writeFileSync("release/latest.json", JSON.stringify({ version, platforms }, null, 2));
console.log(`release/ is ready for v${version}`);
