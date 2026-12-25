import { backend } from "../backend.ts";
import { make, makeChoice, notify } from "../ui/dom.ts";
import { makeJobList, updateButton } from "../ui/jobList.ts";
import { findLinks } from "./links.ts";
import type { Tool } from "./tool.ts";

export const downloads: Tool = {
  id: "download",
  name: "Downloads",
  icon: "download",
  build(page) {
    const links = make("textarea", { rows: 3, spellcheck: false, placeholder: "Paste a link here. More than one? One on each line." });
    links.setAttribute("aria-label", "Links");
    const start = make("button", { className: "main" }, "Download");

    const size = makeChoice("Video quality", "download.size", [["2160", "4K"], ["1080", "1080p"], ["720", "720p"], ["360", "360p"]], "1080");
    const rate = makeChoice("Sound quality", "download.rate", [["320", "Best"], ["192", "Normal"], ["128", "Small"]], "192");
    const showQuality = (format: string) => {
      size.row.hidden = format !== "mp4";
      rate.row.hidden = format !== "mp3";
    };
    const format = makeChoice("Type", "download.format", [["mp4", "Video (MP4)"], ["mp3", "Sound (MP3)"]], "mp4", showQuality);
    showQuality(format.value());

    const send = async () => {
      const found = findLinks(links.value);
      if (found.length === 0) return notify("Paste a link first. It should start with https://");
      try {
        await backend.startDownload(found, format.value(), format.value() === "mp4" ? size.value() : rate.value());
        links.value = "";
      } catch (error) {
        notify(String(error));
      }
    };
    start.addEventListener("click", send);
    links.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" || event.shiftKey) return;
      event.preventDefault();
      send();
    });

    const jobs = makeJobList();
    page.append(
      make("h1", {}, "Downloads"),
      make("p", { className: "hint" }, "YouTube, Twitch, X, TikTok, Instagram, Kick, Reddit and a lot more."),
      links,
      make("div", { className: "controls" }, format.row, size.row, rate.row, start),
      make("p", { className: "hint note" }, "Only save videos that are yours or that you have permission to download. ", updateButton()),
      jobs.element,
    );
    return { showJob: jobs.show };
  },
};
