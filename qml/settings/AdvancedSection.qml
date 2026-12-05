import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Advanced. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    required property var win
    readonly property string sectionKey: "advanced"
    readonly property var s: win.s
    readonly property var problems: s.configProblems || []
    visible: win.showSec("advanced", "advanced renderer gpu compatible software black box restart config file conf dynamicisland.conf hyprland edit text data folder appdata setup wizard services audio media brightness bluetooth status")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "Advanced"
        subtitle: "Drawing, the config file, your data, and starting over."
    }

    SettingCard {
        header: "DRAWING"
        SettingRow {
            title: "Renderer"
            desc: [
                "Smoothest: draws with your graphics card.",
                "For PCs where the island shows as a black box. Uses more CPU."
            ][s.Renderer || 0] + " Takes effect after a restart."
            SegmentedControl {
                model: ["GPU", "Compatible"]
                segWidth: 92
                currentIndex: s.Renderer || 0
                onSelected: function(i) { win.setField("Renderer", i) }
            }
        }
        SettingRow {
            level: 1
            title: "Restart the island"
            PillButton {
                glyph: "refresh"
                text: "Restart now"
                onClicked: Backend.dispatch("settings:restart")
            }
        }
    }

    SettingCard {
        header: "CONFIG FILE"
        SettingRow {
            title: "dynamicisland.conf"
            desc: problems.length > 0
                ? "Skipped " + problems[0] + (problems.length > 1 ? " (and " + (problems.length - 1) + " more, see error.log)." : ".")
                : "Every setting as plain text, like Hyprland's config. Edit and save: the island picks it up right away, and changes made here are written into it."
            descError: problems.length > 0
            PillButton {
                glyph: "file"
                text: "Edit"
                onClicked: Backend.dispatch("settings:openConfig")
            }
        }
    }

    SettingCard {
        header: "YOUR DATA"
        SettingRow {
            title: "Data folder"
            desc: "Settings, to-dos, the AI chat and error.log."
            PillButton {
                glyph: "folder"
                text: "Open"
                onClicked: Backend.dispatch("settings:openDataDir")
            }
        }
        SettingRow {
            title: "Setup"
            desc: "Go through the first-start steps again."
            PillButton {
                text: "Run setup"
                onClicked: Backend.dispatch("wizard:open", 0)
            }
        }
    }

    SettingCard {
        header: "WHAT THE ISLAND CAN REACH"
        Flow {
            Layout.fillWidth: true
            Layout.margins: 10
            spacing: 6
            Repeater {
                model: [
                    { label: "Sound", on: s.audioAvailable },
                    { label: "Media players", on: s.mediaAvailable },
                    { label: "Brightness", on: s.brightnessAvailable },
                    { label: "Bluetooth", on: s.btAvailable }
                ]
                delegate: Rectangle {
                    height: 28
                    width: chipRow.implicitWidth + 22
                    radius: 14
                    color: modelData.on ? (Backend.theme.greenSoft || "#2630d158") : (Backend.theme.raised || "#17171b")
                    border.width: 1
                    border.color: Backend.theme.hairline || "#20ffffff"
                    Row {
                        id: chipRow
                        anchors.centerIn: parent
                        spacing: 7
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 7; height: 7; radius: 3.5
                            color: modelData.on ? (Backend.theme.green || "#30d158") : (Backend.theme.text3 || "#66f5f5f7")
                        }
                        Text {
                            text: modelData.label + (modelData.on ? "" : ": not found")
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 12
                            font.weight: Font.Medium
                            color: Backend.theme.text || "#f5f5f7"
                        }
                    }
                }
            }
        }
    }
}
