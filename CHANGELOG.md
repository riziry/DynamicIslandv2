# Changelog

All notable changes to Dynamic Island v2 are listed here, newest first.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

Downloads for every version are on the [Releases page](https://github.com/riziry/DynamicIslandv2/releases). Installed copies update themselves from Settings → About.

## [2.3.5] - 2026-12-05

### Added

- **Focus mode on the Timer page.** A **Timer | Focus** switch at the top of the page. Focus runs focus and break rounds back to back: 25 min of focus, 5 min breaks, 4 rounds, then a 15 min long break. Change any of them with the − / + buttons or the scroll wheel, and set the long break to *off* to skip it.
  - The whole session is drawn to scale as a bar, which also shows where you are while it runs.
  - **Skip** jumps to the next phase; **End** stops the session.
  - At each change of phase you hear a soft chime and see a short note on the island ("Time for a break", "Back to focus · round 3 of 4"). A note also marks the end of the session.
  - Breaks show in green everywhere: the ring, the closed pill, the timer bubble and Home's Now card.
  - New setting: *Focus: start the next phase by itself* (Settings → Timer, To-do & Shelf). Turn it off to have each phase wait, paused, until you resume it.
- **Weather.** Type a city in Settings → Pages → Home weather, and choose °C or °F.
  - Home shows the temperature and conditions, today's high and low, and the chance of rain when it's 20% or more. Hover it to see the place and the "feels like" temperature.
  - Hovering the clock bubble shows the weather next to the date.
  - The data comes from [Open-Meteo](https://open-meteo.com/), with no account or key needed. Nothing is fetched until you set a city, and only the city's name and coordinates are sent. It refreshes every 20 minutes, and soon after the PC wakes from sleep.
- **Clipboard history in the Shelf.** The Shelf now has **Files | Clipboard** tabs. An empty Shelf opens on the Clipboard tab.
  - It keeps your last 40 text copies. Click one to copy it again and paste it wherever you like: the island closes so the app you were in has focus again.
  - Drag a copy out as a `.txt` file, or pin it to the Shelf. Use × to forget one, or Clear to forget all.
  - **Passwords** (copies a password manager marks as private) are kept but hidden behind dots. Press the eye to see one; they hide again when the island closes. The "Copied" notification shows *Password copied* instead of the text. A password copied again from the history stays marked private, so Windows' own clipboard history (Win+V) and other clipboard tools still skip it. Passwords are never written to disk.
  - The history is kept in memory only. Turn it off in Settings → Timer, To-do & Shelf; turning it off forgets everything in it.
- New icons for focus, weather, passwords and showing / hiding them.

### Changed

- **Bubbles in notch style.** In notch style the clock and timer bubbles are now small notches of their own, hanging from the top edge of the screen with the same curved shoulders as the island. They slide out from under it along the top, joined by a thin film that stretches and snaps, instead of floating beside it as circles.
- **Switching between pill and notch style is animated.** The island rises to the screen edge, squares off its top corners and grows its shoulders, and does the reverse on the way back, instead of jumping. Dropping to the mini tab over fullscreen apps uses the same motion.
- The paused countdown on the Timer page dims instead of blinking (no constant redrawing while it waits).
- The Timer page's heading is now the Timer | Focus switch; the "ends at" chip shows when the whole Focus session would end.
- Home's Now card names the Focus phase and round, with a target icon for focus and a cup for breaks.

### Fixed

- The "Ends at" time of a running timer no longer flickers between two minutes near a minute boundary.
- Music keeps the island while it plays, even with a timer running: the timer moves to its bubble on the left instead of taking over the pill.

## [2.1.0] - 2026-12-04

### Added

- **Clock bubble.** While music or a timer has the island, the clock moves into a round bubble on its right (hours over minutes). Hover it to see the date; click it to open Home. It's on by default (Settings → Behavior).
- **Timer bubble.** A timer running while music plays gets its own bubble on the island's left, with its ring and the time left. Hover it to see when it ends (or how much is left while paused); click it to open the Timer page.
- The bubbles split off the island and merge back like drops of liquid. Hovering one only widens it, without opening the island.

### Changed

- Music holds the island only while it plays. About two seconds after it stops, the island goes back to normal, or to a running timer (resume the music from Home).
- The combined music + timer pill is gone: the timer bubble replaces it.
- Timer digits roll in the direction the time moved: up when you add time (± buttons, scroll wheel, +1 min), down as it counts down.
- Smaller, tidier type in the bubbles: the minutes sit a step below the hour.

## [2.0.0] - 2026-12-04

The first release of v2: [Dynamic Island v1](https://github.com/riziry/DynamicIsland) (C# / WPF) rebuilt from scratch with a Rust core, a Qt 6 Quick (QML) interface drawn on the GPU, and a small C++ bridge. It keeps v1's features, settings, data folder and look. See [v2: a Rust rewrite](README.md#v2-a-rust-rewrite) in the README for the full picture.

### Added

- **Real audio visualizer.** The Media page's equalizer bars follow what is actually playing (a live spectrum of the system audio), and the page has a volume slider with mute.
- **Floating To-do.** Pop the list out of the island into its own always-on-top window. Push or fling it into a screen edge and it tucks into a slim tab that shows how many tasks are open.
- **Morphing transitions.** The To-do card leaves from and returns into the island's shape, and the Home clock shrinks into the closed pill as the island closes.
- **Single-file installer** (`DynamicIsland-Setup-v<version>.exe`) for your Windows user, with no admin rights, plus a portable zip. The installer updates an existing copy in place and keeps your settings.
- **Scripting:** `--install` sets the app up without the wizard, and new `--ipc` commands (`todotoggle`, `todoclear`, `closesettings`, `closesetup`, `game`, `gameact`).
- License and third-party notices (Qt, the bundled fonts, the MinGW runtime) in the download.

### Changed

- Updates now come from this repository's releases ([riziry/DynamicIslandv2](https://github.com/riziry/DynamicIslandv2/releases)). v1 won't offer v2 as an update.
- The download is self-contained (it includes the Qt 6 runtime) instead of a single `.exe` that relied on .NET Framework.

[2.3.5]: https://github.com/riziry/DynamicIslandv2/releases/tag/v2.3.5
[2.1.0]: https://github.com/riziry/DynamicIslandv2/releases/tag/v2.1.0
[2.0.0]: https://github.com/riziry/DynamicIslandv2/releases/tag/v2.0.0
