import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Mouse & animation. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    id: sec
    required property var win
    readonly property string sectionKey: "mouse"
    readonly property var s: win.s
    readonly property bool hoverOn: s.HoverExpand !== false
    readonly property int speed: s.AnimMode !== undefined ? s.AnimMode : 2
    // each animation moment as it plays now (src/motion.rs resolves the file's lines and parents)
    readonly property var moments: (Backend.theme.motion && Backend.theme.motion.moments) || ({})
    visible: win.showSec("mouse", "mouse pointer cursor hover point open delay pause scroll wheel volume touchpad swipe reverse direction loop pages animation animations motion speed fast slow off springy bounce transition page slide fade length duration config try sample moments what moves nudge bump blip blink bounce notification note arrive ping flash tab fullscreen shine shake lift bubbles rolling digits cascade confetti extras curve bezier hyprland pace")

    // One animation moment's switch. Off keeps its pace, curve and style in the config file.
    component MomentRow: SettingRow {
        id: mr
        required property string moment
        required property var moments
        required property bool animOn
        property string descOn: ""
        property string descOff: ""
        readonly property bool isOn: (moments[moment] || ({})).on !== false
        available: animOn
        desc: isOn || descOff.length === 0 ? descOn : descOff
        ToggleSwitch {
            checked: mr.isOn
            onToggled: function(v) { Backend.dispatch("settings:setMoment", { name: mr.moment, on: v }) }
        }
    }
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

    // Each moment on its own, like Hyprland's animations: the switches here, the pace, curve and
    // style of each in the config file's `animations` section.
    SettingCard {
        header: "WHEN A NOTE ARRIVES"
        MomentRow {
            moment: "bump"; moments: sec.moments; animOn: sec.speed !== 0
            title: "Nudge the island"
            descOn: "The island bounces a little as a notification or event comes in."
            descOff: "Off: the island changes without a bounce."
        }
        MomentRow {
            moment: "notifications"; moments: sec.moments; animOn: sec.speed !== 0
            title: "Slide the note in"
            descOn: "The note's icon and text glide into place."
            descOff: "Off: the note's content is simply there."
        }
        MomentRow {
            moment: "ping"; moments: sec.moments; animOn: sec.speed !== 0
            title: "Stretch the tab over fullscreen apps"
            descOn: "Over a game or video, the tab stretches in the note's color."
            descOff: "Off: over a game or video, the tab only lights up in the note's color."
        }
    }

    SettingCard {
        header: "WHAT ELSE MOVES"
        MomentRow {
            moment: "shine"; moments: sec.moments; animOn: sec.speed !== 0
            title: "Shine as it opens"
            descOn: "Light runs along the border when the island opens."
        }
        MomentRow {
            moment: "hover"; moments: sec.moments; animOn: sec.speed !== 0
            title: "Lift under the pointer"
            descOn: "The closed island grows a little as you point at it and dips as you click."
        }
        MomentRow {
            moment: "bubbles"; moments: sec.moments; animOn: sec.speed !== 0
            title: "Bubbles split off"
            descOn: "The clock and timer bubbles pull away from the pill like a drop of liquid. (To hide the bubbles themselves: Visibility & clock.)"
            descOff: "Off: the bubbles appear beside the pill at once. (To hide them: Visibility & clock.)"
        }
        MomentRow {
            moment: "text"; moments: sec.moments; animOn: sec.speed !== 0
            title: "Rolling digits"
            descOn: "Clocks, timers and lyrics roll as they change."
        }
        MomentRow {
            moment: "cascade"; moments: sec.moments; animOn: sec.speed !== 0
            title: "Pages build up"
            descOn: "A page's parts come in one after another as it opens."
        }
        MomentRow {
            moment: "shake"; moments: sec.moments; animOn: sec.speed !== 0
            title: "Shake when a timer ends"
            descOn: "The island shakes when a countdown runs out."
        }
        MomentRow {
            moment: "effects"; moments: sec.moments; animOn: sec.speed !== 0
            title: "Little extras"
            descOn: "Confetti, the shine on the charging battery, the outline while you drag a file over."
        }
        SettingRow {
            available: sec.speed !== 0
            title: "Pace, curves and more"
            desc: "Every moment can have its own pace, curve (your own Bézier too) and style, like Hyprland: the animations section of the config file."
            RowLayout {
                spacing: 8
                PillButton {
                    glyph: "refresh"
                    text: "Reset"
                    onClicked: Backend.dispatch("settings:resetMoments")
                }
                PillButton {
                    glyph: "file"
                    text: "Edit…"
                    onClicked: Backend.dispatch("settings:openConfig")
                }
            }
        }
    }
}
