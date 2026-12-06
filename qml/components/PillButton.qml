import QtQuick

Rectangle {
    id: pill
    property string text: ""
    property string glyph: ""
    property bool primary: false
    property bool danger: false
    // A chosen option in a group (presets, filters): tinted, but quieter than `primary`
    // so it never competes with the actual call to action next to it.
    property bool selected: false
    property int pillHeight: 30
    property int fontSize: 12
    property int hPad: 14
    signal clicked()

    readonly property bool hot: ma.containsMouse && enabled

    implicitWidth: row.implicitWidth + hPad * 2
    implicitHeight: pillHeight
    height: pillHeight
    radius: pillHeight * 0.5
    opacity: enabled ? 1.0 : 0.42
    scale: ma.pressed && enabled ? 0.94 : (hot ? 1.02 : 1.0)

    color: {
        if (primary) return hot ? Qt.lighter(Backend.theme.accent || "#0a84ff", 1.1) : (Backend.theme.accent || "#0a84ff")
        if (danger) return hot ? (Backend.theme.red || "#ff453a") : (Backend.theme.redSoft || "#33ff453a")
        if (selected) return Backend.theme.accentSoft || "#300a84ff"
        return hot ? (Backend.theme.hover || "#222228") : (Backend.theme.raised || "#17171b")
    }
    border.width: primary ? 0 : 1
    border.color: {
        if (danger) return Backend.theme.redSoft || "#33ff453a"
        if (selected) return Backend.theme.accentEdge || "#660a84ff"
        return hot ? (Backend.theme.glassEdge || "#26ffffff") : (Backend.theme.hairline || "#18ffffff")
    }

    readonly property color fg: primary ? (Backend.theme.onAccent || "#ffffff")
        : danger ? (hot ? "#ffffff" : (Backend.theme.red || "#ff453a"))
        : (Backend.theme.text || "#f5f5f7")

    Behavior on scale { NumberAnimation { duration: Motion.fast; easing.type: Motion.pop } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }
    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 6

        FluentIcon {
            visible: pill.glyph.length > 0
            glyph: pill.glyph
            iconSize: pill.fontSize
            iconColor: pill.selected && !pill.primary && !pill.danger ? (Backend.theme.accent || "#0a84ff") : pill.fg
            anchors.verticalCenter: parent.verticalCenter
        }

        Text {
            text: pill.text
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: pill.fontSize
            font.weight: Font.DemiBold
            color: pill.fg
            anchors.verticalCenter: parent.verticalCenter
        }
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: pill.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: if (pill.enabled) pill.clicked()
    }
}
