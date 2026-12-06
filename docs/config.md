# The config file

Everything the Settings window sets (and a little more) is also in a plain text file you can edit by hand, in the spirit of [Hyprland](https://wiki.hyprland.org/Configuring/)'s config:

```
%APPDATA%\FluxIsland\fluxisland.conf
```

Save the file and the island picks up the change right away, with no restart. The only exception is `appearance:renderer`, which waits for the next start.

- [Opening it](#opening-it)
- [How it works with the Settings window](#how-it-works-with-the-settings-window)
- [Syntax](#syntax)
- [Values](#values)
- [Variables](#variables)
- [Splitting it into several files](#splitting-it-into-several-files)
- [Colors](#colors)
- [Shortcuts](#shortcuts)
- [Your own commands](#your-own-commands)
- [Animations](#animations)
- [Mistakes](#mistakes)
- [From the command line](#from-the-command-line)
- [What isn't in the file](#what-isnt-in-the-file)
- [Examples](#examples)
- [Every key](#every-key)

---

## Opening it

- Settings → Advanced → Config file → **Edit**, or
- `FluxIsland.exe --ipc config open`, or
- open the path above in any editor.

The island opens it in the program Windows uses for `.conf` files, or in Notepad if there is none.

The first time the island starts, it writes the file from your current settings: every key, its value and a comment saying what it does. Nothing changes until you edit it.

## How it works with the Settings window

The two are kept in step, so use whichever you like.

- **Your edits win.** When the file is saved, its values are laid over the settings, as if you had set each one in the Settings window.
- **The Settings window writes back.** When you change something in Settings (or from the tray, or with `--ipc set`), the new value goes into the file on the line that set it, or into its section if no line did. Your comments and layout stay as they are.
- **Only what the app changed is written.** The island writes back only values it changed itself since it last read the file, so it never puts an old value over an edit of yours.
- **Delete a line** to hand that value back to the Settings window. The island keeps using the value it had, and stops writing it to the file until you set it again.

Behind the scenes, `settings.json` in the same folder still holds every setting, plus things the app tracks by itself (see [What isn't in the file](#what-isnt-in-the-file)). The config file is laid over it each time it loads.

## Syntax

```ini
# A comment: a # at the start of a line, or " # " after a value
island {                     # a section …
    scale = 1.2
    visibility = auto_hide
}

clock:seconds = true         # … or one key on its own line: section:key = value
```

- A **section** opens with `name {` and closes with `}` on a line of its own. Inside it, each line is `key = value`.
- A **single line** `section:key = value` does the same thing without the block.
- **Names** are case-insensitive: `Island:Scale` is `island:scale`.
- **Later lines win.** A key set twice takes the value from the line further down, or from a later `source`d file.
- **Comments** start with `#` at the start of a line, or with ` # ` (a space, `#`, a space) after a value. A `#` glued to text is part of the value, so colors like `#7aa2f7` need no quotes.

## Values

| Kind | Write | Notes |
|---|---|---|
| On / off | `true`, `false` | `yes` / `no`, `on` / `off` and `1` / `0` work too. |
| Whole number | `4`, `-12` | A decimal (`4.6`) is rounded. |
| Number | `1.2`, `0.5` | |
| Choice | `auto_hide`, `rounded` | One of the words listed for the key. Case doesn't matter, and `-` or a space can stand for `_` (`auto-hide`). The choice's number (0, 1, …) works too. |
| Text | `Alex` | The rest of the line, without spaces at its ends. |
| List | `home, media, timer` | Comma-separated. |

**Quotes** keep what plain text can't: spaces at the ends of a value, or a ` # ` inside it.

```ini
general:greeting = "  Hello, {name} # welcome  "
```

Inside quotes, `\"` is a quote and `\\` a backslash.

**Text over several lines** goes between two `"""` lines. Everything between them is kept exactly, `#` and `}` included (no comments and no variables inside):

```ini
ai {
    system_prompt = """
# Style
Answer briefly, in the user's language.
"""
}
```

## Variables

```ini
$accent = #7aa2f7
$font = JetBrains Mono

appearance {
    custom_accent = $accent
}
theme:accent = $accent
```

- `$name = value` defines a variable; `$name` in a value below it is replaced by that value.
- Names are letters, digits and `_`.
- Variables are shared between files: one defined before a `source` line can be used in the sourced file, and one defined in a sourced file can be used after the `source` line.
- A `$name` that isn't defined stays as it is (`$name`).
- When the Settings window changes a value that came from a variable, the line gets the new value in place of `$name`.

## Splitting it into several files

```ini
source = themes\night.conf
source = ~/island/hotkeys.conf
```

`source = path` reads another file at that spot, as if its lines were written there.

- The path is relative to the file the line is in; `~` is your user folder. `/` and `\` both work.
- It only works outside sections (a `source` inside `island { … }` isn't read).
- Files you source are watched too: saving one reloads the island.
- A file sourced twice, or a loop of files sourcing each other, is read once. Sources nest up to 8 deep.
- When the Settings window changes a key that a sourced file set, the new value goes into that file, on that line. Keys no file sets yet go into the main file.

This makes themes easy to swap: keep each in its own file, and change one `source` line.

## Colors

The `theme` section replaces single colors of whatever palette you use. Text, cards, hover states and the rest are worked out from the colors you set.

```ini
theme {
    accent = #f7768e
    island = rgba(1a1b26e6)
}
```

| Format | Example |
|---|---|
| `#rgb` | `#f76` |
| `#rrggbb` | `#f7768e` |
| `#aarrggbb` | `#e61a1b26` |
| `rgb(rrggbb)` | `rgb(f7768e)` |
| `rgba(rrggbbaa)` (Hyprland's order: alpha last) | `rgba(1a1b26e6)` |
| `0xaarrggbb` | `0xe61a1b26` |

Remove a line (or comment it out) to get the palette's own color back.

## Shortcuts

```ini
hotkeys {
    toggle = Ctrl+Alt+I
    launcher = Win+Space
    ai =                    # empty (or none): no shortcut
}
```

A combination is modifiers and one key joined by `+`:

- **Modifiers:** `Ctrl`, `Alt`, `Shift`, `Win`. At least one is needed.
- **Keys:** a letter or digit, `F1`–`F24`, `Space`, `Tab`, `Enter`, `Esc`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `Up`, `Down`, `Left`, `Right`, `` ` ``, `-`, `=`, `/`.

If another app already owns a combination, Windows won't give it to the island: Settings → Shortcuts shows it in red.

## Your own commands

Name the things you open all the time, and the island runs them from everywhere it runs its own actions:

```ini
commands {
    github     = https://github.com
    downloads  = C:\Users\alex\Downloads
    display    = ms-settings:display
    notes      = notepad.exe C:\notes.txt
    code       = "C:\Program Files\Microsoft VS Code\Code.exe" --new-window
    update-all = >winget upgrade --all
}

hotkeys {
    github = Ctrl+Alt+G
}

pages:home_tiles = search, timer, github, update-all
```

What a command runs is read the way the Run dialog (Win+R) reads it:

| Written as | Runs |
|---|---|
| `https://…`, `mailto:…`, `ms-settings:…`, `steam://…` | The link, in the app Windows has for it. |
| A file or folder that exists | Opens it, as a double-click in Explorer would. Spaces need no quotes. |
| `program arguments` | The program (found the way Win+R finds it: `notepad.exe`, `code`, a full path) with the arguments. Quote a path with spaces when arguments follow it. |
| `>command` | The command in a terminal window that stays open. |

Then use it by its name:

- **Launcher:** type the name. The exact name is the top result, above apps; `Enter` runs it.
- **Home:** add it to `pages:home_tiles`, or pick it in Settings → Pages & Home → Home shortcuts. Its tile shows a globe, a terminal, a folder or an app, from what it runs.
- **Shortcut:** give it a combination in `hotkeys`, under its name.
- **Command line:** `FluxIsland.exe --ipc run github`.

Names are letters, digits, `-` and `_`, and case doesn't matter. The island's own names (`toggle`, `launcher`, `search`, `timer` …) are taken. Commands live only in the file: delete a line and the command, its tile and its shortcut are gone on the next save.

## Animations

Every moment the island animates can be switched off or tuned on its own, the way Hyprland's `animations` work. Settings → Mouse & animation has a switch for the ones you notice most (the nudge when a note arrives, the shine, the tab over fullscreen apps …); the file gives each one a pace, a curve and a style too:

```ini
animations {
    # name = on|off, pace, curve, style
    bump   = off                      # no nudge when a notification arrives
    island = on, 1.2, snappy          # the island glides along your own curve, a little slower
    pages  = on, 0.8, , fade          # quicker page changes that cross-fade
    shake  = on, 1.0, default, 50%    # a gentler shake when a timer ends
}

curves {
    snappy = 0.05, 0.9, 0.1, 1.05
}
```

- **on | off** — whether it moves. Off, it simply changes at once (the fullscreen tab still lights up in the note's color, it just doesn't stretch).
- **pace** — how long it takes, times its usual length: `0.5` is twice as quick, `2` twice as long (0.1 to 5). The speed setting (`animation:speed`) still applies on top.
- **curve** — the shape of the motion: one of the [named curves](#animations-1) or one of your own from `curves`. `default` is the moment's own. The island and pages move on springs: give them a curve and they glide along it instead. A few moments (the bump, the bubbles, the pointer lift …) keep their own motion and take no curve.
- **style** — a word or a strength, depending on the moment: `slide | fade` for `pages` and `notifications`, `bouncy | smooth` for `island`, a percentage for `bump`, `ping`, `shake` and `confetti`.

**Leave a value out to inherit it.** The moments form a tree, and what a line doesn't say comes from the moment above it:

```
global ─┬─ island ─┬─ hover, bump, shine, morph, ping, shake, bubbles
        ├─ pages
        ├─ content ─┬─ cascade, text, pill, fly, notifications
        └─ effects ─┬─ confetti, charging, drop
```

So `island = on, 1.4` slows the island *and* everything under it that doesn't set its own pace, and `bump = , 0.6` changes only the bump's pace. A child's own `on` wins over its parent's, except under `global = off`, which turns everything off like `animation:speed = off`. Styles belong to one moment and aren't passed down.

Your own curves are cubic Béziers from (0, 0) to (1, 1), written `x1, y1, x2, y2` like CSS's `cubic-bezier()` and Hyprland's `bezier`: shape one at [cubic-bezier.com](https://cubic-bezier.com). The x values stay between 0 and 1; y values above 1 overshoot.

The Settings switches write the same lines (and keep a moment's pace, curve and style when they switch it), Settings → Mouse & animation → **Reset** empties them again, and `--ipc set animations:bump off` sets one from a script. Every moment and curve name is in the [reference](#animations-1) below.

## Mistakes

A mistake never stops the rest of the file. The line is skipped, everything else applies, and:

- a short note on the island names it, for example *Config file · line 12: unknown key `scal` in `island`*. Click the note to open the file;
- Settings → Advanced → Config file lists every one;
- `%APPDATA%\FluxIsland\error.log` has them all, with the file name for sourced files.

Fix the line and save: the note goes away once the file reads cleanly.

What the island tells you about:

| Message | Means |
|---|---|
| `unknown section \`x\`` | There is no section of that name (see [Every key](#every-key)). |
| `unknown key \`x\` in \`section\`` | That section has no such key. Often a typo. |
| `\`x\` isn't true or false` · `isn't a whole number` · `isn't a number` | The value doesn't fit the key. |
| `\`x\` isn't one of: a \| b \| c` | A choice that isn't in the list. |
| `\`x\` isn't a key combination (e.g. Ctrl+Alt+I)` | A shortcut the island can't read. |
| `\`x\` needs a section` | A key outside any section, without `section:` in front. |
| `section \`x\` is never closed with \`}\`` · `a \`}\` with no section to close` | Unbalanced braces. |
| `a \`"""\` text is never closed` | A multi-line text without its closing `"""`. |
| `can't find \`path\`` | A `source` file that doesn't exist. |
| `\`x\` can't be a command's name` · `\`x\` is taken by the island itself` | A command named with other characters, or with one of the island's own names. |
| `unknown hotkey action \`x\`` | A shortcut for something that's neither an island action nor one of your commands. |

## From the command line

```bat
FluxIsland.exe --ipc config               :: read the file again now
FluxIsland.exe --ipc config open          :: open it in your editor
FluxIsland.exe --ipc set island:scale 1.2 :: change one key (written into the file too)
FluxIsland.exe --ipc run github           :: run one of your commands
```

`--ipc set` takes a config file name (`section:key`) or a `settings.json` field name (`Scale`). Lists can only be set in the file. See [the command line reference](ipc.md).

The file reloads by itself within half a second of being saved, so `--ipc config` is only needed if you change it from somewhere the island can't see.

## What isn't in the file

- **API keys** (AI providers, Wallhaven). They stay encrypted for your Windows user (DPAPI) in `settings.json`; enter them in Settings.
- **What the app tracks by itself:** window positions (the floating To-do), launch counts, game scores, the Shelf's files, the last page you were on, when the welcome was last shown.

## Examples

A small file that only sets what you care about (delete everything else and the Settings window decides the rest):

```ini
general:name = Alex

island {
    size = large
    visibility = smart
}

appearance {
    style = notch
    palette = tokyonight
}

media:lyrics = true
weather:city = Jakarta
pages:hidden = games, system
```

Swappable themes:

```ini
# fluxisland.conf
source = themes\current.conf

# themes\current.conf  (copy night.conf or day.conf over it to switch)
appearance:palette = custom
$accent = #bb9af7
appearance:custom_accent = $accent
theme {
    accent = $accent
    island = rgba(16161ef0)
}
```

## Every key

The reference below is generated from the code (`src/config/schema.rs`), so it always matches the version it ships with. The defaults are what a fresh install starts with.

<!-- BEGIN GENERATED REFERENCE (src/config/docs.rs) -->
### `general`

Who you are and how the island greets you.

| Key | Values | Default | What it does |
|---|---|---|---|
| `name` | text | *(empty)* | Your name, for the greeting |
| `welcome` | `true` · `false` | `true` | Greet you when the island starts |
| `welcome_mode` | `every_start` · `once_per_boot` | `every_start` | When to greet: every_start \| once_per_boot (the first start after the PC starts) |
| `greeting` | text | *(empty)* | Custom greeting (empty = the usual one) |
| `search_engine` | text | `google` | Launcher web search: google \| bing \| duckduckgo |
| `auto_check_updates` | `true` · `false` | `true` | Look for new versions on GitHub |

### `island`

Where the island sits, how big it is and when it shows.

| Key | Values | Default | What it does |
|---|---|---|---|
| `size` | `compact` · `default` · `large` | `default` | Size preset: compact \| default \| large |
| `scale` | number | `1.0` | Extra scale on top of the preset (1.0 = as is) |
| `expanded_width` | whole number | `420` | Width of the open island, in px |
| `offset_x` | whole number | `0` | Move the island sideways, in px |
| `offset_y` | whole number | `0` | Move the island down, in px |
| `visibility` | `always` · `smart` · `auto_hide` | `smart` | always \| smart \| auto_hide |
| `show_when_idle` | `true` · `false` | `true` | Keep the island on screen when nothing is happening |
| `fullscreen_tab` | `true` · `false` | `true` | Over fullscreen apps: true = a small tab, false = hidden |
| `fullscreen_quiet` | `true` · `false` | `true` | Over fullscreen apps, song changes ping the tab instead of opening |
| `open_on_hover` | `true` · `false` | `true` | Rest the pointer on the island to open it (false: click to open) |
| `hover_delay` | whole number | `260` | Milliseconds to rest the pointer before it opens |
| `pause_on_hover` | `true` · `false` | `true` | Events stay while the pointer is over the island |
| `scroll_volume` | `true` · `false` | `true` | Mouse wheel over the island changes the volume |
| `reverse_swipe` | `true` · `false` | `false` | Flip which way a two-finger swipe turns the pages |
| `loop_pages` | `true` · `false` | `true` | Swiping past the last page goes back to the first |

### `appearance`

Shape, colors and type.

| Key | Values | Default | What it does |
|---|---|---|---|
| `palette` | text | `oled` | oled \| graphite \| tokyonight \| catppuccin \| nord \| gruvbox \| rosepine \| aurora \| sunset \| forest \| wallpaper \| custom |
| `custom_accent` | text | `#7aa2f7` | palette = custom: accent color |
| `custom_accent2` | text | `#bb9af7` | palette = custom: second accent (a different one = gradient) |
| `tint_hue` | number | `0.64` | palette = custom: background hue, 0..1 |
| `tint_strength` | number | `0.25` | palette = custom: background saturation, 0..1 |
| `depth` | number | `0.4` | palette = custom: background lightness, 0..1 |
| `style` | `pill` · `notch` | `pill` | pill \| notch |
| `corners` | `capsule` · `rounded` · `square` | `capsule` | capsule \| rounded \| square |
| `background` | `dark` · `card` · `accent` · `gradient` | `dark` | The island's background: dark \| card \| accent \| gradient |
| `border` | `none` · `subtle` · `accent` · `gradient` | `subtle` | none \| subtle \| accent \| gradient |
| `border_width` | number | `1.0` | Border thickness, in px (0.5 .. 3) |
| `shadows` | `true` · `false` | `true` | Soft shadows under the island and cards |
| `font` | `inter` · `segoe_ui` · `custom` · `jetbrains` | `jetbrains` | inter \| segoe_ui \| custom \| jetbrains |
| `font_custom` | text | *(empty)* | font = custom: the font family's name |
| `renderer` | `gpu` · `compatible` | `gpu` | gpu \| compatible (takes effect after a restart) |

### `animation`

Motion as a whole: the speed and the lengths everything is built from.

| Key | Values | Default | What it does |
|---|---|---|---|
| `speed` | `off` · `fast` · `normal` · `slow` · `custom` | `normal` | off \| fast \| normal \| slow \| custom |
| `custom_pace` | number | `1.0` | speed = custom: below 1.0 is faster, above is slower |
| `springy` | `true` · `false` | `true` | Soft overshoot when the island changes shape and things pop in (the `island` moment's usual style: bouncy \| smooth) |
| `content_motion` | `true` · `false` | `true` | Text rolls and beats cascade as content changes (the `content` moment in `animations`) |
| `page_transition` | `slide` · `fade` | `slide` | Going from page to page: slide (sideways) \| fade (in place) (the `pages` moment's usual style) |
| `fast_ms` | whole number | `140` | Length of quick changes (hover, highlights), ms at normal speed |
| `normal_ms` | whole number | `220` | Length of most changes (a panel showing, a value moving), ms |
| `slow_ms` | whole number | `340` | Length of bigger moves and layout changes, ms |
| `emphasis_ms` | whole number | `520` | Length of the big moments (the island, a page arriving), ms |

### `animations`

Each moment the island animates, on its own, like Hyprland: name = on|off, pace, curve, style. A value left out comes from the moment above it (global > island > bump …).

Nothing set at first: every moment plays as designed. Each line is `name = on|off, pace, curve, style`; see [Animations](#animations).

| Moment | Under | Curve | Style | What moves |
|---|---|---|---|---|
| `global` | — | yes | — | Everything. Off = no animation at all (like speed = off); its pace and curve pass down to the rest |
| `island` | `global` | yes | `bouncy` · `smooth` | The island changing shape: opening, closing, resizing for a note. Its usual curve is a spring; any other curve glides instead |
| `hover` | `island` | — | — | The pill growing a little under the pointer and dipping as you press it |
| `bump` | `island` | — | strength, `100%` | The nudge when a notification or event arrives (or the floating to-do lands back in the island) |
| `shine` | `island` | yes | — | Light running along the border as the island opens |
| `morph` | `island` | yes | — | Switching between pill and notch, and dropping to the tab over fullscreen apps |
| `ping` | `island` | yes | strength, `100%` | Over fullscreen apps, the tab stretching in a note's color instead of opening (off: it only lights up) |
| `shake` | `island` | yes | strength, `100%` | The shake when a countdown ends |
| `bubbles` | `island` | — | — | The clock and timer bubbles splitting off the pill and merging back |
| `pages` | `global` | yes | `slide` · `fade` | Going from page to page. Its usual curve is a spring; any other curve glides instead |
| `content` | `global` | yes | — | What's inside the island (animation:content_motion is its switch) |
| `cascade` | `content` | yes | — | A page's parts arriving one after another as it opens |
| `text` | `content` | yes | — | Digits and words rolling as they change, and the line being sung on the pill |
| `pill` | `content` | yes | — | The closed island's content gliding in from its ends when what it shows changes |
| `fly` | `content` | — | — | Home's clock shrinking into the closed pill's clock as the island closes |
| `notifications` | `content` | yes | `slide` · `fade` | A note's or event's content coming in, and its counter popping when another message stacks on it |
| `effects` | `global` | yes | — | Little extras |
| `confetti` | `effects` | — | strength, `100%` | Party confetti (a stronger style throws more) |
| `charging` | `effects` | yes | — | The battery filling up on the charging note, and the shine running through it |
| `drop` | `effects` | — | — | The marching outline and bobbing arrow while a file is dragged over the island |

Curves by name:

| Curve | Feel |
|---|---|
| `default` | the moment's own curve (or spring) |
| `linear` | the same speed all the way |
| `ease_in` | starts slowly |
| `ease_out` | ends slowly |
| `ease_in_out` | slow at both ends |
| `soft` | a long, soft landing |
| `sine` | gentle at both ends |
| `expo` | a quick start and a long tail |
| `overshoot` | goes a little past, then settles back |
| `bounce` | bounces as it lands |
| `elastic` | wobbles as it lands |

### `curves`

Your own easing curves for `animations`: name = x1, y1, x2, y2 (a cubic Bézier, like Hyprland's bezier or CSS cubic-bezier).

None at first: each line is `name = x1, y1, x2, y2`. See [Animations](#animations).

### `clock`

The clock on the idle island.

| Key | Values | Default | What it does |
|---|---|---|---|
| `enabled` | `true` · `false` | `true` | Show the clock on the idle island |
| `24h` | `true` · `false` | `true` | 24-hour clock |
| `seconds` | `true` · `false` | `false` | Show seconds |
| `date` | `true` · `false` | `true` | Show the date |
| `bubble` | `true` · `false` | `true` | While music or a timer has the island, keep the clock in a bubble beside it |

### `media`

Music on the island.

| Key | Values | Default | What it does |
|---|---|---|---|
| `bars` | `full` · `light` · `off` | `light` | Sound bars while music plays: full \| light \| off |
| `glow` | `true` · `false` | `false` | The island glows in the colors of the album art |
| `ambient` | `true` · `false` | `true` | Blurred artwork behind the Media page |
| `lyrics` | `true` · `false` | `false` | Synced lyrics from LRCLIB (sends title, artist, length) |
| `lyrics_on_pill` | `true` · `false` | `true` | Show the line being sung on the closed island |
| `pill_track_info` | `true` · `false` | `true` | Show the song and artist on the closed island while music plays (when no lyric line is there) |
| `lyrics_delay` | number | `0.0` | Seconds to shift every song's lyrics (+ = later), -5..5 |

### `events`

What the island tells you about (true = show it) and for how long.

| Key | Values | Default | What it does |
|---|---|---|---|
| `volume` | `true` · `false` | `true` | Volume changes |
| `brightness` | `true` · `false` | `true` | Brightness changes |
| `charging` | `true` · `false` | `true` | Charger plugged in / out |
| `low_battery` | `true` · `false` | `true` | Low battery |
| `network` | `true` · `false` | `true` | Network connected / lost |
| `bluetooth` | `true` · `false` | `true` | Bluetooth devices |
| `display` | `true` · `false` | `true` | Displays added / removed |
| `mic` | `true` · `false` | `true` | Microphone muted / unmuted |
| `track` | `true` · `false` | `true` | Song changes |
| `privacy` | `true` · `false` | `true` | A note when an app starts using the camera or microphone |
| `privacy_dots` | `true` · `false` | `true` | Green / orange dot while an app uses the camera / microphone |
| `clipboard` | `true` · `false` | `true` | Something was copied |
| `osd_ms` | whole number | `1600` | How long volume / brightness show, in ms |
| `system_ms` | whole number | `3500` | How long system events show, in ms |
| `track_ms` | whole number | `3000` | How long a new song shows, in ms |
| `low_battery_level` | whole number | `20` | Battery % that counts as low |
| `critical_battery_level` | whole number | `10` | Battery % that counts as critical |

### `notifications`

App notifications.

| Key | Values | Default | What it does |
|---|---|---|---|
| `enabled` | `true` · `false` | `true` | Show app notifications on the island |
| `do_not_disturb` | `true` · `false` | `false` | Do Not Disturb (Windows' own, too) |
| `show_text` | `true` · `false` | `true` | Show the message text |
| `duration_ms` | whole number | `5000` | How long a notification shows, in ms |
| `muted` | comma-separated list | *(empty)* | Apps whose notifications never show, comma-separated |

### `timer`

Timer page and Focus sessions.

| Key | Values | Default | What it does |
|---|---|---|---|
| `presets` | text | `1, 5, 10, 15, 25, 45` | Preset minutes on the Timer page, comma-separated |
| `sound` | `true` · `false` | `true` | Ring when a countdown ends |
| `bubble` | `true` · `false` | `true` | While music plays, a running timer sits in a bubble beside it (false: the timer takes the island) |
| `focus_mode` | `true` · `false` | `false` | The Timer page shows Focus sessions instead of a countdown |
| `focus_mins` | whole number | `25` | Focus length, minutes (1..180) |
| `break_mins` | whole number | `5` | Break length, minutes (1..60) |
| `long_break_mins` | whole number | `15` | Long break after the last round, minutes (0 = none) |
| `rounds` | whole number | `4` | Focus rounds per session (1..12) |
| `auto_next` | `true` · `false` | `true` | Start the next phase on its own |

### `weather`

Weather on Home (Open-Meteo; empty city = off, nothing is fetched).

| Key | Values | Default | What it does |
|---|---|---|---|
| `city` | text | *(empty)* | City name (empty = weather off) |
| `fahrenheit` | `true` · `false` | `false` | °F instead of °C |

### `pages`

Which pages the island has, in what order.

| Key | Values | Default | What it does |
|---|---|---|---|
| `open_on` | `smart` · `home` · `last_page` | `smart` | Page the island opens on: smart (what's going on) \| home \| last_page |
| `order` | comma-separated list | *(empty)* | Page order: home, media, ai, timer, todo, shelf, system, games |
| `hidden` | comma-separated list | *(empty)* | Pages to leave out |
| `home_tiles` | comma-separated list | *(empty)* | Shortcut tiles on Home: search, caffeine, walls, timer, settings, ai, todo, shelf, system, games, media, or one of your commands |

### `shelf`

Shelf page and clipboard history.

| Key | Values | Default | What it does |
|---|---|---|---|
| `max` | whole number | `30` | Most files the Shelf keeps |
| `drag_mode` | text | `copy` | Dragging a file out of the Shelf: copy \| move |
| `keep_after_drag` | `true` · `false` | `false` | Keep a file on the Shelf after dragging it out |
| `clip_history` | `true` · `false` | `true` | Remember copied text (in memory only) |

### `todo`

To-do page.

| Key | Values | Default | What it does |
|---|---|---|---|
| `max` | whole number | `20` | Most to-dos the list keeps |

### `ai`

AI chat.

| Key | Values | Default | What it does |
|---|---|---|---|
| `provider` | text | `claude` | claude \| gemini \| gpt |
| `method` | text | `auto` | auto \| key (API key) \| cli (the provider's command-line tool) |
| `effort` | text | `low` | low \| medium \| high |
| `system_prompt` | text | *(built-in text)* | What the assistant is told before every chat |

### `launcher`

The launcher (Alt+Space).

| Key | Values | Default | What it does |
|---|---|---|---|
| `files` | `true` · `false` | `true` | Find files and folders by name (an index of the folders below, kept on this PC) |
| `file_folders` | comma-separated list | *(empty)* | Folders to search (empty = Desktop, Documents, Downloads, Pictures, Music, Videos, OneDrive) |

### `wallpaper`

Wallpaper picker.

| Key | Values | Default | What it does |
|---|---|---|---|
| `dir` | text | *(empty)* | Folder of local wallpapers (empty = Pictures\Wallpapers, or Pictures) |
| `fit` | `fill` · `fit` · `center` · `span` | `fill` | fill \| fit \| center \| span |
| `online_provider` | text | `wallhaven` | wallhaven \| konachan \| picsum \| bing |
| `online_sort` | whole number | `0` | Sort order of the online provider (its index in the picker) |
| `min_resolution` | text | `1920x1080` | Wallhaven: smallest resolution, e.g. 1920x1080 |
| `categories` | text | `111` | Wallhaven: general / anime / people as three 0\|1 digits, e.g. 111 |
| `blur_nsfw` | `true` · `false` | `true` | Blur NSFW thumbnails |

### `winkeys`

Linux-style Win-key shortcuts.

| Key | Values | Default | What it does |
|---|---|---|---|
| `enabled` | `true` · `false` | `false` | Win+Enter terminal, Win+F files, Win+B browser, Win+Q close window |
| `terminal` | text | `wt.exe` | Command for Win+Enter |
| `files` | text | `explorer.exe` | Command for Win+F |
| `browser` | text | *(empty)* | Command for Win+B (empty = default browser) |
| `move_follow` | `true` · `false` | `true` | Moving a window to another desktop follows it |

### `commands`

Your own commands: name = what to run. Type the name in the launcher, pick it as a Home tile, give it a shortcut in `hotkeys` or run it with `--ipc run name`.

None at first: each line is `name = what to run`. See [Your own commands](#your-own-commands).

### `hotkeys`

Global shortcuts: action = keys (e.g. Ctrl+Alt+I). Empty = no shortcut. One of your commands can be an action too.

| Key | Default | Action |
|---|---|---|
| `toggle` | `Ctrl+Alt+I` | Open / close the island |
| `launcher` | `Alt+Space` | Launcher (search apps) |
| `ai` | `Ctrl+Alt+C` | AI chat |
| `todo` | `Ctrl+Alt+T` | To-do |
| `timer` | `Ctrl+Alt+Y` | Timer |
| `pauseTimer` | `Ctrl+Alt+P` | Pause / resume timer |
| `system` | `Ctrl+Alt+M` | System page |
| `shelf` | `Ctrl+Alt+H` | Shelf |
| `wallpaper` | `Ctrl+Alt+W` | Wallpaper picker |
| `dismiss` | `Ctrl+Alt+D` | Dismiss event |
| `settings` | `Ctrl+Alt+S` | Settings |

### `theme`

Override single colors of the palette (#rrggbb, rgb(rrggbb), rgba(rrggbbaa)).

| Key | Default | Color |
|---|---|---|
| `island` | *(the palette's)* | The island's background |
| `surface` | *(the palette's)* | Pages and cards |
| `raised` | *(the palette's)* | Raised cards and buttons |
| `hover` | *(the palette's)* | Hovered buttons |
| `text` | *(the palette's)* | Text |
| `accent` | *(the palette's)* | Accent |
| `accent2` | *(the palette's)* | Second accent (gradients) |
| `green` | *(the palette's)* | Good / on |
| `orange` | *(the palette's)* | Warning / microphone dot |
| `red` | *(the palette's)* | Errors / recording |
| `yellow` | *(the palette's)* | Highlights |

<!-- END GENERATED REFERENCE -->
