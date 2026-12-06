import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Visibility & clock. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    required property var win
    readonly property string sectionKey: "visibility"
    readonly property var s: win.s
    readonly property int mode: s.Visibility !== undefined ? s.Visibility : 1
    readonly property bool fsTab: s.FullscreenNotch !== false
    readonly property bool clockOn: s.IdleClock !== false
    readonly property bool dateOn: s.IdleDate !== false
    visible: win.showSec("visibility", "visibility show hide hidden auto-hide autohide smart always tab idle nothing fullscreen video game quiet clock time 24 hour 24h seconds date bubble bubbles beside music timer countdown")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "Visibility & clock"
        subtitle: "When the island is on screen, and the clock it shows while nothing else is going on."
    }

    SettingCard {
        header: "ON SCREEN"
        SettingRow {
            title: "Show the island"
            desc: [
                "Always the full island.",
                "The full island, but it shrinks to a small tab while a window is under it, so it never covers anything.",
                "A small tab at the top that grows when something happens or you point at it."
            ][mode] || ""
            SegmentedControl {
                model: ["Always", "Smart", "Auto-hide"]
                segWidth: 82
                currentIndex: mode
                onSelected: function(i) { win.setField("Visibility", i) }
            }
        }
        SettingRow {
            title: "Show while idle"
            desc: s.ShowWhenIdle !== false
                ? "Stays on screen when nothing is happening."
                : "Disappears when nothing is happening (no music, timer or note), and comes back when something does."
            ToggleSwitch {
                checked: s.ShowWhenIdle !== false
                onToggled: function(v) { win.setField("ShowWhenIdle", v) }
            }
        }
    }

    SettingCard {
        header: "OVER FULLSCREEN APPS (VIDEOS, GAMES)"
        SettingRow {
            title: "The island becomes"
            desc: fsTab ? "A small tab at the top; point at it to open the island."
                : "Hidden until you leave fullscreen."
            SegmentedControl {
                model: ["A small tab", "Hidden"]
                segWidth: 96
                currentIndex: fsTab ? 0 : 1
                onSelected: function(i) { win.setField("FullscreenNotch", i === 0) }
            }
        }
        SettingRow {
            level: 1
            available: fsTab
            title: "Keep it quiet"
            desc: "A new song only makes the tab blink, instead of opening over your video or game."
            ToggleSwitch {
                checked: s.FullscreenQuiet !== false
                onToggled: function(v) { win.setField("FullscreenQuiet", v) }
            }
        }
    }

    SettingCard {
        header: "CLOCK WHILE IDLE"
        SettingRow {
            title: "Clock"
            desc: "The time on the island when nothing else is showing."
            ToggleSwitch {
                checked: clockOn
                onToggled: function(v) { win.setField("IdleClock", v) }
            }
        }
        SettingRow {
            level: 1
            available: clockOn
            title: "24-hour clock"
            desc: s.Clock24h !== false ? "16:30" : "4:30 PM"
            ToggleSwitch {
                checked: s.Clock24h !== false
                onToggled: function(v) { win.setField("Clock24h", v) }
            }
        }
        SettingRow {
            level: 1
            available: clockOn
            title: "Seconds"
            ToggleSwitch {
                checked: s.ClockSeconds || false
                onToggled: function(v) { win.setField("ClockSeconds", v) }
            }
        }
        SettingRow {
            title: "Date"
            desc: "The day and date beside the clock."
            ToggleSwitch {
                checked: dateOn
                onToggled: function(v) { win.setField("IdleDate", v) }
            }
        }
    }

    // The round bubbles that split off the pill while music or a timer has it. (How they move is
    // Mouse & animation → What moves → Bubbles.)
    SettingCard {
        header: "BUBBLES BESIDE THE PILL"
        SettingRow {
            available: clockOn || dateOn
            title: "Clock bubble"
            desc: s.ClockBubble !== false
                ? "While music or a timer has the island, the time sits in a small round bubble on its right. Point at it for the date; click it for Home."
                : "Off: while music or a timer has the island, the time isn't shown."
            ToggleSwitch {
                checked: s.ClockBubble !== false
                onToggled: function(v) { win.setField("ClockBubble", v) }
            }
        }
        SettingRow {
            title: "Timer bubble"
            desc: s.TimerBubble !== false
                ? "A timer running while music plays sits in a bubble on the left; the music keeps the island."
                : "Off: a running timer takes the island from the music (the song is still on the Media page)."
            ToggleSwitch {
                checked: s.TimerBubble !== false
                onToggled: function(v) { win.setField("TimerBubble", v) }
            }
        }
    }
}
