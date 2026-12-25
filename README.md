# Armori Hub

One small Windows app for the little tools you would otherwise need ten apps for. It has two so far:

- **Converter:** videos, sounds and pictures to other file types. Drop files anywhere in the window.
- **Downloads:** a video as MP4, or only its sound as MP3, from YouTube, Twitch, X and many other sites.

Only download videos that are yours or that you have permission to save.

It has no telemetry. Converting happens on this computer. It goes online only for the links you paste, and when you press **Update downloader**.

## Using it

- **New files** go to the folder at the bottom left (`Downloads\Armori Hub` at first). Your own files are never changed or overwritten.
- **Small file / Normal / Best quality:** Best keeps the picture and sound of a video as they are when the new type allows it.
- **Pictures** lose their hidden details, such as the place and the camera. See-through parts turn white in types that cannot be see-through, such as JPG.
- **Downloads** take one video per link. Playlists, live streams, private videos and videos that need a sign-in are refused.
- **A download that suddenly fails:** sites change often. Press **Update downloader** and try again.

## Building it

You need Node.js 22.18 or newer, Rust, and the Visual Studio C++ Build Tools. Use `npm.cmd` in PowerShell.

`src-tauri\bin` holds the programs that do the heavy work (see below). They are too big for git. `tools\get-tools.ps1` copies them from a ScytheSuite folder and checks that they are the right ones.

```powershell
npm.cmd install
npm.cmd run tauri dev      # run it while working on the code
npm.cmd run tauri build    # make the app and its installer
```

The installer ends up in `src-tauri\target\release\bundle\nsis\`.

## Testing it

```powershell
npm.cmd test
cd src-tauri; cargo test --lib     # converts real files to every type
tools\check-app.ps1 -Online        # clicks through the built app
```

## Where things are

| Path | What it does |
|---|---|
| `src/tools/all.ts` | The list of tools. A new tool gets one line here |
| `src/tools/converter.ts`, `downloads.ts` | One file for each tool's page |
| `src/ui/jobList.ts` | The list with progress, Show, Cancel and Try again |
| `src-tauri/src/convert.rs` | Converting, with FFmpeg |
| `src-tauri/src/download.rs` | Downloading, with yt-dlp, and its errors in plain words |
| `src-tauri/src/jobs.rs` | The waiting line: two converts and two downloads at once |
| `src-tauri/src/output.rs` | Saves finished files without overwriting anything |
| `src-tauri/src/process.rs` | Starts and stops the other programs |

## Made with

These come with the app as separate programs. Their licenses are in `licenses\`.

- [FFmpeg](https://ffmpeg.org) (GPL): converts
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) (Unlicense): downloads
- [Node.js](https://nodejs.org) (MIT): yt-dlp needs it for YouTube

Some encoder settings and the PDF writer come from [QUANT](licenses/QUANT-LICENSE.txt) (MIT, noqter and QUANT contributors).
