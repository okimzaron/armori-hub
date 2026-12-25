/** Starts the page: one button and one page for every tool in tools/all.ts. */
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { backend, type Job } from "./backend.ts";
import { TOOLS } from "./tools/all.ts";
import type { ToolPage } from "./tools/tool.ts";
import { byId, icon, make, notify } from "./ui/dom.ts";

const LAST_TOOL = "hub.tool";
const pages = new Map<string, { page: HTMLElement; button: HTMLElement; tool: ToolPage }>();

function open(id: string): void {
  for (const [other, { page, button }] of pages) {
    page.hidden = other !== id;
    button.setAttribute("aria-selected", String(other === id));
  }
  localStorage.setItem(LAST_TOOL, id);
}

function showFolder(folder: string): void {
  byId("folder").textContent = folder;
  byId("folder").title = folder;
}

const state = await backend.loadState();
for (const tool of TOOLS) {
  const page = make("section", { id: `page-${tool.id}`, hidden: true });
  page.setAttribute("role", "tabpanel");
  page.setAttribute("aria-label", tool.name);
  const button = make("button", { id: `tab-${tool.id}` }, icon(tool.icon), tool.name);
  button.setAttribute("role", "tab");
  button.setAttribute("aria-controls", page.id);
  button.addEventListener("click", () => open(tool.id));
  byId("nav").append(button);
  byId("pages").append(page);
  pages.set(tool.id, { page, button, tool: tool.build(page, state) });
}
const last = localStorage.getItem(LAST_TOOL) ?? "";
open(pages.has(last) ? last : TOOLS[0].id);

const showJob = (job: Job) => pages.get(job.tool)?.tool.showJob?.(job);
state.jobs.forEach(showJob);
await listen<Job>("job", ({ payload }) => showJob(payload));

showFolder(state.folder);
byId("open-folder").addEventListener("click", () => backend.openFolder().catch((error) => notify(String(error))));
byId("pick-folder").addEventListener("click", () => backend.pickFolder().then(showFolder, (error) => notify(String(error))));

// Files can be dropped anywhere. They go to the open tool, or else to the first one that takes files.
await getCurrentWebview().onDragDropEvent(({ payload }) => {
  document.body.classList.toggle("dropping", payload.type === "enter" || payload.type === "over");
  if (payload.type !== "drop" || payload.paths.length === 0) return;
  const takers = [...pages].filter(([, { tool }]) => tool.addFiles);
  const [id, { tool }] = takers.find(([, { page }]) => !page.hidden) ?? takers[0];
  open(id);
  tool.addFiles!(payload.paths);
});
