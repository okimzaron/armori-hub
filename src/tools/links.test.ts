import assert from "node:assert/strict";
import { test } from "node:test";
import { findLinks } from "./links.ts";

test("takes every link out of pasted text, once", () => {
  const text = "look https://youtu.be/abc\nhttps://x.com/a/status/1  https://youtu.be/abc bye";
  assert.deepEqual(findLinks(text), ["https://youtu.be/abc", "https://x.com/a/status/1"]);
});

test("adds https to a link that was copied without it", () => {
  assert.deepEqual(findLinks("www.twitch.tv/videos/1 youtube.com/watch?v=a"), [
    "https://www.twitch.tv/videos/1",
    "https://youtube.com/watch?v=a",
  ]);
});

test("finds nothing in plain words or file paths", () => {
  assert.deepEqual(findLinks("hello there file:///C:/a.txt --exec https://"), []);
});
