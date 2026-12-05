import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Timer, To-do & Shelf. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    required property var win
    readonly property string sectionKey: "tools"
    readonly property var s: win.s
    readonly property bool moveMode: (s.ShelfDragMode || "copy") === "move"
    visible: win.showSec("tools", "timer presets minutes sound alarm ring focus pomodoro break long rounds next todo to-do list tasks shelf files drag copy move keep clipboard history copied passwords")
    Layout.fillWidth: true
    spacing: 14

    function mins(v) { return v + " min" }

    SettingsHeader {
        title: "Timer, To-do & Shelf"
        subtitle: "The tools on the island's pages."
    }

    SettingCard {
        header: "TIMER"
        SettingRow {
            title: "Quick buttons"
            desc: "Minutes for the buttons on the Timer page, separated by commas (up to six)."
            SettingInput {
                width: 180
                value: s.TimerPresets || "1, 5, 10, 15, 25, 45"
                placeholder: "1, 5, 10, 25"
                onCommitted: function(t) { win.setField("TimerPresets", t) }
            }
        }
        SettingRow {
            title: "Ring when time's up"
            ToggleSwitch {
                checked: s.TimerSound !== false
                onToggled: function(v) { win.setField("TimerSound", v) }
            }
        }
    }

    SettingCard {
        header: "FOCUS SESSIONS"
        Text {
            Layout.fillWidth: true
            Layout.leftMargin: 12
            Layout.rightMargin: 12
            Layout.topMargin: 4
            wrapMode: Text.WordWrap
            text: "Focus on the Timer page: work and short breaks take turns, with a long break after the last round."
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 12
            color: Backend.theme.text2 || "#99f5f5f7"
        }
        SettingRow {
            title: "Focus"
            NumberStepper {
                value: s.FocusMins || 25
                from: 1; to: 180
                format: mins
                onChanged: function(v) { win.setField("FocusMins", v) }
            }
        }
        SettingRow {
            title: "Short break"
            NumberStepper {
                value: s.BreakMins || 5
                from: 1; to: 60
                format: mins
                onChanged: function(v) { win.setField("BreakMins", v) }
            }
        }
        SettingRow {
            title: "Long break"
            desc: (s.LongBreakMins !== undefined ? s.LongBreakMins : 15) === 0 ? "None: the session ends after the last round." : ""
            NumberStepper {
                value: s.LongBreakMins !== undefined ? s.LongBreakMins : 15
                from: 0; to: 90
                format: function(v) { return v === 0 ? "None" : v + " min" }
                onChanged: function(v) { win.setField("LongBreakMins", v) }
            }
        }
        SettingRow {
            title: "Rounds"
            NumberStepper {
                value: s.FocusRounds || 4
                from: 1; to: 12
                onChanged: function(v) { win.setField("FocusRounds", v) }
            }
        }
        SettingRow {
            title: "Go on by itself"
            desc: s.FocusAutoNext !== false ? "Each part starts right after the one before."
                : "After each part the timer waits, paused, until you resume it."
            ToggleSwitch {
                checked: s.FocusAutoNext !== false
                onToggled: function(v) { win.setField("FocusAutoNext", v) }
            }
        }
    }

    SettingCard {
        header: "TO-DO"
        SettingRow {
            title: "Keep up to"
            desc: "A full list takes no new ones until you clear some."
            valueText: (s.TodoMax || 20) + " to-dos"
            SliderBar {
                width: 160; from: 5; to: 50; stepSize: 1
                value: s.TodoMax || 20
                onMoved: function(v) { win.setField("TodoMax", Math.round(v)) }
            }
        }
    }

    SettingCard {
        header: "SHELF"
        SettingRow {
            title: "Dragging a file out"
            desc: moveMode ? "Moves the file to where you drop it." : "Copies the file; the original stays where it was."
            SegmentedControl {
                model: ["Copy", "Move"]
                segWidth: 70
                currentIndex: moveMode ? 1 : 0
                onSelected: function(i) { win.setField("ShelfDragMode", i === 1 ? "move" : "copy") }
            }
        }
        SettingRow {
            title: "Keep it on the Shelf afterwards"
            desc: "Off: a file you drag out leaves the Shelf."
            ToggleSwitch {
                checked: s.ShelfKeepAfterDrag || false
                onToggled: function(v) { win.setField("ShelfKeepAfterDrag", v) }
            }
        }
        SettingRow {
            title: "Keep up to"
            valueText: (s.ShelfMax || 30) + " files"
            SliderBar {
                width: 160; from: 5; to: 60; stepSize: 1
                value: s.ShelfMax || 30
                onMoved: function(v) { win.setField("ShelfMax", Math.round(v)) }
            }
        }
        SettingRow {
            title: "Clipboard history"
            desc: "The Shelf's Clipboard tab remembers your last 40 copied texts, in memory only (never saved). Passwords stay hidden. Off forgets them."
            ToggleSwitch {
                checked: s.ClipHistory !== false
                onToggled: function(v) { win.setField("ClipHistory", v) }
            }
        }
    }
}
