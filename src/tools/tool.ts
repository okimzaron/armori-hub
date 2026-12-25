import type { Job, StartState } from "../backend.ts";
import type { IconName } from "../ui/dom.ts";

/** One tool of the hub. To add one, write its file and put it in the list in all.ts. */
export type Tool = {
  id: string;
  name: string;
  icon: IconName;
  /**
   * Fills the empty page of the tool. Called once, when the app opens.
   * `badge` puts a short word on the tool's button, which every page shows. Empty takes it away, and `bad` makes it red.
   */
  build: (page: HTMLElement, state: StartState, badge: (text: string, bad?: boolean) => void) => ToolPage;
};

export type ToolPage = {
  /** Gets files that were dropped on the window. */
  addFiles?: (paths: string[]) => void;
  /** Gets every change of a background job that has the tool's id. */
  showJob?: (job: Job) => void;
  /** Called every time the user goes to this page. */
  opened?: () => void;
};
