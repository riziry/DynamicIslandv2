import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Pages & Home. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    required property var win
    readonly property string sectionKey: "pages"
    readonly property var s: win.s
    readonly property var rows: s.pageRows || []
    readonly property int pickedTiles: (s.homeCatalog || []).filter(function(t) { return t.selected }).length
    visible: win.showSec("pages", "pages order hide show visible open opens first home last page shortcuts tiles buttons weather city temperature celsius fahrenheit forecast")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "Pages & Home"
        subtitle: "Which pages the island has and in what order, what it opens on, and what Home shows."
    }

    SettingCard {
        header: "WHEN THE ISLAND OPENS"
        SettingRow {
            title: "Open on"
            desc: [
                "What's going on: a running timer, the song that's playing; otherwise Home.",
                "Always Home.",
                "The page you had open last time."
            ][s.OpenTo || 0] || ""
            SegmentedControl {
                model: ["Smart", "Home", "Last page"]
                segWidth: 86
                currentIndex: s.OpenTo || 0
                onSelected: function(i) { win.setField("OpenTo", i) }
            }
        }
    }

    SettingCard {
        header: "PAGES"
        Text {
            Layout.fillWidth: true
            Layout.leftMargin: 12
            Layout.rightMargin: 12
            Layout.topMargin: 4
            wrapMode: Text.WordWrap
            text: "Switch a page off to leave it out. The arrows change the order you swipe through."
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 12
            color: Backend.theme.text2 || "#99f5f5f7"
        }
        Repeater {
            model: rows
            delegate: SettingRow {
                id: pageRow
                readonly property bool shown: modelData.visible !== false
                title: (index + 1) + ".  " + (modelData.label || "")
                desc: modelData.note || ""
                opacity: shown ? 1.0 : 0.55
                IconButton {
                    size: 26; glyph: "chevron-up"; iconSize: 11
                    enabled: index > 0
                    onClicked: Backend.dispatch("settings:movePage", { key: modelData.key, dir: -1 })
                }
                IconButton {
                    size: 26; glyph: "chevron-down"; iconSize: 11
                    enabled: index < rows.length - 1
                    onClicked: Backend.dispatch("settings:movePage", { key: modelData.key, dir: 1 })
                }
                Item {
                    width: 42; height: 24
                    anchors.verticalCenter: parent.verticalCenter
                    ToggleSwitch {
                        visible: modelData.canHide || false
                        checked: pageRow.shown
                        onToggled: Backend.dispatch("settings:togglePageVis", modelData.key)
                    }
                }
            }
        }
        SettingRow {
            title: "Start over"
            PillButton {
                glyph: "refresh"; text: "Default order, all on"
                onClicked: Backend.dispatch("settings:resetPages")
            }
        }
    }

    SettingCard {
        header: "HOME SHORTCUTS"
        Text {
            Layout.fillWidth: true
            Layout.leftMargin: 12
            Layout.rightMargin: 12
            Layout.topMargin: 4
            wrapMode: Text.WordWrap
            text: "Up to 5 buttons on Home (" + pickedTiles + " picked). They appear in the order you pick them; click one again to remove it. Commands from your config file (commands { … }) can be shortcuts too."
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 12
            color: Backend.theme.text2 || "#99f5f5f7"
        }
        Flow {
            Layout.fillWidth: true
            Layout.margins: 10
            spacing: 6
            Repeater {
                model: s.homeCatalog || []
                delegate: PillButton {
                    pillHeight: 30
                    glyph: modelData.glyph
                    text: modelData.selected ? (modelData.order + "  " + modelData.label) : modelData.label
                    selected: modelData.selected || false
                    enabled: (modelData.selected || false) || pickedTiles < 5
                    onClicked: Backend.dispatch("settings:toggleHomeTile", modelData.id)
                }
            }
        }
        SettingRow {
            title: "Start over"
            PillButton {
                glyph: "refresh"; text: "Default shortcuts"
                onClicked: Backend.dispatch("settings:resetHomeTiles")
            }
        }
    }

    SettingCard {
        header: "WEATHER ON HOME"
        SettingRow {
            title: "City"
            desc: s.weatherStatus || "Off: type a city to show the weather on Home."
            descError: (s.weatherStatus || "").indexOf("Couldn't") === 0
            SettingInput {
                width: 200
                value: s.WeatherCity || ""
                placeholder: "e.g. Jakarta, ID"
                onCommitted: function(t) { win.setField("WeatherCity", t.trim()) }
            }
        }
        SettingRow {
            level: 1
            available: (s.WeatherCity || "").trim().length > 0
            title: "Units"
            desc: "From Open-Meteo, every 20 minutes. Only the city is sent."
            SegmentedControl {
                model: ["°C", "°F"]
                segWidth: 48
                currentIndex: s.WeatherFahrenheit ? 1 : 0
                onSelected: function(i) { win.setField("WeatherFahrenheit", i === 1) }
            }
        }
    }
}
