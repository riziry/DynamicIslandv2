import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Appearance: the island as it looks with these settings, closed and open, on a strip
// standing in for the top of the screen. Drawn with the island's own IslandShape, so fill, border
// and their colors come straight from the theme; size, shape and style follow the same rules as
// the island (src/controller/island.rs: corner radius, shoulders).
Rectangle {
    id: prev
    required property var win
    readonly property var s: win.s
    readonly property int shapeIx: s.Shape || 0
    readonly property bool notch: (s.Style || 0) === 1
    readonly property int sizeIx: s.Size !== undefined ? s.Size : 1
    // pill height and idle width per size preset
    readonly property real ph: [30, 34, 40][sizeIx] || 34
    readonly property real idleW: [112, 128, 150][sizeIx] || 128
    readonly property real openW: 260
    readonly property real openH: 132

    function closedCorner(h) { return shapeIx === 1 ? Math.min(h * 0.5, 12) : (shapeIx === 2 ? Math.min(h * 0.5, 8) : h * 0.5) }
    readonly property real openCorner: shapeIx === 1 ? 22 : (shapeIx === 2 ? 12 : 32)

    Layout.fillWidth: true
    implicitHeight: 196
    radius: 14
    clip: true
    color: Backend.theme.glassCard || Backend.theme.raised || "#17171b"
    border.width: 1
    border.color: Backend.theme.glassEdge || Backend.theme.hairline || "#18ffffff"

    // the screen: a soft wallpaper-ish gradient in the theme's colors, with the screen's top edge
    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: parent.radius - 1
        gradient: Gradient {
            GradientStop { position: 0.0; color: Qt.darker(Backend.theme.raised || "#222228", 1.15) }
            GradientStop { position: 1.0; color: Backend.theme.surface || "#0b0b0d" }
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 18
        anchors.rightMargin: 18
        spacing: 18

        // ---- closed --------------------------------------------------------------------------
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            IslandShape {
                id: closedShape
                anchors.horizontalCenter: parent.horizontalCenter
                y: prev.notch ? 0 : 14
                bodyW: prev.idleW
                bodyH: prev.ph
                cornerR: prev.closedCorner(prev.ph)
                earS: prev.notch ? Math.min(prev.ph * 0.45, 10) : 0
                attached: prev.notch
                showFill: true
                showOutline: true
                Behavior on att { NumberAnimation { duration: Motion.ms(320); easing.type: Easing.InOutCubic } }

                Behavior on y { NumberAnimation { duration: Motion.ms(260); easing.type: Easing.OutCubic } }
                Behavior on bodyW { NumberAnimation { duration: Motion.ms(260); easing.type: Easing.OutCubic } }
                Behavior on bodyH { NumberAnimation { duration: Motion.ms(260); easing.type: Easing.OutCubic } }
                Behavior on cornerR { NumberAnimation { duration: Motion.ms(260); easing.type: Easing.OutCubic } }

                Text {
                    anchors.centerIn: parent
                    text: (prev.s.Clock24h !== false) ? "16:30" : "4:30 PM"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: Math.round(prev.ph * 0.4)
                    font.weight: Font.DemiBold
                    font.features: { "tnum": 1 }
                    color: Backend.theme.text || "#f5f5f7"
                }
            }

            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 14
                text: "Closed"
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 11
                font.weight: Font.DemiBold
                color: Backend.theme.text3 || "#66f5f5f7"
            }
        }

        // ---- open ----------------------------------------------------------------------------
        Item {
            Layout.preferredWidth: prev.openW + 20
            Layout.fillHeight: true

            IslandShape {
                id: openShape
                anchors.horizontalCenter: parent.horizontalCenter
                y: prev.notch ? 0 : 14
                bodyW: prev.openW
                bodyH: prev.openH
                cornerR: prev.openCorner
                earS: prev.notch ? 10 : 0
                attached: prev.notch
                showFill: true
                showOutline: true
                Behavior on att { NumberAnimation { duration: Motion.ms(320); easing.type: Easing.InOutCubic } }

                Behavior on y { NumberAnimation { duration: Motion.ms(260); easing.type: Easing.OutCubic } }
                Behavior on cornerR { NumberAnimation { duration: Motion.ms(260); easing.type: Easing.OutCubic } }

                // a sketch of Home: greeting, the clock, a card and the page dots
                Column {
                    x: openShape.earS + 18
                    y: 14
                    width: prev.openW - 36
                    spacing: 6

                    Text {
                        text: "Good afternoon" + ((prev.s.UserName || "").length > 0 ? ", " + prev.s.UserName : "")
                        width: parent.width
                        elide: Text.ElideRight
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }
                    Text {
                        text: (prev.s.Clock24h !== false) ? "16:30" : "4:30"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 26
                        font.weight: Font.Light
                        font.features: { "tnum": 1 }
                        color: Backend.theme.text || "#f5f5f7"
                    }
                    Rectangle {
                        width: parent.width
                        height: 30
                        radius: Math.min(10, prev.openCorner * 0.45)
                        color: Backend.theme.glassCard || Backend.theme.raised || "#17171b"
                        Rectangle {
                            x: 7; anchors.verticalCenter: parent.verticalCenter
                            width: 18; height: 18; radius: 5
                            color: Backend.theme.accentSoft || "#300a84ff"
                            Rectangle {
                                anchors.centerIn: parent
                                width: 6; height: 6; radius: 3
                                color: Backend.theme.accent || "#0a84ff"
                            }
                        }
                        Rectangle {
                            x: 33; anchors.verticalCenter: parent.verticalCenter
                            width: parent.width * 0.42; height: 6; radius: 3
                            color: Backend.theme.hairline || "#20ffffff"
                        }
                    }
                }

                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 10
                    spacing: 5
                    Repeater {
                        model: 4
                        Rectangle {
                            width: index === 0 ? 16 : 5
                            height: 5
                            radius: 2.5
                            color: index === 0 ? (Backend.theme.accent || "#0a84ff") : (Backend.theme.text3 || "#66f5f5f7")
                        }
                    }
                }
            }

            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 14
                visible: openShape.y + openShape.height < parent.height - 30
                text: "Open"
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 11
                font.weight: Font.DemiBold
                color: Backend.theme.text3 || "#66f5f5f7"
            }
        }
    }

    // the screen's top edge (a notch hangs from it)
    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.leftMargin: 1
        anchors.rightMargin: 1
        height: 1
        color: Backend.theme.hairline || "#20ffffff"
    }
}
