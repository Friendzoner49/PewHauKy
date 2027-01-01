<p align="center"><img src="assets/logo.png" width="109" alt="PewHauKy logo"></p>
<h1 align="center">PewHauKy</h1>
<p align="center">Cut and join very long talk shows and streams, with live chat on top. For Windows.</p>
<p align="center"><b>English</b> · <a href="README.vi.md">Tiếng Việt</a> · <a href="README.ru.md">Русский</a></p>

<p align="center">
  <a href="https://github.com/Friendzoner49/PewHauKy/releases/latest"><img src="https://img.shields.io/github/v/release/Friendzoner49/PewHauKy?label=version&color=125fd6" alt="version"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-125fd6" alt="Windows 10 | 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2ea552" alt="GPL-3.0"></a>
</p>

<p align="center"><a href="https://github.com/Friendzoner49/PewHauKy/releases/latest"><img src="assets/download-en.svg" height="64" alt="Download for Windows"></a></p>
<p align="center"><a href="https://github.com/Friendzoner49/PewHauKy/releases">All versions and release notes</a></p>

<p align="center"><a href="#what-it-does">What it does</a> · <a href="#install">Install</a> · <a href="#quick-start">Quick start</a> · <a href="#good-to-know">Good to know</a> · <a href="#report-a-problem">Report a problem</a> · <a href="#build-from-source">Build from source</a></p>

PewHauKy is a small Windows app for cutting and joining very long recordings, such as 7 to 12 hour talk shows and streams. It can also place a transparent live chat video on top of the picture. The interface is in English, Vietnamese and Russian.

PewHauKy is a remake of VideoReDo, written from scratch in Rust. It keeps the familiar VideoReDo way of working: mark, cut, join, and copy the parts that do not need encoding again. On top of that it adds live chat over the video, an export queue and encoding on the graphics card. This is an independent project. It uses no VideoReDo source code and is not affiliated with the makers of VideoReDo.

![Main window](docs/main-en.png)

## What it does

- **Cuts long videos:** mark the start, mark the end, press one key. Preview with a film strip and sound wave, down to a single frame. Move the mouse over the timeline to see the picture at that point, drag the two marks, scroll to move and hold Alt while scrolling to zoom.
- **Joins videos:** put several recordings one after another and export them as one file.
- **Overlays live chat:** drag and resize a transparent MOV (ProRes 4444), for example one exported from ChatOverlay. The chat is cut together with the video, and its place is remembered for each resolution.
- **Checks the chat length:** if the chat and the video differ by more than 1 second, the app tells you and does not add it.
- **Exports fast:** parts without chat are copied without re-encoding when the source allows it. The rest is encoded on the graphics card (NVIDIA NVENC, AMD AMF), or on the CPU if there is none.
- **Exports in the background:** queue several videos and keep cutting the next one.
- **Fits YouTube:** the bitrate starts from YouTube's recommended levels, and the file size is estimated before you export.
- **Shows progress on the taskbar:** the app's taskbar icon fills up while a video is exporting, even when the window is minimised.
- **Updates itself:** when a new version is on GitHub, the app shows a button. It downloads and replaces the app only after you agree.
- **Your own shortcuts:** every key can be changed. Point at a button to see what it does and its key.

## Install

1. Open the [latest version](../../releases/latest), download the file that ends in `windows.zip` and unpack it.
2. Run `PewHauKy.exe`. Nothing needs to be installed.

The app is not code-signed, so Windows may show "Windows protected your PC" the first time. It needs 64-bit Windows 10 or 11.

The app picks its language from Windows. You can change it at any time in the **Language** menu. The size of text and buttons is in **File > Settings**.

The sun or moon button at the top right switches between light and dark. The app also switches by itself, by the clock of your PC: light from 6:00, dark from 18:00. You can turn this off in **File > Settings**.

To update later, press **Help > Check for updates**. The app also reads the list of releases on GitHub at most once every 20 hours when it opens, and sends nothing about you or your videos. You can turn this off in **File > Settings**.

## Quick start

1. Drop a video into the window. If a chat file with the same name lies next to it, the app offers to add it.
2. Press `I` at the start of a part, `O` at the end, then `X` to cut it out. Press `T` to keep only that part.
3. Press **Export video**, check the settings, then **Start export**.

![Light colors](docs/main-light-en.png)

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| `Space` | Play or pause | `Ctrl+O` | Open video |
| `←` `→` | 1 frame | `Ctrl+J` | Join another video |
| `Ctrl+←` `Ctrl+→` | 5 seconds | `Ctrl+L` | Add chat |
| `PageUp` `PageDown` | 1 minute | `Ctrl+S` | Save project |
| `=` `-` `0` | Zoom in, zoom out, show all | `Ctrl+E` | Export video |
| `Ctrl+Z` `Ctrl+Y` | Undo, redo | `Ctrl+U` | Export queue |

The full list is in **Help > Keyboard shortcuts**.

![Export queue](docs/queue-en.png)

