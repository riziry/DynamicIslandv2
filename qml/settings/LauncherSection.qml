import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Launcher & wallpapers. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    id: sec
    required property var win
    readonly property string sectionKey: "launcher"
    readonly property var s: win.s
    // the launcher's own shortcut, as the user set it
    readonly property string launcherKeys: {
        var rows = s.hotkeyRows || []
        for (var i = 0; i < rows.length; ++i) if (rows[i].id === "launcher") return rows[i].combo || ""
        return ""
    }
    readonly property string pbits: s.wallhavenPurityBitsResolved || "100"
    visible: win.showSec("launcher", "launcher search apps find open calculator web google duckduckgo bing index ranking commands command custom run script terminal file files folder folders documents downloads wallpaper wallpapers background folder fit fill span online wallhaven nsfw sfw sketchy api key")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "Launcher & wallpapers"
        subtitle: "The search box for apps and files" + (sec.launcherKeys.length > 0 ? " (" + sec.launcherKeys + ")" : "") + ", and the wallpaper picker."
    }

    SettingCard {
        header: "LAUNCHER"
        SettingRow {
            title: "Search the web with"
            desc: "Type ? and your words in the launcher, e.g. ?weather tomorrow."
            SegmentedControl {
                model: ["Google", "DuckDuckGo", "Bing"]
                segWidth: 88
                currentIndex: Math.max(0, ["google", "duckduckgo", "bing"].indexOf(s.SearchEngine || "google"))
                onSelected: function(i) { win.setField("SearchEngine", ["google", "duckduckgo", "bing"][i]) }
            }
        }
        SettingRow {
            title: "Files and folders"
            desc: s.FileSearch === false
                ? "Off: the launcher finds apps only."
                : s.fileIndexBusy
                    ? "Looking through your folders…"
                    : (s.fileIndexCount >= 0
                        ? Number(s.fileIndexCount).toLocaleString(Qt.locale(), "f", 0) + " files and folders, found by name. Type / first to search only them."
                        : "Found by name. Type / first to search only them.")
            ToggleSwitch {
                checked: s.FileSearch !== false
                onToggled: function(v) { win.setField("FileSearch", v) }
            }
        }
        SettingRow {
            level: 1
            available: s.FileSearch !== false
            title: "Folders to search"
            desc: "Separate them with commas. Empty: your Desktop, Documents, Downloads, Pictures, Music, Videos and OneDrive."
            SettingInput {
                width: 220
                value: (s.FileSearchFolders || []).join(", ")
                placeholder: "Your usual folders"
                onCommitted: function(t) { win.setField("FileSearchFolders", t.trim()) }
            }
        }
        SettingRow {
            title: "Your commands"
            desc: (s.userCommands || []).length > 0
                ? (s.userCommands || []).join(", ") + ". Type a name to run it; they can be Home shortcuts and have shortcut keys too."
                : "Name links, folders, programs or terminal commands in the config file (commands { … }), then type the name here."
            PillButton {
                glyph: "file"
                text: "Edit…"
                onClicked: Backend.dispatch("settings:openConfig")
            }
        }
        SettingRow {
            title: "Apps"
            desc: (s.appsIndexedCount || 0) + " apps found. Apps you open often come first."
            PillButton {
                glyph: "refresh"
                text: "Look again"
                onClicked: Backend.dispatch("settings:reindexApps")
            }
            PillButton {
                text: "Forget what I open"
                onClicked: Backend.dispatch("settings:resetLaunchCounts")
            }
        }
    }

    SettingCard {
        header: "YOUR WALLPAPERS"
        SettingRow {
            title: "Folder"
            desc: s.WallpaperDir || "Not set"
            PillButton {
                glyph: "folder"
                text: "Choose…"
                onClicked: Backend.dispatch("wall:browseFolder")
            }
        }
        SettingRow {
            title: "Fit"
            desc: [
                "Covers the whole screen; the edges may be cut off.",
                "Shows the whole picture; bars may show beside it.",
                "At its own size, in the middle of the screen.",
                "One picture across all your screens."
            ][s.WallpaperFit || 0] || ""
            SegmentedControl {
                model: ["Fill", "Fit", "Center", "Span"]
                segWidth: 62
                currentIndex: s.WallpaperFit || 0
                onSelected: function(i) { win.setField("WallpaperFit", i) }
            }
        }
    }

    SettingCard {
        header: "ONLINE (WALLHAVEN)"
        SettingRow {
            title: "Show"
            desc: ["100", "110", "111", "001"].indexOf(sec.pbits) >= 0
                ? ["Safe for work only.", "Safe and sketchy pictures.", "Everything, NSFW included (needs an API key).", "Only NSFW (needs an API key)."][["100", "110", "111", "001"].indexOf(sec.pbits)]
                : "Set in the picker: " + ["SFW", "Sketchy", "NSFW"].filter(function(n, i) { return sec.pbits.charAt(i) === "1" }).join(" + ")
            SegmentedControl {
                model: ["Safe", "+ Sketchy", "All", "NSFW only"]
                segWidth: 76
                currentIndex: ["100", "110", "111", "001"].indexOf(sec.pbits)
                onSelected: function(i) { win.setField("WallhavenPurity", i) }
            }
        }
        SettingRow {
            title: "Blur NSFW previews"
            desc: "They sharpen when you point at one."
            ToggleSwitch {
                checked: s.WallhavenBlurNsfw !== false
                onToggled: function(v) { win.setField("WallhavenBlurNsfw", v) }
            }
        }
        SettingRow {
            title: "API key"
            desc: "Optional; needed for NSFW. From your Wallhaven account settings. Stored encrypted on this PC."
            SettingInput {
                width: 200; mono: true; password: true; clearOnCommit: true
                placeholder: (s.hasWallhavenKey || false) ? "•••••••• saved" : "Paste a key…"
                onCommitted: function(t) { win.setField("WallhavenKeyPlain", t.trim()) }
            }
        }
    }
}
