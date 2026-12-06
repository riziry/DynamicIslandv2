# Command line

A running island takes commands from the command line. That's handy for scripts, AutoHotkey, Task Scheduler, a Stream Deck button, or a build that should tell you when it's done.

```bat
FluxIsland.exe --ipc <command> [arguments]
```

- The command goes to the island that's already running. If none is, nothing happens and the exit code is `1`; otherwise it's `0`.
- Each argument is one word of the command line: quote an argument that has spaces in it (`--ipc event "Build done" "2 minutes"`). Commands that take free text (`todo`, `launcher`, `ai send`, …) join the rest of the line, so they need no quotes.
- The commands are the same as in v1 and every version since. A script written for one of them only needs the new exe name: `FluxIsland.exe` instead of `DynamicIsland.exe` (renamed in 2.7).
- A program can also send a command itself: a `WM_COPYDATA` message with `dwData` = `0x4649` and the UTF-8 parts joined by U+001F, to the window of class `FluxIslandMsgHost`.
- Starting `FluxIsland.exe` while it's already running (without `--ipc`) opens the island.

---

- [Opening and closing](#opening-and-closing)
- [Launcher and wallpapers](#launcher-and-wallpapers)
- [Timer and Focus](#timer-and-focus)
- [To-do and Shelf](#to-do-and-shelf)
- [AI chat](#ai-chat)
- [Games](#games)
- [Settings and the config file](#settings-and-the-config-file)
- [Toggles](#toggles)
- [Showing something on the island](#showing-something-on-the-island)
- [Testing and screenshots](#testing-and-screenshots)
- [The app itself](#the-app-itself)
- [Other flags](#other-flags)
- [Examples](#examples)

Pages are named `home`, `media`, `ai`, `timer`, `todo`, `shelf`, `system` and `games`.

## Opening and closing

| Command | Does |
|---|---|
| `toggle` | Open the island, or close it if it's open |
| `expand [page]` | Open it (on `page`, else where it would open on a click), pinned: it stays open until you close it |
| `show [page]` | Open it as a hover would: it closes when the pointer leaves |
| `page <page>` | Open it on that page |
| `collapse` | Close it |
| `dismiss` | Take the event on screen away |

`expand todo` while the To-do list is popped out brings its window forward instead.

## Launcher and wallpapers

| Command | Does |
|---|---|
| `launcher [text]` | Open the launcher, with `text` already typed (`launcher /budget` searches files only) |
| `wallpaper [local\|online]` | Open the wallpaper picker, on that tab |
| `wallsearch <words>` | Open the online tab and search for `words` |
| `run <name>` | Run one of [your commands](config.md#your-own-commands) from the config file |

## Timer and Focus

| Command | Does |
|---|---|
| `timer <seconds>` | Start a countdown (`timer 300` = 5 minutes); it ends any Focus session |
| `timer toggle` | Pause or resume |
| `timer cancel` | Stop it |
| `timer focus` | Start a Focus session (lengths and rounds from Settings or the [config file](config.md#timer)) |
| `timer skip` | Focus session: go to the next phase now, quietly |
| `timer next` | Focus session: end this phase now, as if its time had run out (chime and note) |

## To-do and Shelf

| Command | Does |
|---|---|
| `todo <text>` | Add a to-do |
| `todotoggle <n>` | Tick to-do number `n` on or off (0 is the first) |
| `todoclear` | Remove the completed to-dos |
| `shelf <path> [path …]` | Put files or folders on the Shelf |
| `shelf clear` | Empty the Shelf |

## AI chat

| Command | Does |
|---|---|
| `ai` | Open the AI page |
| `ai new` | Start a new chat |
| `ai send <text>` | Open the AI page and send `text` |
| `ai attach <image> [image …]` | Attach images to the next message, and open the page |

## Games

| Command | Does |
|---|---|
| `game [blocks\|sudoku\|mines\|merge\|menu]` | Open the Games page, on that game |
| `gameact <action> [right]` | Run a game action as a click or key would: `blocks:drop`, `merge:move:1`, `mines:cell:40` (`right` = right-click), `sd:pad:5`, … |

## Settings and the config file

| Command | Does |
|---|---|
| `settings [section]` | Open Settings, on a section |
| `settings-search <words>` | Open Settings and search for `words` |
| `closesettings` | Close Settings |
| `setup [step]` | Open the setup wizard (on step 0–7) |
| `closesetup` | Close the wizard without marking setup as done |
| `set <key> <value>` | Change one setting: its [config file](config.md) name (`set island:scale 1.2`, `set appearance:style notch`) or its `settings.json` name (`set Scale 1.2`). It's saved and written into the config file. Lists can only be set in the file. An animation moment takes its whole line: `set animations:bump off`, `set animations:pages on, 0.8, , fade` (an empty line hands it back to its parent). |
| `theme <palette>` | Switch the palette (`tokyonight`, `nord`, `wallpaper`, `custom`, …) |
| `config` | Read the config file again now (it also reloads by itself when saved) |
| `config open` | Open the config file in your editor |

Settings sections: `general`, `look`, `size`, `visibility`, `mouse`, `events`, `pages`, `media`, `tools`, `ai`, `launcher`, `shortcuts`, `advanced`, `about`. Older and everyday names work too: `theme` and `appearance` open *look*, `notifications` opens *events*, `weather` and `home` open *pages*, `timer`, `todo` and `shelf` open *tools*, `hotkeys` opens *shortcuts*, `config` opens *advanced*. `about` also checks for updates.

## Toggles

| Command | Does |
|---|---|
| `caffeine [on\|off]` | Keep the PC awake (no argument: switch it) |
| `winkey <action>` | Run a Linux-style Win-key action: `terminal`, `files`, `browser`, `close` (the window in front), `launcher`, `desk<N>` (go to virtual desktop N), `move<N>` (move the window in front to desktop N) |

Do Not Disturb has no command of its own: use `set notifications:do_not_disturb true`.

## Showing something on the island

| Command | Does |
|---|---|
| `event [title] [subtitle]` | Show a note on the island, for as long as system events stay (Settings → Notifications). Quote a title or subtitle with spaces. |
| `welcome` | Show the welcome greeting |
| `party` | The easter egg |

## Testing and screenshots

| Command | Does |
|---|---|
| `simulate <kind>` | Show a sample event: `volume`, `brightness`, `charging`, `track`, `notify`, `urgent` (stays until clicked), `drop` |
| `fs on\|off` | Act as if a fullscreen app is up (`on`) or not (`off`); anything else goes back to detecting it |
| `minipeek [off]` | Make the mini tab peek for 4 seconds (`off` stops it) |
| `miniping` | Ping the mini tab in the accent color |
| `snap <folder> [name]` | Save every visible window as a cropped PNG with transparency (`<folder>\<name>-<window>.png`). Only when the app was started with `FLUX_DEBUG=1`. See [development.md](development.md#screenshots-and-the-video). |
| `record <folder> [seconds]` | Save the island window every frame for that long (10 s by default, at most 120) as `<folder>\frame-00001.png`, …, uncropped with transparency, plus `frames.txt` with each frame's time in ms. For video; `tools/media/` turns a recording into the README media. Only with `FLUX_DEBUG=1`. |

## The app itself

| Command | Does |
|---|---|
| `update` | Check GitHub for a newer version. A newer one gets a note on the island (once per version), Settings → About shows the result, and a failed check goes to `error.log`. |
| `update install` | Download the newer version, install it and restart |
| `quit` | Save and quit |

## Other flags

| Flag | Does |
|---|---|
| `--silent` | Start without the "Flux Island is on" note (start with Windows uses it) |
| `--install [--desktop \| --no-desktop] [--no-startup]` | The setup wizard's Install step without the wizard: copies the app to `%LOCALAPPDATA%\Programs\FluxIsland`, adds the Start menu and Apps & features entries, a desktop shortcut with `--desktop` (one that's already there stays unless `--no-desktop`), and points start-with-Windows at the installed copy unless `--no-startup`. An install from before 2.7 (`DynamicIsland`) is moved over: data folder, start-up entry, Apps & features entry, old folder removed. Exit code 0 on success. |
| `--uninstall` | Remove the installed app (asks whether to keep your data) |

The installer (`FluxIsland-Setup-v<version>.exe`) takes `--silent` too: it installs without questions or windows.

## Examples

A build that tells you when it's done (in a `.bat` file):

```bat
call build.bat
if %errorlevel%==0 (
    FluxIsland.exe --ipc event "Build finished" "All good"
) else (
    FluxIsland.exe --ipc event "Build failed" "See the console"
)
```

AutoHotkey v2: a Focus session on F9, and the launcher with a web search on Ctrl+F9:

```ahk
F9:: Run('FluxIsland.exe --ipc timer focus')
^F9:: Run('FluxIsland.exe --ipc launcher ?')
```

PowerShell: add every line of a text file as a to-do:

```powershell
Get-Content .\tasks.txt | ForEach-Object { & FluxIsland.exe --ipc todo $_ }
```

A scheduled task at 22:00 that dims things down for the night:

```bat
FluxIsland.exe --ipc set notifications:do_not_disturb true
FluxIsland.exe --ipc theme oled
```

`FluxIsland.exe` here is the installed copy (`%LOCALAPPDATA%\Programs\FluxIsland\FluxIsland.exe`); use the full path if that folder isn't on your `PATH`.
