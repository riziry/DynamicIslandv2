import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Notifications. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    id: sec
    required property var win
    readonly property string sectionKey: "events"
    readonly property var s: win.s
    readonly property bool appsOn: s.EvApps !== false
    readonly property string access: s.notifyStatus || "checking"
    readonly property bool needsAccess: access === "denied" || access === "not allowed yet"
    visible: win.showSec("events", "notifications notes alerts events volume brightness charging charger battery low critical network wifi internet bluetooth display monitor microphone mic mute song track copied clipboard apps whatsapp discord do not disturb dnd mute muted message text privacy camera webcam dot how long duration seconds")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "Notifications"
        subtitle: "What the island tells you about, and for how long."
    }

    // ---- system notes, as a two-column grid of switches ----------------------------------------
    SettingCard {
        header: "WHEN THE PC CHANGES"
        GridLayout {
            Layout.fillWidth: true
            Layout.margins: 4
            columns: 2
            columnSpacing: 6
            rowSpacing: 4

            Repeater {
                model: [
                    { key: "EvVolume", glyph: "volume-3", title: "Volume", desc: "With a bar you can drag" },
                    { key: "EvBrightness", glyph: "sun", title: "Brightness", desc: "Laptop and some monitors" },
                    { key: "EvCharging", glyph: "bolt", title: "Charger", desc: "Plugged in or out" },
                    { key: "EvLowBattery", glyph: "battery", title: "Low battery", desc: "At the levels below" },
                    { key: "EvNetwork", glyph: "wifi", title: "Network", desc: "Connected or lost" },
                    { key: "EvBluetooth", glyph: "bluetooth", title: "Bluetooth", desc: "Devices connecting" },
                    { key: "EvDisplay", glyph: "monitor", title: "Displays", desc: "Screens added or removed" },
                    { key: "EvMic", glyph: "mic", title: "Microphone", desc: "Muted or unmuted" },
                    { key: "EvTrack", glyph: "music", title: "New song", desc: "Artwork, title and artist" },
                    { key: "EvClipboard", glyph: "copy", title: "Copied", desc: "When you copy something" }
                ]
                delegate: Rectangle {
                    id: tile
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    implicitHeight: 48
                    radius: 10
                    color: tileHover.hovered ? (Backend.theme.hover || "#222228") : "transparent"
                    readonly property bool on: s[modelData.key] !== false

                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 8
                        spacing: 10
                        FluentIcon {
                            glyph: modelData.glyph
                            iconSize: 15
                            iconColor: tile.on ? (Backend.theme.accent || "#0a84ff") : (Backend.theme.text3 || "#66f5f5f7")
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text {
                                text: modelData.title
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 13
                                font.weight: Font.Medium
                                color: Backend.theme.text || "#f5f5f7"
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Text {
                                text: modelData.desc
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 11
                                color: Backend.theme.text2 || "#99f5f5f7"
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                        ToggleSwitch {
                            checked: tile.on
                            onToggled: function(v) { win.setField(modelData.key, v) }
                        }
                    }
                    HoverHandler { id: tileHover }
                }
            }
        }
    }

    // ---- other apps ----------------------------------------------------------------------------
    SettingCard {
        header: "APPS"
        SettingRow {
            title: "Notifications from apps"
            desc: access === "active" ? "Messages from WhatsApp, Discord, your browser, mail…"
                : sec.needsAccess ? "Windows hasn't let the island read notifications yet."
                : "Checking whether Windows lets the island read notifications…"
            descError: sec.needsAccess && appsOn
            ToggleSwitch {
                checked: appsOn
                onToggled: function(v) { win.setField("EvApps", v) }
            }
        }
        SettingRow {
            level: 1
            visible: sec.needsAccess
            title: "Allow it in Windows"
            desc: "Settings → Privacy → Notifications: turn on access for apps."
            PillButton {
                primary: true
                text: "Open Windows settings"
                onClicked: Backend.dispatch("settings:openUrl", "ms-settings:privacy-notifications")
            }
        }
        SettingRow {
            level: 1
            available: appsOn
            title: "Do not disturb"
            desc: "Holds them back; you get a summary when you turn it off."
            ToggleSwitch {
                checked: s.DoNotDisturb || false
                onToggled: function(v) { win.setField("DoNotDisturb", v) }
            }
        }
        SettingRow {
            level: 1
            available: appsOn
            title: "Show the message"
            desc: "Off: only the app's name (handy while sharing your screen)."
            ToggleSwitch {
                checked: s.NotifyShowText !== false
                onToggled: function(v) { win.setField("NotifyShowText", v) }
            }
        }
        SettingRow {
            level: 1
            available: appsOn
            title: "Muted apps"
            desc: (s.recentNotifyApps || []).length > 0
                ? "Never shown. Type names separated by commas, or click an app below."
                : "Never shown. Type names separated by commas."
            SettingInput {
                value: s.notifyMutedCsv || ""
                placeholder: "e.g. Teams, Outlook"
                onCommitted: function(t) { Backend.dispatch("settings:setMutedCsv", t) }
            }
        }
        // one click mutes / unmutes an app that notified recently
        Flow {
            visible: (s.recentNotifyApps || []).length > 0
            enabled: appsOn
            opacity: appsOn ? 1 : 0.38
            Layout.fillWidth: true
            Layout.leftMargin: 34
            Layout.rightMargin: 12
            Layout.bottomMargin: 8
            spacing: 6
            Repeater {
                model: s.recentNotifyApps || []
                delegate: PillButton {
                    required property var modelData
                    text: modelData.name
                    glyph: modelData.muted ? "volume-x" : "bell"
                    danger: modelData.muted
                    pillHeight: 26
                    fontSize: 11
                    hPad: 10
                    onClicked: Backend.dispatch("settings:toggleMuteApp", modelData.name)
                }
            }
        }
    }

    // ---- camera & microphone -------------------------------------------------------------------
    SettingCard {
        header: "CAMERA & MICROPHONE"
        SettingRow {
            title: "Privacy dots"
            desc: "A green dot while an app uses the camera, an orange one while an app uses the microphone."
            ToggleSwitch {
                checked: s.PrivacyDots !== false
                onToggled: function(v) { win.setField("PrivacyDots", v) }
            }
        }
        SettingRow {
            title: "Say which app"
            desc: "A short note naming the app when it starts using them."
            ToggleSwitch {
                checked: s.EvPrivacy !== false
                onToggled: function(v) { win.setField("EvPrivacy", v) }
            }
        }
    }

    // ---- durations and battery levels ------------------------------------------------------------
    SettingCard {
        header: "HOW LONG NOTES STAY"
        SettingRow {
            title: "Volume & brightness"
            valueText: ((s.OsdMs || 1600) / 1000).toFixed(1) + " s"
            SliderBar {
                width: 170; from: 800; to: 5000; stepSize: 100
                value: s.OsdMs || 1600
                onMoved: function(v) { win.setField("OsdMs", Math.round(v)) }
            }
        }
        SettingRow {
            title: "New song"
            valueText: ((s.TrackMs || 3000) / 1000).toFixed(1) + " s"
            SliderBar {
                width: 170; from: 1500; to: 8000; stepSize: 100
                value: s.TrackMs || 3000
                onMoved: function(v) { win.setField("TrackMs", Math.round(v)) }
            }
        }
        SettingRow {
            title: "App notifications"
            valueText: ((s.AppNotifyMs || 5000) / 1000).toFixed(1) + " s"
            SliderBar {
                width: 170; from: 1500; to: 15000; stepSize: 500
                value: s.AppNotifyMs || 5000
                onMoved: function(v) { win.setField("AppNotifyMs", Math.round(v)) }
            }
        }
        SettingRow {
            title: "Everything else"
            desc: "Charger, network, Bluetooth, …"
            valueText: ((s.SystemMs || 3500) / 1000).toFixed(1) + " s"
            SliderBar {
                width: 170; from: 1500; to: 8000; stepSize: 100
                value: s.SystemMs || 3500
                onMoved: function(v) { win.setField("SystemMs", Math.round(v)) }
            }
        }
    }

    SettingCard {
        header: "BATTERY WARNINGS"
        SettingRow {
            available: s.EvLowBattery !== false
            title: "Low battery at"
            valueText: (s.LowBattery || 20) + "%"
            SliderBar {
                width: 170; from: 5; to: 50; stepSize: 1
                value: s.LowBattery || 20
                onMoved: function(v) { win.setField("LowBattery", Math.round(v)) }
            }
        }
        SettingRow {
            available: s.EvLowBattery !== false
            title: "Critical battery at"
            desc: "A second, more urgent warning."
            valueText: (s.CriticalBattery || 10) + "%"
            SliderBar {
                width: 170; from: 3; to: 30; stepSize: 1
                value: s.CriticalBattery || 10
                onMoved: function(v) { win.setField("CriticalBattery", Math.round(v)) }
            }
        }
    }
}