## Good to know

- Parts with chat are always encoded again. Parts without chat are copied only when format, size and frame rate match the export.
- When the source is a low-bitrate AV1 or VP9 file, YouTube's recommended level can make the export several times larger than the source. Choose H.265, **−30%** or your own bitrate for a smaller file.
- Vertical videos open, cut, join and export like horizontal ones, phone recordings included. Phone videos with a rotation flag or HDR are always encoded again, and HDR is converted to normal SDR colour.
- When vertical and horizontal videos are joined, the picture follows the longest one and the others get black bars.
- The **Timeline & title** tab is optional. It needs a separate engine, installed on your PC, that is not part of this repository. PewHauKy itself never talks to an AI service. Everything else works without the engine.
- With [PewPew Tracker](https://github.com/Friendzoner49/PewHauKy/tree/pewpew-tracker) on the same PC, that tab can get the automatic subtitles of your own YouTube videos and send an approved title and timeline to Tracker. YouTube changes only when you confirm in Tracker. PewHauKy never holds a YouTube login.

## PewPew Tracker

The [`pewpew-tracker`](https://github.com/Friendzoner49/PewHauKy/tree/pewpew-tracker) branch of this repo holds PewPew Tracker, a Windows app that tracks progress on cutting talkshow clips from old livestreams: it matches published clips to their streams and lists what to download. Its interface is in Vietnamese.

- Download: [**PewPewTracker-windows-x64.zip**](https://github.com/Friendzoner49/PewHauKy/releases/download/tracker-latest/PewPewTracker-windows-x64.zip). Older versions are [here](https://github.com/Friendzoner49/PewHauKy/releases?q=tracker&expanded=true).
- Tracker releases use `tracker-v…` tags and are never marked as the latest release, so PewHauKy's download link and updater are not affected. To release one: **Actions** tab, **PewPew Tracker release**, **Run workflow** on `main`.
- Tracker's source is MIT licensed (see `LICENSE` on that branch).

## Report a problem

Choose **Help > Get the log file for a bug report** and attach that file to an issue. The log holds your graphics card, driver, export settings and errors. It also holds the names and folders of your video files, so look through it before you post it.

## Build from source

The Windows build is made on Linux. You need Rust with the `x86_64-pc-windows-gnu` target, `mingw-w64`, `nasm`, `meson`, `ninja` and `pkg-config`.

1. Run `./get-deps.sh <folder>` to download the sources: `FFmpeg` (n7.1.1), `x264` (stable branch, commit `31e19f92f00c`), `dav1d` (1.5.1), `zlib` (1.3.1), `nv-codec-headers` (n12.1.14.0) and `AMF` (v1.4.35).
2. Run `<folder>/build-deps.sh win`.
3. Run `PEW_FFMPEG_WIN=<folder>/out-win cargo build --release --target x86_64-pc-windows-gnu`.

For a test build on Linux, use `<folder>/build-deps.sh linux`, then `PEW_FFMPEG_LINUX=<folder>/out-linux cargo build --release`. Unit tests run with `cargo test`. The scripts in `tests-py/` make videos with a barcode in every frame and check the exported file.

| Files in `src/` | Purpose |
| --- | --- |
| `ff`, `encoder` | FFmpeg wrapper, hardware check, bitrate |
| `export`, `queue`, `nhatky` | Export, background queue, log |
| `chat`, `chatview`, `compose` | Reading and blending the live chat |
| `player`, `audio`, `thumbs`, `wave`, `gl` | Preview |
| `app`, `view`, `dialogs`, `keys` | Interface and shortcuts |
| `tt`, `bomay` | Timeline tab and the calls to its engine |
| `noi` | The local link to PewPew Tracker |
| `theme`, `taskbar`, `update` | Colors, taskbar progress, updates |
| `lang`, `lang_table` | Languages |

To fix a translation, edit `src/lang_table.rs`. Vietnamese is the original text, and `cargo test` checks that nothing is missing.

### Make a release

1. Raise `version` in `Cargo.toml` and run `cargo build`, so that `Cargo.lock` follows.
2. Write what is new in `release-notes/<version>.md`. This text becomes the release description and also shows in the app.
3. Push to `main`, then open **Actions > Release** and press **Run workflow**.

The workflow builds everything from source, runs the tests, packs the zip and publishes the release. It runs only by hand and stops if that version is already out. Copies of PewHauKy then offer the update by themselves.

The app looks for releases with a tag like `v0.4.0` and a file named like `PewHauKy-0.4.0-windows.zip`. The zip holds `PewHauKy.exe`, the guides and the licence files. To make the same zip on your own PC, run `./package.sh`. To publish from a fork, change `REPO` in `src/update.rs`.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). PewHauKy.exe contains FFmpeg and x264, which are GPL, so anyone who shares the exe has to share this source as well. Other libraries are listed in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

The look of the app follows ideas from the design notes in [awesome-design-md](https://github.com/VoltAgent/awesome-design-md).
