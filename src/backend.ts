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

export type StartState = { folder: string; jobs: Job[]; formats: Record<Kind, string[]> };

export const backend = {
  loadState: () => invoke<StartState>("load_state"),
  pickFiles: () => invoke<PickedFile[]>("pick_files"),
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
};
