import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Mouse & animation. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    required property var win
    readonly property string sectionKey: "mouse"
    readonly property var s: win.s
    readonly property bool hoverOn: s.HoverExpand !== false
    readonly property int speed: s.AnimMode !== undefined ? s.AnimMode : 2
    visible: win.showSec("mouse", "mouse pointer cursor hover point open delay pause scroll wheel volume touchpad swipe reverse direction loop pages animation motion speed fast slow off springy bounce transition page slide fade length duration config try sample")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "Mouse & animation"
        subtitle: "How the island reacts to your pointer and touchpad, and how it moves."
    }

    SettingCard {
        header: "POINTER"
        SettingRow {
            title: "Open by pointing at it"
            desc: hoverOn ? "Rest the pointer on the island to open it." : "Off: click the island to open it."
            ToggleSwitch {
                checked: hoverOn
                onToggled: function(v) { win.setField("HoverExpand", v) }
            }
        }
        SettingRow {
            level: 1
            available: hoverOn
            title: "Wait before opening"
            desc: "Shorter opens sooner; longer avoids opening by accident."
            valueText: (s.HoverDelay || 260) + " ms"
            SliderBar {
                width: 160; from: 80; to: 900; stepSize: 20
                value: s.HoverDelay || 260
                onMoved: function(v) { win.setField("HoverDelay", Math.round(v)) }
            }
        }
        SettingRow {
            title: "Hold notes while pointed at"
            desc: "A note on the island stays as long as the pointer is on it."
            ToggleSwitch {
                checked: s.PauseOnHover !== false
                onToggled: function(v) { win.setField("PauseOnHover", v) }
            }
        }
        SettingRow {
            title: "Scroll to change the volume"
            desc: "Scroll over the closed island to turn the sound up or down."
            ToggleSwitch {
                checked: s.ScrollVolume !== false
                onToggled: function(v) { win.setField("ScrollVolume", v) }
            }
        }
    }

    SettingCard {
        header: "TOUCHPAD & PAGES"
        SettingRow {
            title: "Reverse swipe"
            desc: "Flips which way a two-finger swipe turns the pages."
            ToggleSwitch {
                checked: s.InvertSwipe || false
                onToggled: function(v) { win.setField("InvertSwipe", v) }
            }
        }
        SettingRow {
            title: "Loop pages"
            desc: "After the last page comes the first one again."
            ToggleSwitch {
                checked: s.LoopPages !== false
                onToggled: function(v) { win.setField("LoopPages", v) }
            }
        }
    }

    SettingCard {
        header: "ANIMATION"
        SettingRow {
            title: "Speed"
            desc: ["No animation: everything changes at once.", "Short, snappy animations.", "The usual pace.", "Longer, calmer animations.", "Your own pace, set below."][speed] || ""
            SegmentedControl {
                model: ["Off", "Fast", "Normal", "Slow", "Custom"]
                segWidth: 64
                currentIndex: speed
                onSelected: function(i) { win.setField("AnimMode", i) }
            }
        }
        SettingRow {
            level: 1
            visible: speed === 4
            title: "Custom pace"
            desc: "Below 1× is faster, above is slower."
            valueText: (s.AnimCustom || 1.0).toFixed(2) + "×"
            SliderBar {
                width: 160; from: 0.3; to: 2.0; stepSize: 0.05
                value: s.AnimCustom || 1.0
                onMoved: function(v) { win.setField("AnimCustom", v) }
            }
        }
        SettingRow {
            available: speed !== 0
            title: "Springy"
            desc: "A little bounce when the island changes shape and as things pop in."
            ToggleSwitch {
                checked: s.Springy !== false
                onToggled: function(v) { win.setField("Springy", v) }
            }
        }
        SettingRow {
            available: speed !== 0
            title: "Page transition"
            desc: (s.PageTransition || 0) === 1
                ? "Pages cross-fade in place."
                : "Pages glide in from the side you're going to."
            SegmentedControl {
                model: ["Slide", "Fade"]
                segWidth: 70
                currentIndex: s.PageTransition || 0
                onSelected: function(i) { win.setField("PageTransition", i) }
            }
        }
        SettingRow {
            available: speed !== 0
            title: "Lengths"
            desc: "How long quick, ordinary, big and showpiece moves take: the animation section of the config file."
            PillButton {
                glyph: "file"
                text: "Edit…"
                onClicked: Backend.dispatch("settings:openConfig")
            }
        }
        SettingRow {
            title: "Try it"
            desc: "Shows a sample note on the island."
            PillButton {
                glyph: "play"
                text: "Play a sample"
                onClicked: Backend.dispatch("settings:sampleEvent")
            }
        }
    }
}
