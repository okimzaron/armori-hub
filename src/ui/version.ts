/** The version under the name of the app. Click it to look for a new one. Once that is downloaded, it is the Update button. */
import { listen } from "@tauri-apps/api/event";
import { backend } from "../backend.ts";
import { byId, notify } from "./dom.ts";

export async function showVersion(current: string): Promise<void> {
  const button = byId<HTMLButtonElement>("version");
  let ready = "";

  const show = () => {
    button.textContent = ready ? `Update to ${ready}` : `Version ${current}`;
    button.title = ready ? "Restarts into the new version. Or just close the app: then it goes in by itself." : "Look for a new version";
    button.classList.toggle("ready", ready !== "");
  };
  button.addEventListener("click", async () => {
    button.disabled = true;
    try {
      if (ready) {
        await backend.installUpdate();
      } else {
        button.textContent = "Looking…";
        if (!(await backend.lookForUpdate())) notify("You have the newest version.");
      }
    } catch (error) {
      notify(String(error));
    }
    button.disabled = false;
    show();
  });
  show();
  await listen<string>("update-ready", ({ payload }) => {
    ready = payload;
    show();
  });
}
