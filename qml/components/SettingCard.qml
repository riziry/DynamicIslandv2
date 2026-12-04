import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: cardWrap
    property string header: ""
    default property alias content: innerCol.data
    Layout.fillWidth: true
    spacing: 6

    Text {
        visible: cardWrap.header.length > 0
        text: cardWrap.header
        font.family: Backend.theme.fontFamily || "Segoe UI"
        font.pixelSize: 11
        font.weight: Font.Bold
        color: Backend.theme.text3 || "#66f5f5f7"
        leftPadding: 4
    }

    Rectangle {
        Layout.fillWidth: true
        implicitHeight: innerCol.implicitHeight + 16
        radius: 14
        color: Backend.theme.glassCard || Backend.theme.raised || "#17171b"
        border.width: 1
        border.color: Backend.theme.glassEdge || Backend.theme.hairline || "#18ffffff"

        ColumnLayout {
            id: innerCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 8
            spacing: 4
        }
    }
}
