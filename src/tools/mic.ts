/** The mic page. Volume and mute are the ones of Windows, so they count in Discord, games and everything else. */
import { listen } from "@tauri-apps/api/event";
import { backend, type MicNow, type MicSettings } from "../backend.ts";
import { icon, make, notify } from "../ui/dom.ts";
import { describeHotkey, readHotkey } from "./hotkey.ts";
import type { Tool } from "./tool.ts";

const FAST = 66; // while you look at the page, so the level bar is smooth
const SLOW = 1000; // on other pages, only for the "Muted" sign on the left

export const mic: Tool = {
  id: "mic",
  name: "Mic",
  icon: "mic",
  build(page, state, badge) {
    let settings = state.mic;
    let now: MicNow | undefined;
    const say = (error: unknown) => notify(String(error));

    // ---- The mic itself
    const picker = make("select");
    picker.setAttribute("aria-label", "Mic");
    const mute = make("button", { className: "mute" });
    const volume = makeSlider("Mic volume", (value) => backend.setMicVolume(value).catch(say));
    const level = make("div", { className: "level" }, make("div"));
    const trouble = make("p", { className: "bad", hidden: true });
    trouble.setAttribute("role", "status");
    mute.addEventListener("click", async () => {
      await backend.setMicMuted(!now?.muted).catch(say);
      await refresh();
    });

    // ---- Hotkey
    const keyText = make("strong");
    const setKey = make("button");
    const noKey = make("button", { className: "quiet" }, "Remove");
    const sounds = make("input", { type: "checkbox", checked: settings.sounds });
    let recording = false;
    const showKey = () => {
      keyText.textContent = recording ? "Press the keys now, or Esc to stop" : settings.hotkey ? describeHotkey(settings.hotkey) : "None yet";
      setKey.textContent = recording ? "Stop" : settings.hotkey ? "Change" : "Set a hotkey";
      noKey.hidden = recording || !settings.hotkey;
    };
    const record = (on: boolean) => {
      recording = on;
      showKey();
    };
    setKey.addEventListener("click", () => record(!recording));
    setKey.addEventListener("blur", () => record(false));
    noKey.addEventListener("click", () => save({ hotkey: "" }));
    sounds.addEventListener("change", () => save({ sounds: sounds.checked }));
    window.addEventListener("keydown", (event) => {
      if (!recording) return;
      event.preventDefault();
      if (event.code === "Escape") return record(false);
      const read = readHotkey(event);
      if (!read) return;
      if ("problem" in read) return notify(read.problem);
      record(false);
      save({ hotkey: read.hotkey });
    });

    // ---- Hear yourself
    const hear = make("button");
    const output = make("select");
    output.setAttribute("aria-label", "Where you hear yourself");
    const loudness = makeSlider("How loud you hear yourself", (value) => save({ loudness: value }));
    loudness.show(settings.loudness);
    hear.addEventListener("click", async () => {
      await backend.hearMyself(!now?.hearing).catch(say);
      await refresh();
    });

    async function save(change: Partial<MicSettings>): Promise<void> {
      const wanted = { ...settings, ...change };
      try {
        await backend.saveMicSettings(wanted);
        settings = wanted;
      } catch (error) {
        say(error);
      }
      showKey();
    }

    // ---- Lists of devices. Read again when you open a list, because things get plugged in.
    const fillLists = async () => {
      const found = await backend.micDevices().catch(() => ({ mics: [], outputs: [] }));
      fillList(picker, found.mics, settings.mic);
      fillList(output, found.outputs, settings.output);
    };
    picker.addEventListener("change", () => save({ mic: picker.value }).then(refresh));
    output.addEventListener("change", () => save({ output: output.value }));

    // ---- Keeping the page up to date
    async function refresh(): Promise<void> {
      let problem = "";
      try {
        now = await backend.micState();
        problem = now.problem ?? "";
      } catch (error) {
        now = undefined;
        problem = String(error);
      }
      const muted = now?.muted ?? false;
      badge(muted ? "Muted" : "");
      if (page.hidden) return;
      trouble.hidden = !problem;
      if (trouble.textContent !== problem) trouble.textContent = problem;
      mute.disabled = volume.input.disabled = hear.disabled = !now;
      if (mute.dataset.muted !== String(muted)) {
        mute.dataset.muted = String(muted);
        mute.replaceChildren(icon(muted ? "micOff" : "mic"), muted ? "Muted. Click to talk" : "On. Click to mute");
      }
      if (now) volume.show(now.volume);
      (level.firstElementChild as HTMLElement).style.width = `${loudnessPercent(now?.peak ?? 0)}%`;
      const text = now?.hearing ? "Stop" : "Hear yourself";
      if (hear.textContent !== text) hear.textContent = text;
      hear.className = now?.hearing ? "" : "main";
    }
    const loop = async () => {
      if (!document.hidden) await refresh();
      setTimeout(loop, page.hidden || document.hidden ? SLOW : FAST);
    };

    page.append(
      make("h1", {}, "Mic"),
      make("p", { className: "hint" }, "Works for every app at once: Discord, games, calls."),
      trouble,
      make(
        "div",
        { className: "card" },
        make("div", { className: "controls" }, picker, mute),
        make("label", { className: "slide" }, "Volume", volume.input, volume.number),
        level,
        make("p", { className: "hint" }, "The bar moves while an app uses your mic, or while you hear yourself."),
      ),
      make(
        "div",
        { className: "card" },
        make("h2", {}, "Mute hotkey"),
        make("div", { className: "controls" }, keyText, setKey, noKey, make("label", { className: "check" }, sounds, "Play a sound")),
        make("p", { className: "hint" }, "Works in other apps and games while Armori Hub is open. It can be minimized."),
      ),
      make(
        "div",
        { className: "card" },
        make("h2", {}, "Hear yourself"),
        make("div", { className: "controls" }, output, hear),
        make("label", { className: "slide" }, "Loudness", loudness.input, loudness.number),
        make("p", { className: "hint" }, "Use headphones, or it will squeal. Nothing is recorded."),
      ),
    );
    showKey();
    if (state.hotkeyProblem) notify(`Your mute hotkey is off. ${state.hotkeyProblem}`);
    fillLists();
    loop();
    navigator.mediaDevices?.addEventListener("devicechange", fillLists);
    document.addEventListener("visibilitychange", () => document.hidden || refresh());
    listen<string | null>("mic", ({ payload }) => {
      if (payload) notify(payload);
      refresh();
    });

    return {
      opened() {
        fillLists();
        refresh();
      },
    };
  },
};

