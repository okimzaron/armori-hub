# Armori Hub

One small Windows app for the little tools you would otherwise need ten apps for. It has four so far:

- **Converter:** videos, sounds and pictures to other file types. Drop files anywhere in the window.
- **Downloads:** a video as MP4, or only its sound as MP3, from YouTube, Twitch, X and many other sites.
- **Mic:** the volume and mute of your mic for every app at once, a mute hotkey, and hearing yourself.
- **Voice:** a voice changer, and sound files that play through your mic, each with its own hotkey.

Only download videos that are yours or that you have permission to save.

It has no telemetry. Converting happens on this computer, and the mic is never recorded. It goes online only for its tools the first time it opens, for the links you paste, and when you press **Update downloader**.

## Using it

- **The first start** downloads the tools it works with, about 170 MB. They take about 350 MB on the disk and leave when you uninstall the app. The mic page works right away.
- **New files** go to the folder at the bottom left (`Downloads\Armori Hub` at first). Your own files are never changed or overwritten.
- **Small file / Normal / Best quality:** Best keeps the picture and sound of a video as they are when the new type allows it.
- **Pictures** lose their hidden details, such as the place and the camera. See-through parts turn white in types that cannot be see-through, such as JPG.
- **Downloads** take one video per link. Playlists, live streams, private videos and videos that need a sign-in are refused.
- **A download that suddenly fails:** sites change often. Press **Update downloader** and try again.
- **Mic volume and mute** are the ones of Windows, so Discord, games and calls all follow them. When you close the app while it muted your mic, it asks if you want to unmute.
- **The mute hotkey** works while the app is open, also when it is minimized. A game that runs as administrator can keep it from working.
- **Hear yourself** needs headphones. On speakers it squeals.

### The voice changer

Other apps can only hear the new voice through a pretend mic. [VB-CABLE](https://vb-audio.com/Cable/) is a free one, and the Voice page links to it. It is not part of this app.

1. Download it, unpack the zip, right-click the setup program and pick **Run as administrator**. Restart the PC.
2. If you hear nothing after that, Windows has picked the cable as your speaker. Pick your headphones again. The Voice page shows a button for it.
3. Turn the voice on, and pick the mic it names (**CABLE Output**) in Discord or your game.

- **Sounds** can be any sound or video file. They also play while your mic is muted. Only one plays at a time.
- **If Discord cuts your sounds off,** turn off its noise suppression.
- **Your real mic and headphones** are the ones Windows uses for everything.

## Building it

You need Node.js 22.18 or newer, Rust, and the Visual Studio C++ Build Tools. Use `npm.cmd` in PowerShell.

The app does not contain FFmpeg, Node and yt-dlp. It downloads them from their official pages, and `src-tauri/src/setup.rs` has the links and the hash that each one must match. To move to a newer version, change the link, size, hash and name there.

```powershell
npm.cmd install
npm.cmd run tauri dev      # run it while working on the code
npm.cmd run tauri build    # make the app and its installer
```

The installer ends up in `src-tauri\target\release\bundle\nsis\`.

## Testing it

The tests need the same programs in `src-tauri\bin`. `tools\get-tools.ps1` copies them from a ScytheSuite folder and checks that they are the right ones.

```powershell
npm.cmd test
cd src-tauri; cargo test --lib     # converts real files to every type
cd src-tauri; cargo test --lib -- --ignored real_   # needs a mic and a speaker
tools\check-app.ps1 -Online        # clicks through the built app
tools\check-app.ps1 -Voice         # the voice page, with the speaker in place of VB-CABLE
tools\check-app.ps1 -FirstStart    # the first start, with the real download
```

## Where things are

| Path | What it does |
|---|---|
| `src/tools/all.ts` | The list of tools. A new tool gets one line here |
| `src/tools/converter.ts`, `downloads.ts`, `mic.ts`, `voice.ts` | One file for each tool's page |
| `src/ui/controls.ts` | Sliders, the level bar and recording a hotkey |
| `src/ui/jobList.ts` | The list with progress, Show, Cancel and Try again |
| `src-tauri/src/convert.rs` | Converting, with FFmpeg |
| `src-tauri/src/download.rs` | Downloading, with yt-dlp, and its errors in plain words |
| `src-tauri/src/jobs.rs` | The waiting line: two converts and two downloads at once |
| `src-tauri/src/mic.rs` | Mic volume, mute, level and hearing yourself |
| `src-tauri/src/voice.rs` | The voice changer: mic in, new voice and sounds out |
| `src-tauri/src/effects.rs` | The voices themselves: pitch, robot, radio, cave, monster |
| `src-tauri/src/sound.rs` | Finds and opens mics, speakers and the cable |
| `src-tauri/src/mic_page.rs`, `voice_page.rs` | What those two pages can call |
| `src-tauri/src/hotkeys.rs` | All hotkeys, for mute and for sounds |
| `src-tauri/src/setup.rs` | Downloads the tools on the first start |
| `src-tauri/installer-hooks.nsh` | Removes the tools again when you uninstall |
| `src-tauri/src/output.rs` | Saves finished files without overwriting anything |
| `src-tauri/src/process.rs` | Starts and stops the other programs |

## Made with

The app downloads these as separate programs. Their licenses are in `licenses\`.

- [FFmpeg](https://ffmpeg.org) (GPL): converts
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) (Unlicense): downloads
- [Node.js](https://nodejs.org) (MIT): yt-dlp needs it for YouTube

Some encoder settings and the PDF writer come from [QUANT](licenses/QUANT-LICENSE.txt) (MIT, noqter and QUANT contributors).
