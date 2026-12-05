import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → General. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    required property var win
    readonly property string sectionKey: "general"
    readonly property var s: win.s
    readonly property bool welcomeOn: s.Welcome !== false
    visible: win.showSec("general", "general name profile you greeting hello welcome start startup windows login sign in boot")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "General"
        subtitle: "Your name, starting with Windows, and the hello when the island starts."
    }

    SettingCard {
        header: "YOU"
        SettingRow {
            title: "Your name"
            desc: "Used in the greeting, on Home and by the AI chat."
            SettingInput {
                value: s.UserName || ""
                placeholder: "Your name"
                onCommitted: function(t) { win.setField("UserName", t.trim()) }
            }
        }
    }

    SettingCard {
        header: "STARTUP"
        SettingRow {
            title: "Start with Windows"
            desc: "The island opens by itself after you sign in."
            ToggleSwitch {
                checked: s.startup || false
                onToggled: function(v) { Backend.dispatch("settings:setStartup", v) }
            }
        }
        SettingRow {
            title: "Say hello"
            desc: "A short greeting on the island when it starts."
            ToggleSwitch {
                checked: welcomeOn
                onToggled: function(v) { win.setField("Welcome", v) }
            }
        }
        SettingRow {
            level: 1
            available: welcomeOn
            title: "When"
            desc: ["Every time the island starts.", "Only the first time after the PC is turned on or restarted."][s.WelcomeMode || 0] || ""
            SegmentedControl {
                model: ["Every start", "After PC start"]
                segWidth: 116
                currentIndex: s.WelcomeMode || 0
                onSelected: function(i) { win.setField("WelcomeMode", i) }
            }
        }
        SettingRow {
            level: 1
            available: welcomeOn
            title: "Greeting"
            desc: "Empty: “Good morning / afternoon / evening”. {name} is replaced by your name."
            SettingInput {
                value: s.GreetingText || ""
                placeholder: "Hi {name}!"
                onCommitted: function(t) { win.setField("GreetingText", t) }
            }
        }
        SettingRow {
            level: 1
            title: "Try it"
            PillButton {
                glyph: "play"
                text: "Show the greeting"
                onClicked: Backend.dispatch("settings:previewWelcome")
            }
        }
    }
}
