/** The voice page: another voice and sound files, through the pretend mic of VB-CABLE. */
import { listen } from "@tauri-apps/api/event";
import { backend, type PickedFile, type Sound, type VoiceName, type VoiceNow, type VoiceSettings } from "../backend.ts";
import { makeLevel, makeSlider, recordHotkey } from "../ui/controls.ts";
import { icon, make, notify } from "../ui/dom.ts";
import { describeHotkey } from "./hotkey.ts";
import type { Tool } from "./tool.ts";

const FAST = 66; // while you look at the page, so the level bar is smooth
const SLOW = 1000; // on other pages, only for the word on the left

const VOICES: { name: string; voice: VoiceName; pitch: number }[] = [
  { name: "Normal", voice: "plain", pitch: 0 },
  { name: "Deep", voice: "plain", pitch: -4 },
  { name: "High", voice: "plain", pitch: 4 },
  { name: "Chipmunk", voice: "plain", pitch: 9 },
  { name: "Monster", voice: "monster", pitch: -7 },
  { name: "Robot", voice: "robot", pitch: 0 },
  { name: "Radio", voice: "radio", pitch: 0 },
  { name: "Cave", voice: "cave", pitch: 0 },
  // These listen to how high you talk and find their own pitch. The slider moves them from there.
  { name: "E-girl", voice: "egirl", pitch: 0 },
  { name: "Goth mommy", voice: "goth", pitch: 0 },
  { name: "Normal mommy", voice: "mommy", pitch: 0 },
];

