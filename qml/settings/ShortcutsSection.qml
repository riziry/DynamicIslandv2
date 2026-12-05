import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Shortcuts. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    required property var win
    readonly property string sectionKey: "shortcuts"
    readonly property var s: win.s
    readonly property bool winKeysOn: s.LinuxWinKeys || false
    visible: win.showSec("shortcuts", "shortcuts hotkeys keys keyboard combination ctrl alt win windows key linux workspaces desktops terminal files browser close")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "Shortcuts"
        subtitle: "Keys that work everywhere in Windows. Click one, then press the keys you want: Esc cancels, Backspace removes it."
    }

    SettingCard {
        header: "ISLAND SHORTCUTS"
        Repeater {
            model: s.hotkeyRows || []
            delegate: SettingRow {
                id: hkRow
                readonly property bool rec: win.recordingHotkeyId === modelData.id
                readonly property bool changed: (modelData.combo || "") !== (modelData.defaultCombo || "")
                title: modelData.label || ""
                desc: modelData.conflict ? "Another app already uses these keys: pick others."
                    : rec ? "Press the keys now…"
                    : changed ? "Default: " + ((modelData.defaultCombo || "").length > 0 ? modelData.defaultCombo : "none") : ""
                descError: modelData.conflict || false

                PillButton {
                    pillHeight: 28
                    primary: rec
                    danger: (modelData.conflict || false) && !rec
                    glyph: rec ? "keyboard" : ""
                    text: rec ? "Press keys…" : ((modelData.combo || "").length > 0 ? modelData.combo : "None")
                    onClicked: {
                        win.focusShell()
                        win.recordingHotkeyId = rec ? "" : modelData.id
                    }
                }
                IconButton {
                    size: 28; glyph: "refresh"; iconSize: 12
                    enabled: hkRow.changed
                    tooltipText: "Back to " + (modelData.defaultCombo || "none")
                    onClicked: Backend.dispatch("settings:resetHotkey", modelData.id)
                }
            }
        }
        SettingRow {
            title: "Start over"
            PillButton {
                glyph: "refresh"; text: "All back to default"
                onClicked: Backend.dispatch("settings:resetAllHotkeys")
            }
        }
    }

    SettingCard {
        header: "WINDOWS KEY, LINUX STYLE"
        SettingRow {
            title: "Linux-style Win shortcuts"
            desc: "Win+1…9 switch desktops, Win+Shift+1…9 send the window there, Win+Enter terminal, Win+F files, Win+B browser, Win+Q close the window."
            ToggleSwitch {
                checked: winKeysOn
                onToggled: function(v) { win.setField("LinuxWinKeys", v) }
            }
        }
        SettingRow {
            level: 1
            available: winKeysOn
            title: "Follow the window"
            desc: "After Win+Shift+number, go to that desktop too."
            ToggleSwitch {
                checked: s.WinMoveFollow !== false
                onToggled: function(v) { win.setField("WinMoveFollow", v) }
            }
        }
        SettingRow {
            level: 1
            available: winKeysOn
            title: "Terminal (Win+Enter)"
            SettingInput {
                width: 190
                value: s.WinTerminal || "wt.exe"
                placeholder: "wt.exe"
                onCommitted: function(t) { win.setField("WinTerminal", t.trim()) }
            }
        }
        SettingRow {
            level: 1
            available: winKeysOn
            title: "Files (Win+F)"
            SettingInput {
                width: 190
                value: s.WinFiles || "explorer.exe"
                placeholder: "explorer.exe"
                onCommitted: function(t) { win.setField("WinFiles", t.trim()) }
            }
        }
        SettingRow {
            level: 1
            available: winKeysOn
            title: "Browser (Win+B)"
            SettingInput {
                width: 190
                value: s.WinBrowser || ""
                placeholder: "Your default browser"
                onCommitted: function(t) { win.setField("WinBrowser", t.trim()) }
            }
        }
    }
}
