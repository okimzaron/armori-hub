import { backend, type Kind, type PickedFile, type Quality } from "../backend.ts";
import { icon, make, makeChoice, notify } from "../ui/dom.ts";
import { makeJobList } from "../ui/jobList.ts";
import type { Tool } from "./tool.ts";

const KINDS: { kind: Kind; one: string; many: string; start: string }[] = [
  { kind: "video", one: "video", many: "videos", start: "mp4" },
  { kind: "audio", one: "sound", many: "sounds", start: "mp3" },
  { kind: "picture", one: "picture", many: "pictures", start: "jpg" },
];

export const converter: Tool = {
  id: "convert",
  name: "Converter",
  icon: "convert",
  build(page, { formats }) {
    let files: PickedFile[] = [];

    const drop = make("button", { className: "drop" }, make("strong", {}, "Drop videos, sounds or pictures here"), make("span", {}, "or click to pick them"));
    const quality = makeChoice<Quality>("Quality", "convert.quality", [["small", "Small file"], ["normal", "Normal"], ["best", "Best quality"]], "normal");
    const start = make("button", { className: "main" }, "Convert");
    const groups = KINDS.map((group) => makeGroup(group, formats, (path) => {
      files = files.filter((file) => file.path !== path);
      show();
    }));
    const ready = make("div", { className: "ready", hidden: true }, ...groups.map(({ element }) => element), make("div", { className: "controls" }, quality.row, start));

    const show = () => {
      ready.hidden = files.length === 0;
      for (const group of groups) group.show(files.filter((file) => file.kind === group.kind));
    };
    const add = (found: PickedFile[]) => {
      const known = new Set(files.map((file) => file.path));
      const usable = found.filter((file) => file.kind !== null);
      files = [...files, ...usable.filter((file) => !known.has(file.path))];
      const skipped = found.length - usable.length;
      if (skipped > 0) notify(skipped === 1 ? "I can't convert that type of file." : `I can't convert ${skipped} of those files.`);
      show();
    };

    drop.addEventListener("click", async () => add(await backend.pickFiles("Pick files to convert")));
    start.addEventListener("click", async () => {
      const sending = files;
      files = [];
      show();
      for (const group of groups) {
        const paths = sending.filter((file) => file.kind === group.kind).map((file) => file.path);
        if (paths.length > 0) await backend.startConvert(paths, group.format(), quality.value());
      }
    });

    const jobs = makeJobList();
    page.append(make("h1", {}, "Converter"), drop, ready, jobs.element);
    return {
      showJob: jobs.show,
      addFiles: async (paths) => add(await backend.checkFiles(paths)),
    };
  },
};

/** One line for each kind of file: "3 pictures to [JPG]", with the names under it. */
function makeGroup({ kind, one, many, start }: (typeof KINDS)[number], formats: Record<Kind, string[]>, remove: (path: string) => void) {
  const key = `convert.format.${kind}`;
  const count = make("strong");
  const select = make("select");
  select.setAttribute("aria-label", `New type for ${many}`);
  const options = (names: string[]) => names.map((name) => make("option", { value: name }, name.toUpperCase()));
  if (kind === "video") {
    select.append(make("optgroup", { label: "Video" }, ...options(formats.video)), make("optgroup", { label: "Only the sound" }, ...options(formats.audio)));
  } else {
    select.append(...options(formats[kind]));
  }
  select.value = localStorage.getItem(key) ?? start;
  if (select.selectedIndex < 0) select.value = start;
  select.addEventListener("change", () => localStorage.setItem(key, select.value));

  const names = make("ul");
  const element = make("div", { className: "group" }, make("label", {}, count, " to ", select), names);
  return {
    kind,
    element,
    format: () => select.value,
    show(files: PickedFile[]) {
      element.hidden = files.length === 0;
      count.textContent = `${files.length} ${files.length === 1 ? one : many}`;
      names.replaceChildren(...files.map((file) => {
        const away = make("button", { className: "quiet icon", title: "Take out" }, icon("close"));
        away.setAttribute("aria-label", `Take out ${file.name}`);
        away.addEventListener("click", () => remove(file.path));
        return make("li", {}, make("span", { title: file.path }, file.name), away);
      }));
    },
  };
}
