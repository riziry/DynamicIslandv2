# Changelog

All notable changes to Flux Island (called *Dynamic Island for Windows* up to 2.5.0) are listed here, newest first.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

Downloads for every version are on the [Releases page](https://github.com/riziry/FluxIsland/releases). Installed copies update themselves from Settings → About.

## [Unreleased]

### Added

- **Every animation on its own, like Hyprland.** The things the island animates that you notice (the nudge when a notification arrives, the shine as it opens, the tab stretching over fullscreen apps, page changes, rolling digits, the bubbles, confetti …) can each be switched off, and in the config file given their own pace, curve and style:
  ```ini
  animations {
      bump   = off                     # no nudge when a notification arrives
      island = on, 1.2, snappy         # glide along your own curve, a little slower
      pages  = on, 0.8, , fade         # quicker page changes that cross-fade
      shake  = on, 1.0, default, 50%   # a gentler shake when a timer ends
  }
  curves {
      snappy = 0.05, 0.9, 0.1, 1.05    # a cubic Bézier, like Hyprland's bezier
  }
  ```
  - **Settings → Mouse & animation** has switches for the ones you see most: *When a note arrives* (nudge the island, slide the note in, stretch the tab over fullscreen apps) and *What else moves* (shine, lift under the pointer, bubbles, rolling digits, pages building up, the timer's shake, little extras), with **Reset** and a button to the file for the rest.
  - **Twenty moments in a tree** (`global` › `island` › `bump` …): a value a line leaves out comes from the moment above it, so `island = on, 1.4` slows the island and everything under it.
  - **Curves:** eleven by name (`linear`, `ease_out`, `soft`, `overshoot`, `bounce`, `elastic` …) or your own Béziers. The island and pages normally move on springs; give them a curve and they glide along it instead.
  - From a script: `--ipc set animations:bump off`. The full list is in [the config file guide](docs/config.md#animations).
- **The song on the closed island.** While music has the island and no lyric line is showing, the song and its artist sit between the artwork and the bars instead of an empty middle. The pill widens a little to fit them, and cuts a long title short with "…". Settings → Media → *Song on the closed island*, or `media:pill_track_info`.
- **Bubbles can be switched off.** Settings → Visibility & clock → *Bubbles beside the pill* has a switch for each: the clock bubble (as before) and now the timer bubble. With the timer bubble off, a running timer takes the island from the music. In the config file: `clock:bubble`, `timer:bubble`.

### Changed

- **One set of curves.** Over a hundred animations that picked their own easing now take it from the same few named curves as the rest, so things that arrive, leave and move together ease the same way (nothing looks different by default).

### Fixed

- **The clock bubble going into the tab looked broken.** When the island tucked into the small tab (Smart or Auto-hide, or a fullscreen app), the bubble stayed full size and turned into a square block hanging off the thin tab, then vanished. It now shrinks with the pill and is drawn back into it as a drop. Coming back, the pill takes its shape first, then the bubble splits off.
- **Text cut short in wide fonts (JetBrains Mono, custom fonts):**
  - Home's greeting line cut the date mid-word when the weather sat beside it. It now uses a shorter date (*Sun, Dec 6*) when the long one doesn't fit, or only the greeting.
  - Choice buttons (Files / Clipboard on the Shelf, Timer / Focus, the choices in Settings) grow to fit their words instead of letting them spill out.
  - Home's shortcut labels (*Wallpapers*) step down a size instead of touching the tile's edges.
  - The closed island, notes and the lyric line now leave room for a wider font when they size themselves to their text.
- **Rolling digits and page cascades ran at the wrong speed.** They applied the speed setting twice: at *Slow* a digit rolled for 0.8 s instead of 0.6 s, at *Fast* it was cut to under half. They now follow the setting like everything else.
- Confetti ignored the speed setting and played even with animations off.
- The shine on the charging note looped for as long as the note showed; it now runs a few times and stops (nothing on the island loops endlessly).

## [2.7.0] - 2026-12-06

### Changed

- **Everything is called Flux Island now, files and folders too.** 2.6.0 renamed what you read; 2.7.0 renames the rest:

  |  | Up to 2.6.0 | From 2.7.0 |
  |---|---|---|
  | The app | `DynamicIsland.exe` | `FluxIsland.exe` |
  | Install folder | `%LOCALAPPDATA%\Programs\DynamicIsland` | `%LOCALAPPDATA%\Programs\FluxIsland` |
  | Settings, to-dos, chats | `%APPDATA%\DynamicIsland` | `%APPDATA%\FluxIsland` |
  | Config file | `dynamicisland.conf` | `fluxisland.conf` |
  | Downloads | `DynamicIsland-Setup-v….exe`, `DynamicIsland-v….zip` | `FluxIsland-Setup-v….exe`, `FluxIsland-v….zip` |

- **Coming from 2.6.0 or older? Run the new setup once.** The in-app update of those versions can't make this jump (it reports that the release zip has no `DynamicIsland.exe`). Download `FluxIsland-Setup-v2.7.0.exe` and run it. It closes the old island, then:
  - moves your settings, to-dos, chats and config file to `%APPDATA%\FluxIsland`. Paths saved inside (Shelf files, AI images) follow the move.
  - installs into the new folder, and removes the old install with its start-up and Apps & features entries.
  - keeps your desktop shortcut, pointed at the new app.
- Scripts and hotkey tools that run `DynamicIsland.exe --ipc …` need the new name, `FluxIsland.exe`. The commands themselves are unchanged.
- Started from the portable zip instead, Flux Island asks a running older island to quit, moves the data folder the same way, and takes over its start-with-Windows entry.
- **A new icon**: the Flux Island mark from the README and the video (a black pill with a violet-to-cyan rim, a pink square and a cyan dot), for the app, the tray, the installer and the shortcuts. The Settings window shows the same mark next to its name.
- The AI's default instructions now name Flux Island. If you never changed them, you get the new text. Instructions you wrote yourself stay as they are.
- Running the setup again no longer removes an existing desktop shortcut. To remove it from a script, use `--install --no-desktop`.
- For contributors: the debug switches are `FLUX_DEBUG`, `FLUX_QML_LOG`, `FLUX_DEV_QML` and so on (were `DI_*`), the bridge is `flux_qt_bridge.dll`, and QML images come from `image://flux/`.

### Fixed

- **Updating from inside the app could leave it unable to start.** The update replaced only the exe, not the UI that lives next to it (`di_qt_bridge.dll`) or the Qt runtime. So 2.5.0 and older, updated to 2.6.0 from Settings → About, didn't start again, without a word. Updates now replace the whole app folder, and put everything back if a file can't be replaced. If this happened to you, run the 2.7.0 setup.
- If the app's files come from different builds anyway, it now says so in a message, with a link to the setup, instead of not starting.

## [2.6.0] - 2026-12-06

### Added

- **A new README**, with a banner, a looping demo of the island, a 47-second promo video (`docs/media/flux-island-promo.mp4`, 1080p60) and sharper 2x screenshots, all rendered by the app itself from a demo profile.
- For contributors: `--ipc record <folder> [seconds]` saves the island window every frame (with `DI_DEBUG=1`), and `tools/media/` turns a scripted recording into the video, the README loop, the banner and the screenshots, using only Node and the Edge that comes with Windows. See [development.md](docs/development.md#screenshots-and-the-video).
- **Your own commands**, in the config file. Name a link, a folder, a settings page, a program with its arguments, or a terminal command, and run it from everywhere the island runs its own actions:
  ```ini
  commands {
      github     = https://github.com
      display    = ms-settings:display
      code       = "C:\Program Files\Microsoft VS Code\Code.exe" --new-window
      update-all = >winget upgrade --all
  }
  hotkeys:github = Ctrl+Alt+G
  pages:home_tiles = search, timer, github, update-all
  ```
  - **Launcher:** type the name; the exact name comes first, above apps, and Enter runs it.
  - **Home:** as a shortcut tile (config file, or Settings → Pages & Home → Home shortcuts), with a globe, terminal, folder or app icon from what it runs.
  - **Shortcut keys:** under its name in `hotkeys`.
  - **Command line:** `--ipc run <name>`.
  - Settings → Launcher & wallpapers lists them, with a button to edit the file. See [the config file guide](docs/config.md#your-own-commands).
- **Page transitions:** pages slide (as before) or cross-fade. Settings → Mouse & animation → Page transition, or `animation:page_transition = fade`.
- **Animation lengths in the config file:** `animation { fast_ms, normal_ms, slow_ms, emphasis_ms }` set the four lengths everything on the island is built from (the speed setting still scales them).

### Changed

- **New name: Flux Island.** The app was *Dynamic Island for Windows*; it's now **Flux Island** wherever you read its name: the tray, the window titles, Settings, the setup wizard, the installer, Apps & features, the Start menu shortcut and the exe's file properties. Your setup carries over:
  - The repository moved with the name, to [riziry/FluxIsland](https://github.com/riziry/FluxIsland). GitHub forwards the old address, so copies from before the rename still find new releases in Settings → About, and this version asks the new address directly.
  - Your settings, to-dos, chats and config file stay in `%APPDATA%\DynamicIsland`, and the app stays in `%LOCALAPPDATA%\Programs\DynamicIsland` as `DynamicIsland.exe`, so scripts, hotkey tools and `--ipc` keep working.
  - Installing replaces the old *Dynamic Island* Start menu and desktop shortcuts with *Flux Island* ones (and uninstalling removes either), so you don't end up with two.
  - Typing "dynamic island" in the launcher still finds Settings.
- **Consistent motion.** Every animation (the island, toasts, pages, Settings, the games) now uses the same small set of lengths and curves instead of each file picking its own, so things that appear together move together. The springy bounce is the same everywhere too, and with *Springy* off nothing overshoots.
- The Timer page's running countdown comes in the way other pages' content does, instead of appearing at once.
- **Faster start, less memory.** On a test PC the island is on screen 450 ms after launch instead of 670 ms, and uses about 35 MB less memory (208 MB instead of 243 MB, 6 s after start; under 210 MB once settled):
  - the wallpaper's accent color is worked out once per wallpaper and remembered, not at every start (100 ms saved);
  - the bundled fonts are loaded once, not again from each folder they're found in, and the italic files nobody uses aren't loaded at all.
- Dragging a slider in Settings (colors, depth, animation speed, how long things stay, battery levels, Shelf and to-do limits) no longer refreshes every page at each step and writes the settings file each time; it saves once, half a second after you let go.
- Demo mode (`DI_DEMO_MEDIA`, for screenshots): the equalizer bars follow a made-up beat instead of the PC's audio, so the demo song moves them and nothing you're playing shows up in a picture.

### Fixed

- **Animation speed and *Animations off* now apply to every animation.** Before, many (Settings, toasts, details inside pages, the games) kept their own fixed lengths, so they still moved with animations off.
- Config file: a quoted value keeps its backslashes, so `"C:\Program Files\App\app.exe"` reads as written (before, the backslashes were dropped). Two quoted parts on one line (`"C:\a b.exe" "D:\c d.txt"`) stay as written too.

## [2.5.0] - 2026-12-06

### Added

- **A config file you can edit by hand**, in the spirit of Hyprland's: `%APPDATA%\DynamicIsland\dynamicisland.conf`. Save it and the island picks up the change right away, no restart (only the renderer waits for one). Open it from Settings → Advanced → Config file → Edit, or `--ipc config open`.
  - The first start writes it from your current settings, with every key, its value and a comment saying what it does, so nothing changes until you edit it.
  - Sections (`island { scale = 1.2 }`) or single lines (`island:scale = 1.2`), `$variables`, `source = other.conf` to read another file (watched too, handy for themes you swap), and `"""` for texts over several lines (the AI system prompt reads as it is).
  - Choices are words, not numbers (`visibility = auto_hide`, `corners = rounded`), and `theme { accent = #7aa2f7 }` replaces single colors of any palette.
  - The Settings window, the tray and `--ipc set` write their changes into the file too, on the line that set it, keeping your comments. Only values the app itself changed are written, so your edits stay.
  - A line the island can't read is skipped, and a note on the island names it (click it to open the file); Settings → Advanced shows it too.
- **Files in the launcher.** Type a file or folder's name and it shows under the apps that match: every word you type, in any order, best match first (whole name, then its start, then a word in it), recent files a little higher. Enter opens it. Type `/` first to search only files (up to 20), with *Search in File Explorer* for words inside files.
  - The launcher keeps its own list of names in your Desktop, Documents, Downloads, Pictures, Music, Videos and OneDrive, or the folders you set in Settings → Launcher & wallpapers (config file: `launcher:file_folders`). It's built in the background at low priority shortly after the island starts, and again when you open the launcher if it's more than 10 minutes old. Hidden folders, folders starting with `.`, `node_modules`, Python and Unity caches, and build folders marked as caches (like Rust's `target`) are skipped.
  - Why not Windows' search index: on a real PC it knew 408 of the thousands of files in Documents, so it missed files you know are there.
  - Turn it off in Settings (or `launcher:files = false`): then nothing is listed or kept.
- **Timers from the launcher:** type a length and press Enter: `5 min`, `5m`, `1h30`, `1 h 30 min`, `90s`, `1.5 hours`, `5 min timer`, or in Indonesian `5 menit`, `1 jam 30 menit`, `30 detik`. Written like a time, it reads like one: `1:50` and `1.50 min` are 1 min 50 s, `1.30 jam` is 1 h 30 min (one digit after the dot, like `1.5 min`, or a comma, like `1,5 jam`, is still a decimal). The result spells out the length and says when it will end. Up to 10 hours, like the Timer page. (Before, only `timer 5` worked, in whole minutes.)
- `--ipc config` reloads the config file; `--ipc set` also takes its names (`set island:scale 1.2`, `set appearance:style notch`).
- **Documentation** in [`docs/`](docs/README.md): the config file in full, with every key, its values and its default ([config.md](docs/config.md), generated from the code so it always matches), every command line command with examples ([ipc.md](docs/ipc.md)), how the app is built inside ([architecture.md](docs/architecture.md)), and a guide for working on it ([development.md](docs/development.md)).

### Changed

- **Settings, reorganised to be easier to find your way in.**
  - Every setting is where you'd look for it: weather is under *Pages & Home*, lyrics, the sound bars, the glow and the album art under the new *Media*, the clock under *Visibility & clock*, the pointer and animation options under *Mouse & animation*, and the renderer, the config file and your data folder under the new *Advanced*.
  - Options that belong to another one sit indented under it, and fade out while it's off (the clock's 24-hour and seconds, the greeting's wording, the app notification options, …).
  - Choices explain themselves: the line under a choice says what the picked one does (Smart visibility, the island's background and border, where it opens, the wallpaper fit, …).
  - Appearance has a preview of the island, closed and open, that follows the theme, style, corners, background and border as you pick them.
  - Plainer words throughout, sliders show their value beside them, the window scrolls with a scroll bar, and a search that finds nothing says so.
  - New in Settings: the Focus session lengths and rounds, how long new songs and app notifications stay, and the commands for Win+F and Win+B.
  - The greeting's *Once per login* was really once per PC start; it's now called that.
- The code is reorganised for easier debugging: the files of several thousand lines are split by feature (the controller, its actions and events, AI, games, launcher, media, settings storage, the C++ bridge, and the Settings window, Games page and island window in QML). Each part of the island (toasts, the mini tab, media, lyrics, the timer, weather, battery, AI chat, the launcher, wallpapers, …) now also keeps its own state in its own file under `src/features/`, with its own tests, instead of everything living in one central controller. Nothing changes in how the island works.

### Fixed

- Opening a page from the launcher (a timer started there opens the Timer page) no longer leaves the page too low and cut off at the bottom, with the page dots out of sight. The open island kept the launcher's height for its pages when it had been on that page before.
- Opening a file, folder or link whose name has `&`, `^` or `%` in it works. They went through `cmd /c start`, which read `&` as "then run": a file called `a&b.txt` tried to run `b.txt`, and a typed address with `&` in it opened only up to there.
- The soft chime between Focus phases now plays. It never did: the path to its sound file was broken.
- `--ipc timer cancel` resets the timer the way the Cancel button does. It used to leave a paused timer's time on the Timer page.
- The thin highlight along the island's top no longer shows as a lone white line while the island opens or closes: it steps aside while the island changes size and comes back once it has settled.
- With a border on (Subtle, Accent or Gradient), the island's top edge no longer looks like an extra line laid on it, most visibly at the thickest border: the top of the border had bright knots at both ends where it joined the rest, and on a thick border the top highlight ran along it as a line of its own. The border is now one even line all round, and the highlight shows only on a thin border or none.
- The light sweep when the island opens crosses its top edge again, not just the corners and sides.

## [2.4.0] - 2026-12-05

### Added

- **Privacy dots.** A green dot on the island while an app uses the camera, and an orange one while an app uses the microphone, like a phone's status bar.
  - They show whatever the island is showing: beside the clock, the music or the timer, and beside the tab over fullscreen apps. The island grows a little to make room, so nothing moves under them. If you keep the island hidden while idle, it comes back as a small pill holding just the dots.
  - When an app starts using the camera or microphone, a short note names it ("Camera on · Used by Windows Camera").
  - Both are on by default. Turn them off in Settings → Notifications → Camera & microphone.
  - It watches the recording devices (an app capturing from a microphone) and Windows' camera activity reports (an app streaming from a camera), as they happen; an app shows after about two seconds of use, so a quick device check doesn't flash a dot. Nothing leaves your PC.
- **Lyrics on the Media page.** The new Lyrics button beside the equalizer turns lyrics on and off everywhere: on, the words scroll with the song on the Media page (the line being sung lights up, lines fade in and out at the edges) and show on the closed island; off, nothing is looked up or shown. Drag the words or use the wheel to read ahead or back; a moment after you stop, they follow the song again. Click a line to jump the song there. Songs with plain (untimed) lyrics show the words to scroll through, and instrumentals say so.
  - Lyrics come from [LRCLIB](https://lrclib.net/), free with no account. They are **off** until you turn them on (the button on the Media page, or Settings → Pages → Media lyrics: the same switch). Only the song's title, artist and length are sent.
  - Titles from video sites are cleaned up before the search ("(Official Video)", "[4K]", "| Visualizer", "(From … Movie)", "feat. …", "- Remastered 2011", "Artist - Topic"), and a video titled "Artist - Song" is looked up as that song by that artist.
  - Only lyrics of the song that's playing are used: each result's song name and artist are checked (LRCLIB's search also returns the artist's other songs). Timed lyrics of the same version (the same length) come first; when only another version is timed (YouTube Music often plays a video that runs longer than the album cut), its timing is used and can be nudged. The words show untimed only when no version has timing.
  - Each song is looked up once per session; skipping quickly past a song doesn't look it up at all.
- **Lyrics on the closed island.** With lyrics on, the line being sung also shows on the music pill while it plays, between the artwork and the bars. Each new line rolls up into place as the old one lifts away, and between lines (the intro, a solo) the pill shows the song's title, dimmed.
  - The pill widens once per song to fit its usual line, rather than changing width with every line. A line a little too long is drawn slightly smaller; a longer one glides once to show its end, finished before the next line, with its ends fading softly.
  - Over fullscreen apps the island stays a small tab, without lyrics.
  - On by default once lyrics are on; turn it off with *On the island* in Settings → Pages → Media lyrics.
- **Lyrics timing nudge.** With timed lyrics on screen, − / + beside the Lyrics button move this song's words earlier or later: a click is a quarter of a second, and holding keeps going, in whole seconds after a moment (for a video whose intro is longer than the timed version's). Click the number to put it back. Each song remembers its own.
- **Lyrics timing for every song** in Settings → Pages → Media lyrics (for example for Bluetooth headphones that lag), added to each song's own nudge.
- New camera and lyrics icons.

### Fixed

- The tab over fullscreen apps shows its handle again (the song's colour while music plays). It had been invisible: only a running timer's progress showed.
- **The song's position stays right with browsers.** Firefox (YouTube Music, for one) sometimes clears its timeline in the middle of a song for a minute or more, and re-sends an old position as if it were new. The island trusted both, so lyrics (and the seek bar) jumped back to the start or ran seconds late. It now keeps its own clock for the song: it ignores the blanks and the re-sent positions and follows the player's real moments (the song starting, a pause, a resume, a seek). Measured against YouTube Music's own clock, positions carried forward from those moments are within a few hundredths of a second.
- The island hears about a pause, a seek or the next song as it happens, instead of up to a second later.
- Caffeine stays on across restarts and updates (it used to switch off whenever the app restarted).
- Home: hovering the right edge of the weather made it flicker between the conditions and the place. With the weather on, the top row could also run past the island's edge, cutting off the temperature and the battery. The weather now keeps one size (high and low sit beside the temperature, the conditions and chance of rain under it), and the greeting shortens with "…" when space is short.
- Restarted in the middle of a song (an update, for example) while the player reports no timeline, the island carries on from where the song was when it quit, instead of starting the lyrics from the top. If it has nothing to go on, the lyrics view says it's waiting for the player's position (pausing and playing once gives it one).
- Media buttons pressed right after the player changed could be lost.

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

The first release of v2: [Dynamic Island v1](https://github.com/riziry/DynamicIsland) (C# / WPF) rebuilt from scratch with a Rust core, a Qt 6 Quick (QML) interface drawn on the GPU, and a small C++ bridge. It keeps v1's features, settings, data folder and look. See [From Dynamic Island v1 to Flux Island](README.md#from-dynamic-island-v1-to-flux-island) in the README for the full picture.

### Added

- **Real audio visualizer.** The Media page's equalizer bars follow what is actually playing (a live spectrum of the system audio), and the page has a volume slider with mute.
- **Floating To-do.** Pop the list out of the island into its own always-on-top window. Push or fling it into a screen edge and it tucks into a slim tab that shows how many tasks are open.
- **Morphing transitions.** The To-do card leaves from and returns into the island's shape, and the Home clock shrinks into the closed pill as the island closes.
- **Single-file installer** (`DynamicIsland-Setup-v<version>.exe`) for your Windows user, with no admin rights, plus a portable zip. The installer updates an existing copy in place and keeps your settings.
- **Scripting:** `--install` sets the app up without the wizard, and new `--ipc` commands (`todotoggle`, `todoclear`, `closesettings`, `closesetup`, `game`, `gameact`).
- License and third-party notices (Qt, the bundled fonts, the MinGW runtime) in the download.

### Changed

- Updates now come from this repository's releases ([riziry/FluxIsland](https://github.com/riziry/FluxIsland/releases)). v1 won't offer v2 as an update.
- The download is self-contained (it includes the Qt 6 runtime) instead of a single `.exe` that relied on .NET Framework.

---

## v1 (C# / WPF)

Dynamic Island v1 is the original app: native WPF, a single `.exe` that runs on the .NET Framework built into Windows. It lives in its own repository, [riziry/DynamicIsland](https://github.com/riziry/DynamicIsland), and is no longer developed; v2 replaces it and reads the same settings, to-dos and chats. Its releases are listed here for the full history.

### [1.2.0] - 2026-11-26

#### Added

- **Images in AI chat.** Attach photos to a message by dropping them on the open chat or pasting them from the clipboard; they show as thumbnails above the message box. Photos dropped on the open AI page become attachments instead of Shelf items.
- **Content motion.** Content glides out from the centre with the pill, and rows cascade in as the island opens. Toggle it with *Content motion* in Settings.
- **Blocks: swap with Next.** Trade the falling block for the next one, once per block (the Next preview dims once the swap is used).
- `--ipc show <page>` opens the island without taking keyboard focus (for screenshots while the PC is in use).

#### Changed

- Scrolling areas and panels lay out better on the pages.

### [1.1.0] - 2026-11-20

#### Added

- **Linux-style Win keys** (Settings → Shortcuts, off by default): Win+1…9 switch workspaces (virtual desktops, created on demand), Win+Shift+1…9 send the window there, Win+Enter opens a terminal, Win+F files, Win+B the browser, Win+Q closes the window, and Win+Space or Win+/ opens the launcher. The terminal, file manager and browser can be changed, and *Follow the moved window* switches along with it. Nothing in Windows is changed: turning it off gives the keys straight back.
- Search in Settings (Ctrl+F).
- An *Open on GitHub* card in Settings → About.
- A new app icon: a dark rounded tile with the island pill and a green "live" dot.

#### Changed

- The Settings window has a frosted-glass look: translucent tints over the acrylic backdrop.

#### Fixed

- Some app icons (Firefox's, for one) came out upside down.

### [1.0.1] - 2026-11-19

#### Added

- **Self-updater.** Settings → About shows the version and checks this app's GitHub releases; *Update* downloads the new version and restarts. A check also runs at start (it can be turned off), and a new version is announced on the island once.
- After an update, the island says *Updated to v…* (or that the update didn't apply).
- `--ipc update [check|install]` and `--ipc quit` for scripts.

### [1.0.0] - 2026-11-19

The first release.

- **On the closed island:** live activities (the playing song with artwork and an animated waveform, a running timer, or both), an idle clock and date, system events (volume and brightness with a draggable bar, charging and battery, Wi-Fi / Ethernet, Bluetooth, displays, microphone mute, clipboard copies, track changes), notifications from other apps (grouped per app, click to bring the app forward), Do not disturb with a summary afterwards, and smart visibility (a tiny tab over fullscreen video and games, or when a window sits under the island).
- **Pages:** Home, Media, AI chat (Claude, Gemini or GPT, through the official CLIs or an API key, with Markdown replies), Timer, To-do, Shelf, System, and Games (Blocks, Sudoku, Mines, Merge). Choose which pages show and in what order.
- **Launcher** (Alt+Space): apps, a calculator, websites, and web search with `?term`.
- **Wallpaper picker:** your local folder, plus Wallhaven, Konachan, Unsplash and Bing's images of the day, with Wallhaven filters and four fit modes.
- **Also:** Caffeine, a dozen themes (or one from your wallpaper, or your own colours), the bundled Inter and JetBrainsMono Nerd Font, spring animations with adjustable speed, global hotkeys, a setup wizard that can install the app for your user (Start menu, *Start with Windows*, Apps & features), an uninstaller, and a hidden easter egg in Settings.

[Unreleased]: https://github.com/riziry/FluxIsland/compare/v2.6.0...HEAD
[2.6.0]: https://github.com/riziry/FluxIsland/releases/tag/v2.6.0
[2.5.0]: https://github.com/riziry/FluxIsland/releases/tag/v2.5.0
[2.4.0]: https://github.com/riziry/FluxIsland/releases/tag/v2.4.0
[2.3.5]: https://github.com/riziry/FluxIsland/releases/tag/v2.3.5
[2.1.0]: https://github.com/riziry/FluxIsland/releases/tag/v2.1.0
[2.0.0]: https://github.com/riziry/FluxIsland/releases/tag/v2.0.0
[1.2.0]: https://github.com/riziry/DynamicIsland/releases/tag/v1.2.0
[1.1.0]: https://github.com/riziry/DynamicIsland/releases/tag/v1.1.0
[1.0.1]: https://github.com/riziry/DynamicIsland/releases/tag/v1.0.1
[1.0.0]: https://github.com/riziry/DynamicIsland/releases/tag/v1.0.0