function fillList(list: HTMLSelectElement, devices: { id: string; name: string }[], chosen: string): void {
  const options = [new Option("Windows default", ""), ...devices.map(({ id, name }) => new Option(name, id))];
  if (chosen && !devices.some(({ id }) => id === chosen)) options.push(new Option("Not plugged in", chosen));
  list.replaceChildren(...options);
  list.value = chosen;
}

/** A 0 to 100 slider. It sends one value at a time, and stays where your hand is while you drag. */
function makeSlider(label: string, send: (value: number) => Promise<unknown>) {
  const input = make("input", { type: "range", min: "0", max: "100" });
  input.setAttribute("aria-label", label);
  const number = make("output");
  let wanted: number | undefined;
  let sending = false;
  const paint = () => (number.textContent = `${input.value}%`);
  input.addEventListener("input", async () => {
    paint();
    wanted = input.valueAsNumber;
    if (sending) return;
    sending = true;
    while (wanted !== undefined) {
      const value = wanted;
      wanted = undefined;
      await send(value);
    }
    sending = false;
  });
  return {
    input,
    number,
    show(value: number) {
      if (sending || input.matches(":active")) return;
      input.valueAsNumber = value;
      paint();
    },
  };
}

/** Ears hear a curve: -60 dB is about silence, 0 dB is the loudest there is. */
function loudnessPercent(peak: number): number {
  return peak <= 0 ? 0 : Math.max(0, 100 + (20 * Math.log10(peak) * 100) / 60);
}
