import { converter } from "./converter.ts";
import { downloads } from "./downloads.ts";
import { keyboard } from "./keyboard.ts";
import { mic } from "./mic.ts";
import type { Tool } from "./tool.ts";
import { voice } from "./voice.ts";

/** Every tool in the hub, in the order of the buttons on the left. */
export const TOOLS: Tool[] = [converter, downloads, mic, voice, keyboard];
