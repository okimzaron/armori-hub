/** Everything the page can ask the Rust side to do (src-tauri/src/lib.rs). */
import { invoke } from "@tauri-apps/api/core";

export type Kind = "video" | "audio" | "picture";
export type Quality = "small" | "normal" | "best";
export type PickedFile = { path: string; name: string; kind: Kind | null };

export type Job = {
  id: number;
  tool: "convert" | "download";
  state: "waiting" | "working" | "done" | "failed" | "cancelled";
  name: string;
  format: string;
  text: string;
  detail: string;
  percent: number | null;
  outdated: boolean;
};

/** The one time download of FFmpeg, Node and yt-dlp. */
export type Setup = { state: "working" | "ready" | "failed"; text: string; percent: number };

/** An empty `mic` or `output` means the Windows default. */
export type MicSettings = { mic: string; output: string; loudness: number; hotkey: string; sounds: boolean };
export type MicNow = { id: string; name: string; volume: number; muted: boolean; peak: number; hearing: boolean; problem: string | null };
export type Device = { id: string; name: string };

export type VoiceName = "plain" | "monster" | "robot" | "radio" | "cave" | "egirl" | "goth" | "mommy";
export type Sound = { path: string; name: string; hotkey: string };
/** `pitch` is in half steps, -12 to 12. */
export type VoiceSettings = { on: boolean; voice: VoiceName; pitch: number; hear: boolean; sound_volume: number; sounds: Sound[] };
export type VoiceNow = { on: boolean; problem: string | null; level: number; playing: string | null };
/** `mic` is the name that other apps show. `silences`: Windows plays everything into the cable. */
export type Cable = { mic: string; silences: boolean };

/** What is set on the keyboard (src-tauri/src/keyboard.rs). `layers` has the codes row after row, `knob` its two ways to turn. */
export type Contents = { product: number; layers: number[][]; knob: [number, number][]; macros: number[][]; macro_room: number; lights: Lights | null };
/** All from 0 to 255. */
export type Lights = { brightness: number; effect: number; speed: number; hue: number; saturation: number };

export type StartState = {
  version: string;
  folder: string;
  jobs: Job[];
  formats: Record<Kind, string[]>;
  setup: Setup;
  mic: MicSettings;
  voice: VoiceSettings;
  hotkeysOff: string[];
};

export const backend = {
  loadState: () => invoke<StartState>("load_state"),
  pickFiles: (title: string) => invoke<PickedFile[]>("pick_files", { title }),
  checkFiles: (paths: string[]) => invoke<PickedFile[]>("check_files", { paths }),
  pickFolder: () => invoke<string>("pick_folder"),
  openFolder: () => invoke<void>("open_folder"),
  startConvert: (paths: string[], format: string, quality: Quality) =>
    invoke<void>("start_convert", { paths, format, quality }),
  startDownload: (links: string[], format: string, quality: string) =>
    invoke<void>("start_download", { links, format, quality }),
  cancelJob: (id: number) => invoke<void>("cancel_job", { id }),
  retryJob: (id: number) => invoke<void>("retry_job", { id }),
  showJobFile: (id: number) => invoke<void>("show_job_file", { id }),
  updateDownloader: () => invoke<string>("update_downloader"),
  retrySetup: () => invoke<void>("retry_setup"),
  micDevices: () => invoke<{ mics: Device[]; outputs: Device[] }>("mic_devices"),
  micState: () => invoke<MicNow>("mic_state"),
  setMicVolume: (volume: number) => invoke<void>("set_mic_volume", { volume }),
  setMicMuted: (muted: boolean) => invoke<void>("set_mic_muted", { muted }),
  hearMyself: (on: boolean) => invoke<void>("hear_myself", { on }),
  saveMicSettings: (settings: MicSettings) => invoke<void>("save_mic_settings", { settings }),
  voiceNow: () => invoke<VoiceNow>("voice_now"),
  findCable: () => invoke<Cable | null>("find_cable"),
  saveVoiceSettings: (settings: VoiceSettings) => invoke<void>("save_voice_settings", { settings }),
  playSound: (path: string) => invoke<void>("play_sound", { path }),
  findKeyboards: () => invoke<{ id: string; product: number }[]>("find_keyboards"),
  readKeyboard: () => invoke<Contents>("read_keyboard"),
  setKey: (layer: number, row: number, col: number, code: number) => invoke<void>("set_key", { layer, row, col, code }),
  setKnob: (layer: number, way: number, code: number) => invoke<void>("set_knob", { layer, way, code }),
  setMacros: (macros: number[][]) => invoke<void>("set_macros", { macros }),
  setLights: (lights: Lights, keep: boolean) => invoke<void>("set_lights", { lights, keep }),
  resetKeys: () => invoke<void>("reset_keys"),
  saveKeyboardCopy: (board: string) => invoke<string | null>("save_keyboard_copy", { board }),
  loadKeyboardCopy: (board: string) => invoke<number | null>("load_keyboard_copy", { board }),
  /** The newer version, once it is downloaded. Null: this one is the newest. */
  lookForUpdate: () => invoke<string | null>("look_for_update"),
  /** Restarts into the new version, so this only comes back when the user stays or when it went wrong. */
  installUpdate: () => invoke<void>("install_update"),
  openHelp: (page: "cable" | "sound") => invoke<void>("open_help", { page }),
};
