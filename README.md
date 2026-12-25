# Armori Hub

One small Windows app for the little tools you would otherwise need ten apps for. It has five so far:

- **Converter:** videos, sounds and pictures to other file types. Drop files anywhere in the window.
- **Downloads:** a video as MP4, or only its sound as MP3, from YouTube, Twitch, X and many other sites.
- **Mic:** the volume and mute of your mic for every app at once, a mute hotkey, and hearing yourself.
- **Voice:** a voice changer, and sound files that play through your mic, each with its own hotkey.
- **Keyboard:** what every key, the knob and the lights of an RK Royal Kludge R75 do, with layers and macros.

Only download videos that are yours or that you have permission to save.

It has no telemetry. Converting happens on this computer, and the mic is never recorded. It goes online only for its tools the first time it opens, for the links you paste, when you press **Update downloader**, and to look here on GitHub for a new version of itself.

**[Download the newest version](https://github.com/okimzaron/armori-hub/releases/latest)** (the `setup.exe`, for Windows 10 and 11). You do this once. After that it updates itself.

## Using it

- **The first start** downloads the tools it works with, about 170 MB. They take about 350 MB on the disk and leave when you uninstall the app. The mic page works right away.
- **Updates** come by themselves. The app looks for one when it opens and every 4 hours, and downloads it in the background. Press **Update to ...** under the name of the app, or quit the app: then it goes in too. Click the version number to look right now. Your settings stay.
- **The X** only hides the window, so your voice, hotkeys and downloads go on. Click the icon by the clock to get it back. Right-click it and pick **Quit** to really close the app.
- **New files** go to the folder at the bottom left (`Downloads\Armori Hub` at first). Your own files are never changed or overwritten.
- **Small file / Normal / Best quality:** Best keeps the picture and sound of a video as they are when the new type allows it.
- **Pictures** lose their hidden details, such as the place and the camera. See-through parts turn white in types that cannot be see-through, such as JPG.
- **Downloads** take one video per link. Playlists, live streams, private videos and videos that need a sign-in are refused.
- **A download that suddenly fails:** sites change often. Press **Update downloader** and try again.
- **Mic volume and mute** are the ones of Windows, so Discord, games and calls all follow them. When you quit the app while it muted your mic, it asks if you want to unmute.
- **The mute hotkey** works while the app is open, also when the window is hidden. A game that runs as administrator can keep it from working.
- **Hear yourself** needs headphones. On speakers it squeals.

### The voice changer

Other apps can only hear the new voice through a pretend mic. [VB-CABLE](https://vb-audio.com/Cable/) is a free one, and the Voice page links to it. It is not part of this app.

1. Download it, unpack the zip, right-click the setup program and pick **Run as administrator**. Restart the PC.
2. If you hear nothing after that, Windows has picked the cable as your speaker. Pick your headphones again. The Voice page shows a button for it.
3. Turn the voice on, and pick the mic it names (**CABLE Output**) in Discord or your game.

- **E-girl, Goth mommy and Normal mommy** listen to how high you talk and find the right pitch by themselves, in about a second. The Pitch slider moves them from there.
- **Sounds** can be any sound or video file. They also play while your mic is muted. Only one plays at a time.
- **If Discord cuts your sounds off,** turn off its noise suppression.
- **Your real mic and headphones** are the ones Windows uses for everything.

### The keyboard page

It works with the RK R75, wired or wireless, US or UK keys. It speaks VIA, like [usevia.app](https://usevia.app), and only changes settings: the software inside the keyboard is never replaced. Changes are stored in the keyboard, so they also work on other PCs.

- **Plug it in with its cable** and close usevia.app. Only one app at a time can talk to the keyboard.
- **Layers** are more sets of keys on the same keyboard. The Fn layer works while you hold Fn. Gray keys do the same as on the layer below.
- **Factory keys that erase everything:** some R75 come with one, such as Fn + Space. The page points it out and can turn it off.
- **Macros** type like a US keyboard. With another layout in Windows some signs come out different.
- **Backup** saves all of it in a file. Do that before you try things out.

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

The tests need FFmpeg, Node and yt-dlp in `src-tauri\bin`. The first command gets them the same way the app does, once.

```powershell
cd src-tauri; cargo test --lib -- --ignored get_the_tools
cd src-tauri; cargo test --lib     # converts real files to every type
npm.cmd test
cd src-tauri; cargo test --lib -- --ignored real_   # needs a mic and a speaker
tools\check-app.ps1 -Online        # clicks through the built app
tools\check-app.ps1 -Voice         # the voice page, with the speaker in place of VB-CABLE
tools\check-app.ps1 -Keyboard      # the keyboard page, with a file in place of a keyboard
tools\check-app.ps1 -FirstStart    # the first start, with the real download
tools\check-update.ps1 -Build      # installs a test copy, lets it update itself, uninstalls it (needs the key)
```

## Putting out a new version

1. Change the version: `npm.cmd version 0.6.0 --no-git-tag-version`.
2. Commit and push to `main`.

GitHub then tests it, builds the installer, signs it and makes the release (`.github/workflows/release.yml`). Every installed copy finds it by itself. A push without a new version releases nothing.

The app only installs updates that are signed with our key. The public half is in `src-tauri/tauri.conf.json`. The private half is not in this repo: GitHub has it as the secret `TAURI_SIGNING_PRIVATE_KEY`. If it is ever lost, installed copies cannot update anymore, so keep a backup.

## Where things are

| Path | What it does |
|---|---|
| `src/tools/all.ts` | The list of tools. A new tool gets one line here |
| `src/tools/converter.ts`, `downloads.ts`, `mic.ts`, `voice.ts`, `keyboard.ts` | One file for each tool's page |
| `src/keyboard/boards.ts` | The versions of the R75, where their keys sit, and how to tell them apart |
| `src/keyboard/keycodes.ts` | What the number of a key means, and the list to pick from |
| `src/keyboard/macros.ts`, `lights.ts` | Macros as steps, light effects and colors |
| `src/keyboard/keysPart.ts`, `macrosPart.ts`, `lightsPart.ts`, `backupPart.ts` | The four parts of the keyboard page |
| `src/ui/controls.ts` | Sliders, the level bar and recording a hotkey |
| `src/ui/jobList.ts` | The list with progress, Show, Cancel and Try again |
| `src-tauri/src/convert.rs` | Converting, with FFmpeg |
| `src-tauri/src/download.rs` | Downloading, with yt-dlp, and its errors in plain words |
| `src-tauri/src/jobs.rs` | The waiting line: two converts and two downloads at once |
| `src-tauri/src/mic.rs` | Mic volume, mute, level and hearing yourself |
| `src-tauri/src/voice.rs` | The voice changer: mic in, new voice and sounds out |
| `src-tauri/src/effects.rs` | The voices themselves: pitch, robot, radio, cave, monster, and the numbers of the three women |
| `src-tauri/src/throat.rs` | Moves pitch and throat size apart, which is what makes a woman's voice and not a chipmunk |
| `src-tauri/src/tray.rs` | The icon by the clock, and what the X does |
| `src-tauri/src/sound.rs` | Finds and opens mics, speakers and the cable |
| `src-tauri/src/mic_page.rs`, `voice_page.rs` | What those two pages can call |
| `src-tauri/src/keyboard.rs` | Talks to the keyboard |
| `src-tauri/src/keyboard_page.rs` | What the keyboard page can call, and the copies in files |
| `src-tauri/src/keyboard_pretend.rs` | A pretend keyboard for the tests |
| `src-tauri/src/hotkeys.rs` | All hotkeys, for mute and for sounds |
| `src-tauri/src/updates.rs`, `src/ui/version.ts` | New versions of the app itself |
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

How the versions of the R75 number their keys comes from the maker's own VIA files and from [R75-Customiser](https://github.com/DidoucheinSTI2D/R75-Customiser). The key codes are the ones of [QMK](https://qmk.fm).
