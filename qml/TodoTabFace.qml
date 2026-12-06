import QtQuick
import "components"

// The tucked To-do: a slim tab on a screen edge that keeps saying what it is: the To-do icon,
// a vertical "To-do" label and the number of open tasks. Shared by the tab window and the morph
// that carries the card into / out of it, so the hand-off is pixel-identical.
Item {
    id: face
    // which screen edge it sits on: 0 left, 1 right (rounded on the inside, square on the edge)
    property int edge: 1
    property bool showSurface: true
    property real faceOpacity: 1.0
    property bool hot: false

    readonly property var td: Backend.todos || ({})
    readonly property int openCount: Math.max(0, (td.total || 0) - (td.done || 0))
    readonly property real innerR: 14

    implicitWidth: 34
    implicitHeight: 116

    Rectangle {
        anchors.fill: parent
        visible: face.showSurface
        topLeftRadius: face.edge === 1 ? face.innerR : 0
        bottomLeftRadius: face.edge === 1 ? face.innerR : 0
        topRightRadius: face.edge === 0 ? face.innerR : 0
        bottomRightRadius: face.edge === 0 ? face.innerR : 0
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: Backend.theme.fillStart || Backend.theme.island || "#08080a" }
            GradientStop { position: 1.0; color: Backend.theme.fillEnd || Backend.theme.island || "#08080a" }
        }
        border.width: 1
        border.color: face.hot ? (Backend.theme.accentEdge || "#730a84ff") : (Backend.theme.hairline || "#22ffffff")
        Behavior on border.color { ColorAnimation { duration: Motion.fast } }
    }

    Column {
        // nudged a hair away from the screen edge, toward the side people look from
        anchors.centerIn: parent
        anchors.horizontalCenterOffset: face.edge === 1 ? -0.5 : 0.5
        spacing: 8
        opacity: face.faceOpacity
        visible: opacity > 0.003

        FluentIcon {
            anchors.horizontalCenter: parent.horizontalCenter
            glyph: "todo"
            iconSize: 13
            iconColor: Backend.theme.accent || "#0a84ff"
        }

        // the label reads along the edge, like a book spine
        Item {
            anchors.horizontalCenter: parent.horizontalCenter
            width: label.implicitHeight
            height: label.implicitWidth

            Text {
                id: label
                anchors.centerIn: parent
                rotation: face.edge === 1 ? 90 : -90
                text: "To-do"
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 12
                font.weight: Font.DemiBold
                font.letterSpacing: 0.3
                color: Backend.theme.text || "#f5f5f7"
            }
        }

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: face.openCount > 0
            width: Math.max(18, countText.implicitWidth + 8)
            height: 18
            radius: 9
            color: Backend.theme.accentSoft || "#2e0a84ff"

            Text {
                id: countText
                anchors.centerIn: parent
                text: face.openCount > 99 ? "99+" : face.openCount.toString()
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 10
                font.weight: Font.Bold
                font.features: { "tnum": 1 }
                color: Backend.theme.accent || "#0a84ff"
            }
        }
    }
}
