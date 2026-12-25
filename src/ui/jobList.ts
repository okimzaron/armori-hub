/** The list under a tool: what is running, what is done, and what went wrong. */
import { backend, type Job } from "../backend.ts";
import { icon, make, notify } from "./dom.ts";

export type JobList = { element: HTMLElement; show: (job: Job) => void };

export function makeJobList(): JobList {
  const rows = new Map<number, { row: HTMLElement; job: Job }>();
  const list = make("div", { className: "jobs" });
  const clear = make("button", { className: "quiet", hidden: true }, "Clear finished");
  const element = make("section", { className: "job-area", hidden: true }, make("div", { className: "job-head" }, make("h2", {}, "Your files"), clear), list);

  const finished = (job: Job) => job.state !== "waiting" && job.state !== "working";
  const refresh = () => {
    element.hidden = rows.size === 0;
    clear.hidden = ![...rows.values()].some(({ job }) => finished(job));
  };
  clear.addEventListener("click", () => {
    for (const [id, { row, job }] of rows) {
      if (!finished(job)) continue;
      row.remove();
      rows.delete(id);
    }
    refresh();
  });

  return {
    element,
    show(job) {
      let entry = rows.get(job.id);
      if (!entry) {
        entry = { row: make("article"), job };
        rows.set(job.id, entry);
        list.prepend(entry.row); // newest on top
      } else if (entry.job.state === job.state) {
        // Only the numbers changed. Keep the buttons, so a click is never lost.
        entry.job = job;
        fill(entry.row, job);
        return;
      }
      entry.job = job;
      entry.row.replaceChildren(...build(job));
      entry.row.dataset.state = job.state;
      fill(entry.row, job);
      refresh();
    },
  };
}

function build(job: Job): Node[] {
  const button = (text: string, run: () => Promise<unknown>) => {
    const made = make("button", {}, text);
    made.addEventListener("click", () => run().catch((error) => notify(String(error))));
    return made;
  };
  const buttons = make("div", { className: "job-buttons" });
  if (job.state === "done") buttons.append(button("Show", () => backend.showJobFile(job.id)));
  if (job.state === "failed" || job.state === "cancelled") {
    if (job.outdated) buttons.append(updateButton());
    buttons.append(button("Try again", () => backend.retryJob(job.id)));
  }
  if (job.state === "waiting" || job.state === "working") {
    const cancel = button("", () => backend.cancelJob(job.id));
    cancel.className = "quiet icon";
    cancel.title = "Cancel";
    cancel.setAttribute("aria-label", "Cancel");
    cancel.append(icon("close"));
    buttons.append(cancel);
  }
  const words = make("div", { className: "job-words" }, make("strong"), make("p"));
  const parts: Node[] = [make("span", { className: "type" }, job.format.toUpperCase()), words, buttons];
  if (job.state === "working") parts.push(make("progress", { max: 100 }));
  return parts;
}

function fill(row: HTMLElement, job: Job): void {
  const name = row.querySelector("strong")!;
  name.textContent = job.name;
  name.title = job.name;
  const text = row.querySelector("p")!;
  text.textContent = job.percent === null ? job.text : `${job.text} ${Math.round(job.percent)}%`;
  text.title = job.detail;
  const bar = row.querySelector("progress");
  if (!bar) return;
  bar.setAttribute("aria-label", job.text);
  // Without a number the bar moves back and forth.
  if (job.percent === null) bar.removeAttribute("value");
  else bar.value = job.percent;
}

/** Gets the newest downloader. Used on the page and on a download that failed. */
export function updateButton(): HTMLButtonElement {
  const button = make("button", {}, "Update downloader");
  button.addEventListener("click", async () => {
    button.disabled = true;
    button.textContent = "Updating...";
    try {
      notify(`The downloader is up to date (${await backend.updateDownloader()}).`);
    } catch (error) {
      notify(String(error));
    }
    button.disabled = false;
    button.textContent = "Update downloader";
  });
  return button;
}