export const voice: Tool = {
  id: "voice",
  name: "Voice",
  icon: "voice",
  build(page, state, badge) {
    let settings = state.voice;
    let now: VoiceNow = { on: false, problem: null, level: 0, playing: null };
    const say = (error: unknown) => notify(String(error));

    // One after the other, so a slider and a click never undo each other.
    let saving = Promise.resolve();
    const save = (change: (old: VoiceSettings) => Partial<VoiceSettings>) =>
      (saving = saving.then(async () => {
        const wanted = { ...settings, ...change(settings) };
        await backend.saveVoiceSettings(wanted).then(() => (settings = wanted), say);
        show();
        await refresh();
      }));

    // ---- VB-CABLE: how to get it, and the one thing its installer often changes
    const get = make("button", { className: "main" }, "Get VB-CABLE");
    const missing = make(
      "div",
      { className: "card", hidden: true },
      make("h2", {}, "Install this first"),
      make("p", {}, "Other apps can only hear your new voice through a pretend mic. VB-CABLE is one, and it is free."),
      make(
        "ol",
        {},
        make("li", {}, "Download it from its own site and unpack the zip."),
        make("li", {}, "Right-click the setup program in it and pick Run as administrator."),
        make("li", {}, "Restart your PC and open Armori Hub again."),
      ),
      make("div", { className: "controls" }, get),
    );
    const fix = make("button", {}, "Open sound settings");
    const silent = make(
      "div",
      { className: "card note", hidden: true },
      make("p", {}, "Windows now plays all sound into the cable, so you hear nothing. Pick your headphones as the output again."),
      fix,
    );
    get.addEventListener("click", () => backend.openHelp("cable").catch(say));
    fix.addEventListener("click", () => backend.openHelp("sound").catch(say));
    const cableName = make("strong");
    const lookForCable = async () => {
      const cable = await backend.findCable().catch(() => null);
      missing.hidden = cable !== null;
      rest.hidden = cable === null;
      silent.hidden = !cable?.silences;
      if (cable) cableName.textContent = cable.mic;
    };

    // ---- On and off
    const power = make("button", { className: "power" });
    power.addEventListener("click", () => save((old) => ({ on: !old.on })));
    const level = makeLevel();
    const trouble = make("p", { className: "bad", hidden: true });
    trouble.setAttribute("role", "status");

    // ---- The voice
    const chips = VOICES.map(({ name, voice, pitch }) => {
      const button = make("button", { className: "chip" }, name);
      button.addEventListener("click", () => save(() => ({ voice, pitch })));
      return { button, voice, pitch };
    });
    const choice = make("div", { className: "choice" }, ...chips.map(({ button }) => button));
    choice.setAttribute("role", "group");
    choice.setAttribute("aria-label", "Voice");
    const words = (value: number) => (value > 0 ? `+${value}` : String(value));
    const pitch = makeSlider("Pitch", (value) => save(() => ({ pitch: value })), { min: -12, max: 12, words });
    const hear = make("input", { type: "checkbox" });
    hear.addEventListener("change", () => save(() => ({ hear: hear.checked })));

    // ---- Sounds
    const list = make("ul", { className: "sounds" });
    const add = make("button", {}, "Add sounds");
    const loudness = makeSlider("How loud the sounds are", (value) => save(() => ({ sound_volume: value })));
    const change = (path: string, edit: (sound: Sound) => Sound[]) =>
      save((old) => ({ sounds: old.sounds.flatMap((sound) => (sound.path === path ? edit(sound) : [sound])) }));
    const makeRow = (sound: Sound) => {
      const play = make("button", { className: "play" });
      play.dataset.path = sound.path;
      play.setAttribute("aria-label", `Play or stop ${sound.name}`);
      play.addEventListener("click", () => backend.playSound(sound.path).catch(say).then(refresh));
      const key = make("button", { className: "quiet", title: "Set a hotkey" });
      const showKey = (recording: boolean) =>
        (key.textContent = recording ? "Press the keys, or Esc" : sound.hotkey ? describeHotkey(sound.hotkey) : "Set a hotkey");
      showKey(false);
      recordHotkey(key, showKey, (hotkey) => change(sound.path, (old) => [{ ...old, hotkey }]));
      const noKey = make("button", { className: "quiet icon", title: "Remove the hotkey", hidden: !sound.hotkey }, icon("keyOff"));
      noKey.setAttribute("aria-label", `Remove the hotkey of ${sound.name}`);
      noKey.addEventListener("click", () => change(sound.path, (old) => [{ ...old, hotkey: "" }]));
      const away = make("button", { className: "quiet icon", title: "Take out" }, icon("close"));
      away.setAttribute("aria-label", `Take out ${sound.name}`);
      away.addEventListener("click", () => change(sound.path, () => []));
      return make("li", {}, play, make("span", { title: sound.path }, sound.name), key, noKey, away);
    };
    const addFiles = (files: PickedFile[]) => {
      const usable = files.filter(({ kind }) => kind === "audio" || kind === "video");
      if (usable.length < files.length) notify("Only sounds and videos can be played here.");
      if (usable.length === 0) return;
      save((old) => {
        const known = new Set(old.sounds.map(({ path }) => path));
        const fresh = usable.filter(({ path }) => !known.has(path));
        return { sounds: [...old.sounds, ...fresh.map(({ path, name }) => ({ path, name: name.replace(/\.[^.]+$/, ""), hotkey: "" }))] };
      });
    };
    add.addEventListener("click", async () => addFiles(await backend.pickFiles("Pick sounds to play")));

    // ---- Keeping the page up to date
    let shown: Sound[] | undefined;
    function show(): void {
      power.dataset.on = String(settings.on);
      power.replaceChildren(icon("voice"), settings.on ? "On. Click to turn off" : "Off. Click to turn on");
      for (const chip of chips) {
        // With a pitch of your own it is still Robot, but no longer Deep or High.
        const same = chip.voice === settings.voice && (chip.voice !== "plain" || chip.pitch === settings.pitch);
        chip.button.setAttribute("aria-pressed", String(same));
      }
      pitch.show(settings.pitch);
      loudness.show(settings.sound_volume);
      hear.checked = settings.hear;
      if (shown !== settings.sounds) list.replaceChildren(...settings.sounds.map(makeRow));
      shown = settings.sounds;
    }
    async function refresh(): Promise<void> {
      now = await backend.voiceNow().catch(() => now);
      badge(now.problem ? "Problem" : now.on ? "On" : "", now.problem !== null);
      if (page.hidden) return;
      trouble.hidden = !now.problem;
      if (trouble.textContent !== (now.problem ?? "")) trouble.textContent = now.problem;
      level.show(now.level);
      for (const button of list.querySelectorAll<HTMLElement>(".play")) {
        const text = button.dataset.path === now.playing ? "Stop" : "Play";
        if (button.textContent !== text) button.textContent = text;
      }
    }
    const loop = async () => {
      if (!document.hidden) await refresh();
      setTimeout(loop, page.hidden || document.hidden ? SLOW : FAST);
    };

    const rest = make(
      "div",
      { className: "cards" },
      make(
        "div",
        { className: "card" },
        make("div", { className: "controls" }, power, make("label", { className: "check" }, hear, "Let me hear my voice")),
        level.element,
        trouble,
        make("p", { className: "hint" }, "In Discord or your game, pick ", cableName, " as the mic. Keep Armori Hub open. The X only hides it by the clock."),
      ),
      make(
        "div",
        { className: "card" },
        make("h2", {}, "Voice"),
        choice,
        make("label", { className: "slide" }, "Pitch", pitch.input, pitch.number),
      ),
      make(
        "div",
        { className: "card" },
        make("div", { className: "controls" }, make("h2", {}, "Sounds"), add),
        list,
        make("label", { className: "slide" }, "Volume", loudness.input, loudness.number),
        make("p", { className: "hint" }, "You hear them too, and they still play while your mic is muted. If Discord cuts them off, turn off its noise suppression."),
      ),
    );
    page.append(
      make("h1", {}, "Voice"),
      make("p", { className: "hint" }, "Change your voice and play sounds through your mic. Your real mic and headphones are the ones from the Mic page."),
      missing,
      silent,
      rest,
    );
    show();
    lookForCable();
    loop();
    navigator.mediaDevices?.addEventListener("devicechange", lookForCable);
    window.addEventListener("focus", lookForCable);
    listen<string>("voice", ({ payload }) => {
      notify(payload);
      refresh();
    });

    return {
      addFiles: async (paths) => addFiles(await backend.checkFiles(paths)),
      opened() {
        lookForCable();
        refresh();
      },
    };
  },
};
