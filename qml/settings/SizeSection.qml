import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Size & position. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    required property var win
    readonly property string sectionKey: "size"
    readonly property var s: win.s
    readonly property int offX: s.OffsetX || 0
    readonly property int offY: s.OffsetY || 0
    visible: win.showSec("size", "size scale bigger smaller width wide compact default large position offset left right move top down center centre")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "Size & position"
        subtitle: "How big the island is and where it sits. Move a slider and watch the island."
    }

    SettingCard {
        header: "SIZE"
        SettingRow {
            title: "Size"
            desc: ["Smaller and slimmer.", "The usual size.", "Bigger and taller."][s.Size !== undefined ? s.Size : 1] || ""
            SegmentedControl {
                model: ["Compact", "Default", "Large"]
                segWidth: 82
                currentIndex: s.Size !== undefined ? s.Size : 1
                onSelected: function(i) { win.setField("Size", i) }
            }
        }
        SettingRow {
            title: "Zoom"
            desc: "Makes everything on the island bigger or smaller, open or closed."
            valueText: Math.round((s.Scale || 1.0) * 100) + "%"
            SliderBar {
                width: 180; from: 0.6; to: 1.6; stepSize: 0.05
                value: s.Scale || 1.0
                onMoved: function(v) { win.setField("Scale", v) }
            }
        }
        SettingRow {
            title: "Width when open"
            desc: "How wide the pages are."
            valueText: (s.ExpandedWidth || 420) + " px"
            SliderBar {
                width: 180; from: 380; to: 560; stepSize: 10
                value: s.ExpandedWidth || 420
                onMoved: function(v) { win.setField("ExpandedWidth", Math.round(v)) }
            }
        }
    }

    SettingCard {
        header: "POSITION"
        SettingRow {
            title: "Left / right"
            desc: "From the middle of the screen."
            valueText: offX === 0 ? "Middle" : (offX < 0 ? (-offX) + " px left" : offX + " px right")
            SliderBar {
                width: 180; from: -600; to: 600; stepSize: 2
                value: offX
                onMoved: function(v) { win.setField("OffsetX", Math.round(v)) }
            }
        }
        SettingRow {
            title: "From the top"
            desc: "Space between the island and the top of the screen."
            valueText: offY + " px"
            SliderBar {
                width: 180; from: 0; to: 80; stepSize: 1
                value: offY
                onMoved: function(v) { win.setField("OffsetY", Math.round(v)) }
            }
        }
        SettingRow {
            available: offX !== 0 || offY !== 0
            title: "Back to the middle"
            PillButton {
                glyph: "refresh"; text: "Reset position"
                onClicked: Backend.dispatch("settings:resetPos")
            }
        }
    }
}
