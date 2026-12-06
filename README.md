<div align="center">

<img src="docs/media/banner.webp" width="880" alt="Flux Island: a living island for the top of your Windows screen">

[![Latest release](https://img.shields.io/github/v/release/riziry/FluxIsland?label=release)](https://github.com/riziry/FluxIsland/releases/latest)
![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D6?logo=windows)
[![Arch Linux: in development](https://img.shields.io/badge/Arch%20Linux-in%20development-lightgrey?logo=archlinux)](#linux-arch)
![Rust](https://img.shields.io/badge/core-Rust-B7410E?logo=rust)
![Qt 6](https://img.shields.io/badge/UI-Qt%206%20Quick-41CD52?logo=qt)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

[**Download for Windows**](https://github.com/riziry/FluxIsland/releases/latest) · [Watch the video](docs/media/flux-island-promo.mp4) · [Documentation](docs/README.md) · [Changelog](CHANGELOG.md) · [Build from source](#building-from-source)

<br>

<img src="docs/media/demo.webp" width="840" alt="Flux Island in motion: music on the island with its clock and timer bubbles, a message arriving, the Home, Media, Timer, To-do and System pages, and the switch to notch style">

</div>

**Flux Island** turns the top of your Windows screen into a small, living island. It waits there as a pill (or a notch hanging from the screen edge) and reacts to what your PC is doing: the song that's playing, a running timer, a message, the volume, a charger. Hover or click it and it opens into pages for music, AI chat, timers, to-dos, files, system stats and mini games.

It's free and open source, with a Rust core and a GPU-drawn Qt Quick interface that stays light while idle. You can change almost everything about it, in Settings or in one plain-text config file.

> **New name, same island.** Flux Island was called *Dynamic Island for Windows* up to version 2.5, and its files and folders kept that name through 2.6. Since 2.7 everything is called Flux Island: `FluxIsland.exe`, `%APPDATA%\FluxIsland`, `%LOCALAPPDATA%\Programs\FluxIsland`. **On 2.6 or older?** The in-app update can't make that jump: download the new setup and run it once. It moves your settings, to-dos and chats over and replaces the old install. (This repository was `riziry/DynamicIslandv2`, and GitHub forwards the old address.)

### Quick start

1. Download **`FluxIsland-Setup-v<version>.exe`** from the [latest release](https://github.com/riziry/FluxIsland/releases/latest) and run it. No admin rights needed.
2. The setup wizard asks for your name, the look, and which pages you want. Press **Finish**.
3. Hover the island at the top of your screen, or press `Ctrl+Alt+I`. `Alt+Space` opens the launcher.

More options (portable zip, silent install, uninstalling) are under [Install](#install).

---

## Contents

- [Features](#features)
- [Requirements](#requirements)
- [Linux (Arch)](#linux-arch)
- [Install](#install)
- [Using it](#using-it)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Setting up the extras](#setting-up-the-extras)
- [Settings](#settings)
- [Config file](#config-file)
- [Command line (IPC)](#command-line-ipc)
- [From Dynamic Island v1 to Flux Island](#from-dynamic-island-v1-to-flux-island)
- [Building from source](#building-from-source)
- [How it's built](#how-its-built)
- [Troubleshooting](#troubleshooting)
- [Where your data lives](#where-your-data-lives)
- [Contributing](#contributing)
- [Credits](#credits)
- [License](#license)

Going deeper: the [documentation](docs/README.md) has the full [config file reference](docs/config.md), every [command line](docs/ipc.md) command, the [architecture](docs/architecture.md) and the [development guide](docs/development.md).

---

## Features

### On the closed island

<p align="center">
  <img src="docs/screenshots/pill-idle.png" width="201" alt="Closed and idle: the date and time">
  &nbsp;&nbsp;
  <img src="docs/screenshots/pill-music-timer.png" width="358" alt="Music with a timer running: the timer in a bubble on the left, the clock in a bubble on the right">
</p>

- **Live activities**: the playing song (artwork, and bars that move with the music), a running timer, or both at once. When nothing is going on, an idle clock and date.
  - While music or a timer has the island, the clock splits off into a round bubble on its right (hours over minutes). Hover it to see the date and the weather; click it to open Home. In notch style the bubble is a small notch of its own, hanging from the screen edge, that peels away from the island along the top.
  - A timer running under music gets its own bubble on the left, with its ring and the time left. Hover it to see when it ends; click it to open the timer.
  - Music keeps the island only while it plays. A couple of seconds after it stops, the island goes back to normal (resume it from Home).
  - With lyrics on (see Media below), the line being sung shows on the music pill too: each new line rolls up into place, and between lines the pill shows the song's title. The pill widens once per song to fit its lines; a longer line glides once to show its end.
- **System events**: volume and brightness (drag the bar to change them), charging and battery levels, Wi-Fi/Ethernet, Bluetooth devices, displays, microphone mute, clipboard copies and track changes.
- **Privacy dots**: a green dot while an app uses the camera and an orange one while an app uses the microphone, like a phone's status bar. They stay on the island whatever it shows (beside the tab over fullscreen apps too), and a short note names the app when it starts.
- **Notifications from other apps**: WhatsApp, Discord, browsers, mail, or anything else that shows a Windows notification. You get the app icon, the sender and two lines of the message. Several messages from the same app are grouped on one card with a counter. Click a card to bring the app forward.
- **Do not disturb**: holds app notifications and gives you a summary when you turn it off.
- **Smart visibility**: tucks into a tiny tab over fullscreen video and games, or when a window sits under it.

<p align="center">
  <img src="docs/screenshots/event-notify.png" width="485" alt="A Discord message shown on the island">
  <br>
  <img src="docs/screenshots/event-volume.png" width="399" alt="Volume event with a draggable bar">
  <img src="docs/screenshots/event-charging.png" width="399" alt="Charging event in notch style, with the battery level">
</p>

### Pill or notch

The island floats just below the top of the screen as a pill, or hangs from the screen edge as a notch, its bubbles hanging beside it as small notches of their own. Switching morphs one into the other: the island rises to the edge, squares its top corners and grows its shoulders.

<p align="center"><img src="docs/screenshots/pill-notch.png" width="413" alt="Notch style: the island and its two bubbles hanging from the top edge of the screen"></p>

### Pages (hover or click the island to open)

| Page | What it does |
|---|---|
| **Home** | Greeting, clock, battery, the weather (type a city in Settings → Pages & Home; from Open-Meteo, no account needed), a "Now" card (running timer, playing song or next to-do, with live progress) and up to 5 shortcuts you choose. |
| **Media** | Artwork, title, artist, the source app, a seek bar that previews the time while you drag, play/pause/skip, a volume slider (click the speaker to mute), blurred ambient artwork, and equalizer bars that follow the actual audio. **Lyrics** (the Lyrics button turns them on and off, here and on the closed island; from LRCLIB, no account needed): the words scroll with the song and the line being sung lights up; drag or wheel to read ahead, click a line to jump there, and nudge a song's timing with − / + if its lyrics run early or late. The line also shows on the closed island while music plays. Works with any app that shows media controls in Windows. |
| **AI chat** | Claude, Gemini or GPT. Sign in through the official CLIs in your browser, or use an API key. Markdown replies (tables, code blocks with copy, task lists…), with the model name under every answer. |
| **Timer** | Presets, ± and scroll to adjust, the "ends at" time, pause/resume, +1 min, and a ring countdown. **Focus** mode runs focus and break rounds back to back (25 / 5 min, four rounds and a long break by default; all adjustable), with the whole session drawn to scale, Skip, and a chime and a note on the island at each change. Breaks show in green. |
| **To-do** | Add, edit in place, tick off (done items glide to the bottom), with a progress bar. Pop it out into a floating window (see below). |
| **Shelf** | Drop files on the island to park them, and drag them out later. Choose Copy or Move; see thumbnails, type badges and sizes. The **Clipboard** tab keeps your last 40 text copies: click one to copy it again and paste it wherever you like, drag it out as a .txt, or pin it to the Shelf. Passwords (copies a password manager marks as private) stay hidden behind dots, in the list and in the "Copied" note, until you press the eye. Kept in memory only, never saved. |
| **System** | CPU, memory and disk gauges that change colour under load, a CPU history chart, uptime and process count. |
| **Games** | Blocks (falling-block puzzle), Sudoku (unique-solution puzzles, three levels), Mines and Merge (slide tiles, equal numbers merge, one-step undo). Best scores are kept. |

You choose which pages appear and in what order (Settings → Pages & Home). A hidden page still opens if you ask for it directly, with a Home shortcut or a hotkey.

<table>
  <tr>
    <td align="center"><img src="docs/screenshots/home.png" width="400" alt="Home page: greeting, clock, battery, a running timer and five shortcuts"><br><sub>Home</sub></td>
    <td align="center"><img src="docs/screenshots/media.png" width="400" alt="Media page: artwork, title, artist, seek bar, controls and volume over blurred artwork"><br><sub>Media</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/timer.png" width="400" alt="Timer page counting down with a ring"><br><sub>Timer</sub></td>
    <td align="center"><img src="docs/screenshots/todo.png" width="400" alt="To-do page with open and completed tasks"><br><sub>To-do</sub></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/ai.png" width="400" alt="AI chat page with provider tabs, model picker and suggestions"><br><sub>AI chat</sub></td>
    <td align="center"><img src="docs/screenshots/system.png" width="400" alt="System page: CPU, memory and disk gauges and a CPU history chart"><br><sub>System</sub></td>
  </tr>
  <tr>
    <td align="center" colspan="2"><img src="docs/screenshots/sudoku.png" width="400" alt="Sudoku in the Games page"><br><sub>Games</sub></td>
  </tr>
</table>

### Floating To-do

- The **pop-out** button on the To-do page lifts the list out of the island into its own window, which stays on top of other apps. Drag it by its header and resize it from its edges. It remembers where it was and comes back when the app starts. While it's out, the island hides its own To-do page; close the window (×) and the list flies back into the island.
- **Tuck it away**: drag the window into the left or right screen edge and keep pushing a little (it squeezes and shows an accent glow), then let go. Or fling it quickly toward an edge. It becomes a slim tab on that edge showing "To-do" and your open-task count.
- **Get it back**: click the tab, or pull it out from the edge. Drag the tab up or down to move it along the edge. The To-do hotkey (`Ctrl+Alt+T`) opens it too.

<p align="center">
  <img src="docs/screenshots/todo-float.png" width="300" alt="The floating To-do window">
  &nbsp;&nbsp;&nbsp;&nbsp;
  <img src="docs/screenshots/todo-tab.png" alt="Tucked into a screen edge: a slim tab with the To-do label and the open-task count">
</p>

### Launcher

Press **Alt+Space** to search installed apps and your files, calculate (`12*7`), start a timer (`5 min`, `1h30`, `90s`, `1:50`, or `5 menit`; Enter starts it), open websites, or search the web with `?term`.

- **Files and folders** show under the apps that match, found by name (every word you type, in any order). Type `/` first to search only files, with Windows' own search one click away for words inside files. The launcher keeps its own list of the names in your Desktop, Documents, Downloads, Pictures, Music, Videos and OneDrive (or the folders you choose in Settings → Launcher & wallpapers), built in the background and refreshed as you use it. Hidden folders and ones like `.git` and `node_modules` are skipped; nothing leaves your PC.
- **Your own commands** from the [config file](#config-file) show up here too: type the name and press Enter.

<p align="center"><img src="docs/screenshots/launcher.png" width="627" alt="The launcher answering 12*7 = 84"></p>

### Wallpaper picker

- **Local**: your wallpaper folder, with the current one marked. Shuffle, or switch the folder from the picker.
- **Online**: Wallhaven, Konachan (safe only), Unsplash and Bing's images of the day. Click one to download and apply it.
- **Wallhaven filters**: General / Anime / People and SFW / Sketchy / NSFW chips. When NSFW is on together with SFW or Sketchy, every page mixes all of them. A search shows the best matches from everything, not just this month's top list.
- Fit modes: Fill, Fit, Center, Span.

### Also

- **Caffeine**: keeps the PC and screen awake while it's on.
- **Themes**: a dozen palettes, a theme from your wallpaper, or your own colours. Bundled fonts: Inter and JetBrains Mono Nerd Font.
- **Smooth motion**: spring animations everywhere, with adjustable speed (or off), and pages that slide or cross-fade.
- **Setup wizard** on first start, and a hidden easter egg somewhere in Settings.

---

## Requirements

- Windows 10 (1809 or newer) or Windows 11, 64-bit.
- Nothing else to install: the download includes the Qt runtime.
- Optional, for AI sign-in without API keys: the official CLIs (`claude`, `agy`, `codex`). The app can install them for you.

---

## Linux (Arch)

An Arch Linux version is in development. It isn't ready to try yet, so for now Flux Island runs on Windows only. This section will say when there's something to install.

---

## Install

### With the installer (recommended)

1. Download `FluxIsland-Setup-v<version>.exe` from the [latest release](https://github.com/riziry/FluxIsland/releases/latest) and run it.
2. Confirm. It installs for your Windows user only, with no admin rights needed, into `%LOCALAPPDATA%\Programs\FluxIsland`. It adds a Start menu entry, *Start with Windows* and an entry in **Apps & features**, then starts the island.
3. On first start, the **setup wizard** asks for your name, look, pages, and whether you want notifications and AI. Press **Finish**.

To update, run a newer installer: it closes the running island, updates it in place and starts it again, keeping your settings and to-dos. Installed copies can also update themselves from this repository's releases (Settings → About, and a check at start): the update replaces the whole app folder, so the exe, its UI and the Qt runtime always come from the same build. For scripts there is `FluxIsland-Setup-v<version>.exe --silent`, which installs without questions or windows and returns exit code 0 on success.

> The installer and the app aren't code-signed yet, so Windows SmartScreen may say it "protected your PC" the first time. Choose **More info → Run anyway**.

### Portable zip

1. Download `FluxIsland-v<version>.zip` from the same release and extract the whole folder. `FluxIsland.exe` needs the files around it (`flux_qt_bridge.dll`, the Qt libraries and plugins, `fonts/`).
2. Run `FluxIsland.exe`. The setup wizard's *Install* step can still install it as above, with an optional desktop shortcut, or you can keep running it from the folder.

You can run the wizard again from the tray icon menu (**Setup wizard…**) or Settings → Advanced → Setup.

Upgrading from v1? See [Coming from v1](#coming-from-v1).

### Uninstall

Windows Settings → **Apps → Installed apps → Flux Island → Uninstall**, or run `FluxIsland.exe --uninstall`. You'll be asked whether to keep your settings, to-dos and chats.

---

## Using it

| Do this | To |
|---|---|
| Hover or click the island | Open it |
| Hover the clock or timer bubble | See the date and weather, or when the timer ends |
| Click the clock or timer bubble | Open Home, or the Timer page |
| Swipe on the touchpad, scroll over the page dots, or press ← → | Change page |
| Hover the page dots | See every page as an icon dock; click one to jump there |
| Right-click the island (or the tray icon) | Open the menu: Settings, Wallpapers, Do not disturb, Setup wizard, Quit |
| Scroll over the closed island | Change the volume |
| Middle-click the island | Play / pause |
| Drop files on the island | Add them to the Shelf |
| Click an event or notification | Act on it (open the app, the page…) |
| Esc | Close the island |

---

## Keyboard shortcuts

All of them can be changed in Settings → Shortcuts.

| Shortcut | Action |
|---|---|
| `Ctrl+Alt+I` | Open / close the island |
| `Alt+Space` | Launcher |
| `Ctrl+Alt+C` | AI chat |
| `Ctrl+Alt+T` | To-do (brings the floating window forward when it's popped out) |
| `Ctrl+Alt+Y` | Timer |
| `Ctrl+Alt+P` | Pause / resume the timer |
| `Ctrl+Alt+M` | System page |
| `Ctrl+Alt+H` | Shelf |
| `Ctrl+Alt+W` | Wallpaper picker |
| `Ctrl+Alt+D` | Dismiss the current event |
| `Ctrl+Alt+S` | Settings |

Inside the open island: `1`–`8` jump to a page, and `Space` plays/pauses (or pauses the timer). Games have their own keys (Blocks: ← → ↑ ↓ Space P; Sudoku: 1–9, arrows, Backspace).

---

## Setting up the extras

### Notifications from other apps

The island reads the Windows notification centre. Windows has to allow it once:
**Windows Settings → Privacy & security → Notifications → Let apps access your notifications** (on). An app only shows up on the island if its own Windows notifications are on.
In Settings → Notifications → *Apps* you can hide the message text and mute apps; *How long notes stay* sets how long they show.

### AI chat

Settings → AI chat:
- **Browser sign-in** (recommended): uses your own Claude, Google or ChatGPT account through the official CLI. If the CLI is missing, *Sign in* installs it first (for Gemini that's just the standalone `agy` CLI, not the full Antigravity app).
- **API key**: paste a key instead. Keys are encrypted for your Windows user (DPAPI).
- **System instructions**: tell the assistant how to answer. They apply to every provider and sign-in method.

### Wallhaven NSFW

Wallhaven only returns NSFW results to a signed-in account:
1. On wallhaven.cc → Settings → **Browsing**, allow NSFW.
2. Copy your API key from Settings → **Account**.
3. Paste it in Settings → Launcher & wallpapers → *Online (Wallhaven)* → *API key*, then turn on the **NSFW** chip in the picker.

NSFW thumbnails are blurred until you hover them (this can be turned off).

---

## Settings

Open Settings from the island's right-click menu, the tray icon, the Home shortcut, or `Ctrl+Alt+S`. Use the search box (`Ctrl+F`) to find any option.

<p align="center"><img src="docs/screenshots/settings.png" width="675" alt="Settings, Appearance section: a preview of the island closed and open, and the theme palettes"></p>

| Group | Sections |
|---|---|
| | General (your name, start with Windows, the greeting) |
| Island | Appearance (theme, style, corners, background, border, font, with a live preview) · Size & position · Visibility & clock (when it shows, fullscreen apps, the idle clock) · Mouse & animation · Notifications |
| Pages | Pages & Home (where it opens, page order, Home shortcuts, weather) · Media (sound bars, glow, album art, lyrics) · Timer, To-do & Shelf (also Focus sessions) · AI chat · Launcher & wallpapers |
| System | Shortcuts · Advanced (renderer, config file, data folder, setup) · About |

---

## Config file

Everything the Settings window sets (and a little more) is also in a plain text file you can edit, in the spirit of Hyprland's config:

```
%APPDATA%\FluxIsland\fluxisland.conf
```

Open it from Settings → Advanced → Config file → **Edit**, or with `FluxIsland.exe --ipc config open`. It's written the first time the island starts, with every key, its current value and a comment saying what it does. Save it and the island picks up the change right away (only `appearance:renderer` waits for a restart). The Settings window writes its changes into the same file, on the same lines, so you can use either.

```ini
# a comment: a # at the start of a line, or " # " after a value
$accent = #7aa2f7                 # a variable, used below as $accent

island {
    size = large                  # compact | default | large
    offset_y = 4
    visibility = auto_hide        # always | smart | auto_hide
}

appearance {
    palette = tokyonight
    corners = rounded
}

clock:seconds = true              # one key on its own line

theme {                           # replace single colors of the palette
    accent = $accent
}

commands {                        # your own: launcher, Home tiles, hotkeys, --ipc run
    github = https://github.com
    update-all = >winget upgrade --all
}

animations {                      # each moment on its own: on|off, pace, curve, style
    bump   = off                  # no nudge when a notification arrives
    island = on, 1.2, snappy      # glide along your own curve instead of the spring
    pages  = on, 0.8, , fade
}

curves {
    snappy = 0.05, 0.9, 0.1, 1.05 # a cubic Bézier, like Hyprland's bezier
}

hotkeys {
    launcher = Alt+Space
    ai =                          # empty: no shortcut
    github = Ctrl+Alt+G           # one of your commands
}

ai {
    system_prompt = """
Answer briefly, in the user's language.
"""
}

source = ~/island-themes/night.conf   # read another file here
```

- **Values:** `true` / `false` (also `yes` / `no`, `on` / `off`), numbers, a word from the list in the key's comment, text, and comma-separated lists (`pages:order = home, media, timer`).
- **Quotes** keep spaces at the ends of a value, or a ` # ` inside it. A text over several lines goes between `"""` lines.
- **Colors** (in `theme`): `#rrggbb`, `rgb(rrggbb)`, `rgba(rrggbbaa)` or `0xaarrggbb`. Text, cards and the rest are worked out from the colors you set.
- **`source`** reads another file at that spot (relative to the file it's in; `~` is your user folder), handy for themes you swap. Files you source are watched too.
- **Mistakes** don't stop the rest of the file: a line the island can't read is skipped, and a short note on the island names it (*Config file · line 12: unknown key `scal` in `island`*). Click the note to open the file. Settings → Advanced shows it too, and `error.log` lists every one.
- **Your own commands** (`commands { name = … }`): a link, a folder, a settings page, a program with its arguments, or `>` and a terminal command. Type the name in the launcher, pick it as a Home tile, give it a shortcut in `hotkeys`, or run `--ipc run name`.
- **Animation:** `animation { page_transition = fade }` and the lengths everything moves by (`fast_ms`, `normal_ms`, `slow_ms`, `emphasis_ms`). And, like Hyprland's `animations`, every moment on its own in `animations { name = on|off, pace, curve, style }`: the island, pages, the bump when a note arrives, the shine, the fullscreen tab's ping, rolling digits, confetti and more, with your own Bézier curves in `curves`. What a line leaves out comes from the moment above it (`global` > `island` > `bump`). See [Animations](docs/config.md#animations).
- **Delete a line** to let the Settings window decide that value again.

What stays out of the file: API keys (they stay DPAPI-encrypted in `settings.json`), and things the app keeps track of by itself (window positions, launch counts, game scores, the Shelf's files).

The full guide, with every key, its values and its default, is in [docs/config.md](docs/config.md).

---

## Command line (IPC)

A running island accepts commands from a second instance:

```bat
FluxIsland.exe --ipc <command> [args]
```

Handy ones:

| Command | Does |
|---|---|
| `toggle` · `expand [page]` · `collapse` | Open / close |
| `page <home\|media\|ai\|timer\|todo\|shelf\|system\|games>` | Show a page |
| `launcher [text]` · `wallpaper [local\|online]` · `wallsearch <words>` | Launcher / wallpaper picker |
| `settings [section]` · `settings-search <words>` · `closesettings` | Settings |
| `timer <seconds\|toggle\|cancel>` · `todo <text>` · `todotoggle <n>` · `todoclear` · `shelf <path…\|clear>` | Tools (`todoclear` removes completed to-dos) |
| `ai send <text>` · `ai new` | AI chat |
| `game [blocks\|sudoku\|mines\|merge\|menu]` · `gameact <action> [right]` | Open a game · run a game action as the UI would (`blocks:drop`, `merge:move:1`, `mines:cell:40`, `sd:pad:5`, …) |
| `caffeine [on\|off]` · `theme <palette>` · `dismiss` | Misc |
| `config` · `config open` | Reload the [config file](#config-file) now · open it in your editor |
| `set <section:key> <value>` | Change one setting, by its config file name (`set island:scale 1.2`) or its `settings.json` name |
| `run <name>` | Run one of your [commands](#config-file) |
| `simulate <volume\|brightness\|charging\|track\|notify\|urgent\|drop>` | Show a sample event |
| `setup [step]` · `closesetup` | Open / close the setup wizard (closing does not mark setup as done) |
| `update [check\|install]` · `quit` | Check GitHub for a newer release (the result goes to `error.log`), or update and restart · Quit |

Every command, with examples for scripts and AutoHotkey: [docs/ipc.md](docs/ipc.md).

Other flags:
- `--silent`: start without the hello event.
- `--install [--desktop | --no-desktop] [--no-startup]`: the setup wizard's Install step without the UI. It copies the app to `%LOCALAPPDATA%\Programs\FluxIsland`, adds the Start menu and Apps & features entries, and points start-with-Windows at the installed copy. A desktop shortcut that's already there stays unless `--no-desktop`. An install from before 2.7 (`DynamicIsland`) is moved over: data folder, start-up entry, Apps & features entry, old folder removed.
- `--uninstall`.

---

## From Dynamic Island v1 to Flux Island

[Dynamic Island v1](https://github.com/riziry/DynamicIsland) is a WPF app written in C# and compiled with the C# 5 compiler that ships with Windows. Version 2 rebuilt it from scratch as *Dynamic Island for Windows*, renamed **Flux Island** after 2.5. It keeps v1's features, settings and look, but splits the app into three layers:

- **A Rust core** that owns the app's state and everything that talks to Windows: media sessions and audio, app notifications, power and battery, Bluetooth and networking, hotkeys, IPC, settings, and the AI and wallpaper services.
- **A Qt 6 Quick (QML) interface**, drawn by Qt's scene graph on the GPU. Every shape change of the island runs on spring physics at the display's refresh rate.
- **A small C++ bridge** that publishes the core's state to QML and sends actions back. It also takes care of the Win32 details of an always-on-top overlay: clicks pass through everywhere except the island, it never steals focus, and it stays above the taskbar.

|  | v1 | Flux Island (this repository) |
|---|---|---|
| Language | C# 5, WPF | Rust and QML, with a small C++20 bridge |
| Runtime | .NET Framework 4.8 (built into Windows) | Self-contained: the Qt 6 runtime ships in the download |
| Rendering | WPF | Qt Quick on the GPU (a software renderer is available as a fallback) |
| Download | A single `.exe` | An installer `.exe` or a portable `.zip` (about 44 MB each) |
| Data | `%APPDATA%\DynamicIsland` | `%APPDATA%\FluxIsland`, the same file format (v1's folder is moved there on the first start) |
| Updates from | [riziry/DynamicIsland](https://github.com/riziry/DynamicIsland/releases) | [this repository's releases](https://github.com/riziry/FluxIsland/releases) |

### New since v1

- **Real audio visualizer**: the equalizer bars follow what is actually playing (a live spectrum of the system audio), and the Media page has a volume slider with mute.
- **Floating To-do**: pop the list out of the island into its own always-on-top window, and tuck it into a screen edge as a slim tab.
- **Bubbles beside the pill**: while music or a timer has the island, the clock moves into a round bubble beside it, and a timer running under music gets its own bubble on the other side. They split off and merge back like drops of liquid.
- **Morphing transitions**: the To-do card leaves from and returns into the island's shape, the Home clock shrinks into the closed pill as the island closes, and pill and notch style morph into each other.
- **Lyrics, Focus sessions, weather, clipboard history, file search** and a [config file](#config-file) for everything.
- **Scripting**: `--install` sets the app up without the wizard, and there are many more `--ipc` commands.

### Coming from v1

1. **Quit v1 first** (tray icon → Quit). Flux Island also holds v1's single-instance lock, so the two never run at once.
2. Run the installer (or choose **Install** in the setup wizard of the portable zip). It installs into `%LOCALAPPDATA%\Programs\FluxIsland` and removes v1's install (`%LOCALAPPDATA%\Programs\DynamicIsland`) and its Apps & features entry.
3. Your settings, to-dos and AI chat carry over: on its first start Flux Island moves `%APPDATA%\DynamicIsland` to `%APPDATA%\FluxIsland` and reads the same files.

v1 won't offer Flux Island as an update, because it follows the v1 repository. From here on, updates come from this repository.

---

## Building from source

### Prerequisites

| Tool | Notes |
|---|---|
| **Rust**, GNU toolchain | `rustup toolchain install stable-x86_64-pc-windows-gnu`, then `rustup override set stable-x86_64-pc-windows-gnu` in the repository folder. The Qt bridge is built with MinGW, so the Rust side uses the matching GNU toolchain. |
| **Qt 6 for MinGW 64-bit** | From the [Qt Online Installer](https://www.qt.io/download-qt-installer-oss): *Qt 6.x → MinGW 64-bit*. It includes Qt Quick, Controls, Layouts, Shapes and Effects; also tick **Qt SVG** if your installer lists it separately. |
| **MinGW-w64** | The matching *MinGW 64-bit* toolchain from the same installer (*Build Tools*). |

The build finds the newest Qt 6 under `%USERPROFILE%\Qt` or `C:\Qt`, and the MinGW next to it. If yours live elsewhere, set `QT_DIR` (e.g. `D:\Qt\6.12.1\mingw_64`) and `MINGW_BIN` (e.g. `D:\Qt\Tools\mingw1510_64\bin`).

### Build

```bat
git clone https://github.com/riziry/FluxIsland.git
cd FluxIsland
build.bat
```

`build.bat` closes a running island, builds the release binary, deploys the Qt runtime into `target\release`, and copies `FluxIsland.exe` to the repository root (where it finds the runtime in `target\release`). If the app is already installed, the installed copy is updated too.

For other modes, call the script directly:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File build.ps1 check         # just type-check
powershell -NoProfile -ExecutionPolicy Bypass -File build.ps1 build         # debug build
powershell -NoProfile -ExecutionPolicy Bypass -File build.ps1 deploy-debug  # debug build + Qt runtime
powershell -NoProfile -ExecutionPolicy Bypass -File build.ps1 release       # what build.bat runs
powershell -NoProfile -ExecutionPolicy Bypass -File build.ps1 setup         # the installer (needs the release zip in dist\)
```

`build.rs` does the native part: it bundles `qml/` into a Qt resource, runs `moc`, `rcc` and `g++` to build `flux_qt_bridge.dll` (cached in `target\qt_cache` until the C++, QML, name or version changes), and embeds the icon, version and Per-Monitor-V2 manifest in the exe.

The app's name as people see it is set in one place, `[package.metadata.app] name` in `Cargo.toml`, next to the version. The identifiers (`FluxIsland.exe`, the data and install folders, the release files, the IPC window) are spelled out where they're used; `src/migrate.rs` moves an install from before the 2.7 rename (`DynamicIsland`) over to them.

For day-to-day work (debug switches, logs, the tests and live probes, QML sims, known traps), see [docs/development.md](docs/development.md).

**QML without rebuilding:** set `FLUX_DEV_QML=1` and start the app from the repository folder. It then loads `qml/Main.qml` from disk instead of the built-in copy, so a restart picks up your QML edits.

**Screenshots and the video:** everything in `docs/screenshots/` and `docs/media/` is rendered by the app itself from a demo profile, so nothing from your own PC can get in. With your island closed and a release build in `target\release`:

```bat
node tools\media\record.mjs %TEMP%\flux-media
node tools\media\render.mjs %TEMP%\flux-media --publish
```

The first plays a storyboard on a demo instance while it records its own window; the second composites, captions and encodes the video, the README loop, the banner and the screenshots in headless Edge, and copies them into `docs/`. Nothing to install besides Node. Details in [docs/development.md](docs/development.md#screenshots-and-the-video).

### Releasing

1. Bump `version` in `Cargo.toml`. It's the only place: the app, the exe's version resource and the Qt bridge all read it from there.
2. Run `release.bat`. It closes a running island, does a release build, and checks that the exe reports the new version. It writes two files to `dist\`:
   - `FluxIsland-v<version>.zip`: the portable folder, with `LICENSE.txt` and the third-party notices.
   - `FluxIsland-Setup-v<version>.exe`: the installer, built from `setup/`. It's a small Rust program with that zip built in. It unpacks the zip to a temporary folder and runs the app's own `FluxIsland.exe --install`, so the installer, the in-app setup wizard and the uninstaller all share one install path and one Apps & features entry.
3. On GitHub, create a release tagged `v<version>` and attach both files. Installed copies find it through the updater, which reads the `REPO` constant in `src/app_info.rs` (`riziry/FluxIsland`) and picks the release's `.zip`.

---

## How it's built

```
 Windows (media, audio, notifications, power, Bluetooth, network, hotkeys…)
        │
        ▼
 ┌──────────────────────────┐   state as JSON "slices"   ┌───────────────────┐
 │ Rust core                │ ─────────────────────────▶ │ C++ bridge        │
 │ src/features, controller │ ◀───────────────────────── │ cpp/              │
 └──────────────────────────┘   actions ("todo:add", …)   └─────────┬─────────┘
                                                                    │ Backend.*
                                                                    ▼
                                                          ┌───────────────────┐
                                                          │ Qt Quick UI (QML) │
                                                          │ qml/              │
                                                          └───────────────────┘
```

The core keeps the app's state and publishes it to the UI in "slices" (island, media, todos, settings, …). QML binds to them through the `Backend` object and sends user actions back as named actions. The bridge loads at runtime as `flux_qt_bridge.dll`.

More in [docs/architecture.md](docs/architecture.md): threads, every slice and action, one change followed end to end, and how to add a setting, a subsystem or a command.

Inside the core, each subsystem (toasts, media, lyrics, timer, weather, AI chat, launcher, wallpapers, …) lives in `src/features/` and owns its state: its fields are private, and it never sees the rest of the app. What it needs comes in as arguments (settings, the time, whether the island is open); what it wants done elsewhere goes back as a return value (a toast to show, "re-publish me"). `src/controller/` is the coordinator that holds one of each, routes actions and service events to them, and composes the views that span several (the island, Settings). So a subsystem can be read, changed and unit-tested on its own.

| Path | Contents |
|---|---|
| `src/main.rs` · `src/win_msg.rs` · `src/ipc.rs` | Entry point, single-instance guard, the hidden Win32 window for hotkeys, clipboard, power and IPC |
| `src/features/` | The subsystems, one file each, each owning its state and building its slice: toasts and their queue, the mini tab, media, lyrics, timer and Focus, weather, battery, privacy dots, notifications, AI chat, launcher, wallpapers, clipboard, Shelf, windows, System stats, pages, to-dos, theme |
| `src/controller/` | The coordinator: holds the subsystems and the island's navigation (`shell.rs`), routes background events (`events/`, one file per domain) and QML actions / `--ipc` (`actions/`, one file per page) to them, publishes slices (`publish.rs`, `island_view.rs`), runs the adaptive tick (`tick.rs`) and the config file's hot reload (`config_sync.rs`) |
| `src/services/` | Media sessions (GSMTC), CoreAudio and the audio visualizer, brightness, battery, Bluetooth, network, system stats, notification listener, hotkeys, camera / microphone use (privacy dots) |
| `src/weather.rs` · `src/lyrics.rs` | Home weather (Open-Meteo) and Media page lyrics (LRCLIB), both off until you turn them on |
| `src/ai/` · `src/markdown.rs` | Claude / Gemini / GPT through their CLIs or APIs, DPAPI key storage, usage limits, Markdown parsing |
| `src/launcher/` · `src/dragdrop.rs` | App index, file search, calculator, timer lengths, local and online wallpapers (Wallhaven, Konachan, Picsum, Bing), file drag-and-drop |
| `src/games/` | Blocks, Sudoku, Mines, Merge (one file each), their keys and actions, the Games slice |
| `src/store/` · `src/config/` · `src/theme.rs` · `src/motion.rs` · `src/physics.rs` | Settings, to-dos and chats on disk; the [config file](#config-file) (its keys in `schema.rs`, parser, write-back, watcher); theme palettes and wallpaper colours; the animation moments (switches, pace, curves, inheritance); spring physics |
| `src/installer.rs` · `src/updater.rs` · `src/app_info.rs` | Per-user install / uninstall, the GitHub release updater, version, name and repository |
| `src/migrate.rs` | Moves an install from before the 2.7 rename (`DynamicIsland`: data folder, install, start-up and Apps & features entries) over to Flux Island's names |
| `cpp/` · `src/qt.rs` | The Qt bridge: the `Backend` object and `image://flux/` provider (`bridge.cpp`), window plumbing: click-through, no-activate focus, topmost (`island_window.cpp`), the tray (`tray.cpp`), the C API Rust calls, screenshots and recording (`c_api.cpp`) |
| `qml/` | The UI: `IslandWindow.qml`, `ClosedPill.qml`, `EventToast.qml`, `PageDock.qml`, `SettingsWindow.qml`, `WizardWindow.qml`, the floating To-do (`TodoFloatWindow.qml`, `TodoCard.qml`, `TodoTabWindow.qml`, `TodoTabFace.qml`, `TodoMorphOverlay.qml`), and `pages/` (`pages/games/`: one file per game board), `settings/` (one file per Settings section), `island/` (the open island's pages carousel), `overlays/`, `components/` |
| `build.rs` · `build.ps1` · `build.bat` · `release.bat` | Native build (bridge, resources), Qt runtime deployment, release packaging |
| `setup/` | The single-file installer (`FluxIsland-Setup.exe`): the release zip built in, handed to the app's own `--install` |
| `tools/media/` | The README media: records a demo take with the app and renders the video, the README loop, the banner and the screenshots in headless Edge |
| `fonts/` · `third-party/` | Bundled fonts with their licenses · license notices for what ships in the release |
| `docs/` | The [documentation](docs/README.md), and the pictures and video in this README (`docs/screenshots/`, `docs/media/`) |

---

## Troubleshooting

| Problem | Try |
|---|---|
| The island shows as a black box | Settings → Advanced → Renderer → **Compatible**, then restart. |
| Starting Flux Island does nothing, or opens the old island | v1 is still running. Quit it from its tray icon and start Flux Island again. |
| App notifications don't appear | Allow notification access (see [above](#notifications-from-other-apps)), check that the app's own notifications are on in Windows, and that the app isn't muted and Do not disturb is off. |
| A line in the config file doesn't apply | The note on the island (and Settings → Advanced → Config file) names the line and what's wrong with it; `error.log` lists every one. |
| A hotkey doesn't work | Another app owns it. Settings → Shortcuts shows it in red; pick another combination. |
| AI says "not signed in" | Settings → AI chat → Sign in, or *Check now* after signing in. |
| Wallhaven NSFW shows nothing | Add the API key and allow NSFW in your Wallhaven account. |
| The build can't find Qt | Set `QT_DIR` and `MINGW_BIN` (see [Prerequisites](#prerequisites)). |
| Something else | Set `FLUX_DEBUG=1`, reproduce it, and look at `%APPDATA%\FluxIsland\error.log`. For UI problems, also set `FLUX_QML_LOG` to a file path to capture every QML message. |

---

## Where your data lives

`%APPDATA%\FluxIsland\` (up to 2.6, and in v1, `%APPDATA%\DynamicIsland\`: the first start of 2.7 moves it here):
- `fluxisland.conf`: the [config file](#config-file), the settings you can edit by hand.
- `settings.json`: all settings. API keys are DPAPI-encrypted.
- `todos.json`: your to-dos.
- `ai-chat.json`: the current AI conversation.
- `error.log`: errors, plus debug logs when `FLUX_DEBUG=1`.

Downloaded wallpapers go to your wallpaper folder (by default `Pictures\Wallpapers`).

---

## Contributing

Issues and pull requests are welcome. [docs/architecture.md](docs/architecture.md) and [docs/development.md](docs/development.md) are the place to start. Before opening a PR:
- Run `powershell -File build.ps1 check` (or `build.bat`) and make sure it builds cleanly, and `cargo test --bin FluxIsland` passes.
- Keep the island cheap when idle: it's an always-on overlay, so avoid effects that repaint every frame (endless animations, live blurs) unless something is actually moving.
- Say what you tested, and on which Windows version.

---

## Credits

- **Inter** by Rasmus Andersson, and **JetBrains Mono** (Nerd Font build) by JetBrains, both under the SIL Open Font License; see `fonts/`.
- Built on **[Qt 6](https://www.qt.io)** (LGPL v3) and the Rust crates listed in `Cargo.toml`; see [`third-party/NOTICES.md`](third-party/NOTICES.md).
- Wallpapers come from [Wallhaven](https://wallhaven.cc), [Konachan](https://konachan.net), [Lorem Picsum](https://picsum.photos) (Unsplash photos) and Bing. Each image belongs to its author; respect their licences.
- AI chat talks to Anthropic, Google and OpenAI through their official CLIs or APIs, with your own account.
- Weather from [Open-Meteo](https://open-meteo.com/) and lyrics from [LRCLIB](https://lrclib.net/), both free and open, used only when you turn them on.
- The island's shape language takes after the "Dynamic Island" on Apple's iPhone. Flux Island isn't affiliated with or endorsed by Apple.

---

## License

[MIT](LICENSE). The bundled fonts keep their SIL Open Font License, and Qt and the other bundled runtime libraries keep their own licenses; see [`third-party/NOTICES.md`](third-party/NOTICES.md).
