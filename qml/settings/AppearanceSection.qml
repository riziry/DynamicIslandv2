import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Appearance. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    id: sec
    required property var win
    readonly property string sectionKey: "look"
    readonly property var s: win.s
    readonly property string paletteKey: s.Palette || "oled"
    readonly property int outlineIx: s.Outline !== undefined ? s.Outline : 1
    // Font values are 0 Inter, 1 Segoe UI, 2 Custom, 3 JetBrains; shown with Custom last
    readonly property var fontOrder: [0, 1, 3, 2]
    readonly property int fontIx: s.Font !== undefined ? s.Font : 3
    visible: win.showSec("look", "appearance look theme palette color colour custom accent hue font typeface inter segoe jetbrains style notch pill shape capsule rounded square fill background border outline shadow preview")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "Appearance"
        subtitle: "Colors, shape and type. The preview and the island change as you pick."
    }

    IslandPreview { win: sec.win }

    // ---- theme ---------------------------------------------------------------------------------
    SettingCard {
        header: "THEME"
        Grid {
            id: themeGrid
            Layout.fillWidth: true
            Layout.margins: 6
            columns: 4
            spacing: 8
            readonly property real cellW: (width - spacing * (columns - 1)) / columns

            Repeater {
                model: Backend.theme.palettes || []
                delegate: Rectangle {
                    readonly property bool chosen: sec.paletteKey === modelData.key
                    width: themeGrid.cellW
                    height: 64
                    radius: 11
                    color: modelData.surface || "#141418"
                    border.width: chosen ? 2 : 1
                    border.color: chosen ? (Backend.theme.accent || "#0a84ff")
                        : (themeMa.containsMouse ? (Backend.theme.glassEdge || "#33ffffff") : (Backend.theme.hairline || "#20ffffff"))

                    // a tiny island in the palette's own colors
                    Rectangle {
                        x: 10; y: 11
                        width: 54; height: 16; radius: 8
                        color: modelData.island || "#000000"
                        border.width: 1; border.color: "#26ffffff"
                        Rectangle {
                            anchors.right: parent.right; anchors.rightMargin: 4
                            anchors.verticalCenter: parent.verticalCenter
                            width: 8; height: 8; radius: 4
                            color: modelData.accent || "#0a84ff"
                        }
                    }
                    Text {
                        x: 10
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 9
                        width: parent.width - 20
                        elide: Text.ElideRight
                        text: modelData.label || ""
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        color: modelData.text || "#f5f5f7"
                    }
                    Rectangle {
                        visible: parent.chosen
                        anchors.right: parent.right; anchors.top: parent.top
                        anchors.margins: 8
                        width: 18; height: 18; radius: 9
                        color: Backend.theme.accent || "#0a84ff"
                        FluentIcon {
                            anchors.centerIn: parent
                            glyph: "check"; iconSize: 11
                            iconColor: Backend.theme.onAccent || "#ffffff"
                        }
                    }
                    MouseArea {
                        id: themeMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: win.setField("Palette", modelData.key)
                    }
                }
            }
        }
        Text {
            Layout.fillWidth: true
            Layout.leftMargin: 10
            Layout.rightMargin: 10
            Layout.bottomMargin: 6
            wrapMode: Text.WordWrap
            text: sec.paletteKey === "wallpaper" ? "Wallpaper: colors picked from your desktop wallpaper, and they follow it when it changes."
                : sec.paletteKey === "custom" ? "Custom: your own colors, set just below."
                : "Pick a theme. Wallpaper takes its colors from your desktop picture; Custom lets you choose your own."
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 12
            color: Backend.theme.text2 || "#99f5f5f7"
        }
    }

    SettingCard {
        visible: sec.paletteKey === "custom"
        header: "CUSTOM COLORS"
        SettingRow {
            title: "Accent"
            desc: "Buttons, highlights and the active page."
            Rectangle {
                width: 22; height: 22; radius: 11
                anchors.verticalCenter: parent.verticalCenter
                color: s.CustomAccent || "#7aa2f7"
                border.width: 1; border.color: "#33ffffff"
            }
            SettingInput {
                width: 110; mono: true
                value: s.CustomAccent || "#7aa2f7"
                placeholder: "#rrggbb"
                onCommitted: function(t) { win.setField("CustomAccent", t.trim()) }
            }
        }
        SettingRow {
            title: "Second accent"
            desc: "Different from the accent: gradients go from one to the other."
            Rectangle {
                width: 22; height: 22; radius: 11
                anchors.verticalCenter: parent.verticalCenter
                color: s.CustomAccent2 || "#bb9af7"
                border.width: 1; border.color: "#33ffffff"
            }
            SettingInput {
                width: 110; mono: true
                value: s.CustomAccent2 || "#bb9af7"
                placeholder: "#rrggbb"
                onCommitted: function(t) { win.setField("CustomAccent2", t.trim()) }
            }
        }
        SettingRow {
            title: "Background hue"
            desc: "The tint of the island and the pages."
            Rectangle {
                width: 22; height: 22; radius: 11
                anchors.verticalCenter: parent.verticalCenter
                color: Qt.hsla(s.TintHue !== undefined ? s.TintHue : 0.64, 0.6, 0.5, 1)
                border.width: 1; border.color: "#33ffffff"
            }
            SliderBar {
                width: 170; from: 0; to: 1; stepSize: 0.01
                value: s.TintHue !== undefined ? s.TintHue : 0.64
                onMoved: function(v) { win.setField("TintHue", v) }
            }
        }
        SettingRow {
            title: "Tint strength"
            desc: "0% is plain grey."
            valueText: Math.round((s.TintStrength !== undefined ? s.TintStrength : 0.25) * 100) + "%"
            SliderBar {
                width: 170; from: 0; to: 1; stepSize: 0.01
                value: s.TintStrength !== undefined ? s.TintStrength : 0.25
                onMoved: function(v) { win.setField("TintStrength", v) }
            }
        }
        SettingRow {
            title: "Brightness"
            desc: "How light the backgrounds are."
            valueText: Math.round((s.Depth !== undefined ? s.Depth : 0.4) * 100) + "%"
            SliderBar {
                width: 170; from: 0; to: 1; stepSize: 0.01
                value: s.Depth !== undefined ? s.Depth : 0.4
                onMoved: function(v) { win.setField("Depth", v) }
            }
        }
        SettingRow {
            title: "Start over"
            PillButton {
                glyph: "refresh"; text: "Reset custom colors"
                onClicked: Backend.dispatch("settings:resetCustomTheme")
            }
        }
    }

    // ---- the island's look ---------------------------------------------------------------------
    SettingCard {
        header: "ISLAND"
        SettingRow {
            title: "Style"
            desc: ["Floats just below the top of the screen.", "Hangs from the top edge with curved shoulders, like a camera notch."][s.Style || 0] || ""
            SegmentedControl {
                model: ["Pill", "Notch"]
                segWidth: 78
                currentIndex: s.Style || 0
                onSelected: function(i) { win.setField("Style", i) }
            }
        }
        SettingRow {
            title: "Corners"
            desc: ["Fully round ends.", "Softly rounded corners.", "Nearly square corners."][s.Shape || 0] || ""
            SegmentedControl {
                model: ["Capsule", "Rounded", "Square"]
                segWidth: 76
                currentIndex: s.Shape || 0
                onSelected: function(i) { win.setField("Shape", i) }
            }
        }
        SettingRow {
            title: "Background"
            desc: ["The theme's darkest color, like a phone's island.", "The theme's card color, a little lighter.", "Dark, tinted with the accent.", "Tinted from the accent to the second accent."][s.Tint || 0] || ""
            SegmentedControl {
                model: ["Dark", "Card", "Accent", "Gradient"]
                segWidth: 70
                currentIndex: s.Tint || 0
                onSelected: function(i) { win.setField("Tint", i) }
            }
        }
        SettingRow {
            title: "Border"
            desc: ["No border.", "A faint light edge.", "An edge in the accent color.", "An edge from the accent to the second accent."][sec.outlineIx] || ""
            SegmentedControl {
                model: ["None", "Subtle", "Accent", "Gradient"]
                segWidth: 70
                currentIndex: sec.outlineIx
                onSelected: function(i) { win.setField("Outline", i) }
            }
        }
        SettingRow {
            level: 1
            visible: sec.outlineIx !== 0
            title: "Border width"
            valueText: (s.OutlineWidth !== undefined ? s.OutlineWidth : 1.0).toFixed(2).replace(/\.?0+$/, "") + " px"
            SliderBar {
                width: 160; from: 0.5; to: 3.0; stepSize: 0.25
                value: s.OutlineWidth !== undefined ? s.OutlineWidth : 1.0
                onMoved: function(v) { win.setField("OutlineWidth", v) }
            }
        }
        SettingRow {
            title: "Shadow"
            desc: "A soft shadow under the open island."
            ToggleSwitch {
                checked: s.Shadows !== false
                onToggled: function(v) { win.setField("Shadows", v) }
            }
        }
    }

    // ---- text ----------------------------------------------------------------------------------
    SettingCard {
        header: "TEXT"
        SettingRow {
            title: "Font"
            desc: sec.fontIx === 2 ? "Any font installed on this PC: type its name below." : "Inter and JetBrains Mono come with the app."
            SegmentedControl {
                model: ["Inter", "Segoe UI", "JetBrains", "Custom"]
                segWidth: 74
                currentIndex: sec.fontOrder.indexOf(sec.fontIx)
                onSelected: function(i) { win.setField("Font", sec.fontOrder[i]) }
            }
        }
        SettingRow {
            level: 1
            visible: sec.fontIx === 2
            title: "Font name"
            desc: "As Windows lists it, e.g. Cascadia Code."
            SettingInput {
                value: s.FontCustom || ""
                placeholder: "Font name"
                onCommitted: function(t) { win.setField("FontCustom", t.trim()) }
            }
        }
    }
}
