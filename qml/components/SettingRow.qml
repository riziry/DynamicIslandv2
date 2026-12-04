import QtQuick
import QtQuick.Layouts

Rectangle {
    id: sRow
    property string title: ""
    property string desc: ""
    property bool descError: false
    default property alias control: ctrlHost.data

    Layout.fillWidth: true
    implicitHeight: Math.max(44, txtCol.implicitHeight + 16)
    radius: 10
    color: "transparent"

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        spacing: 14

        ColumnLayout {
            id: txtCol
            Layout.fillWidth: true
            spacing: 2

            Text {
                text: sRow.title
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 13
                font.weight: Font.Medium
                color: Backend.theme.text || "#f5f5f7"
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }

            Text {
                visible: sRow.desc.length > 0
                text: sRow.desc
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 11
                color: sRow.descError ? (Backend.theme.red || "#ff453a") : (Backend.theme.text2 || "#99f5f5f7")
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }

        Row {
            id: ctrlHost
            spacing: 8
            Layout.alignment: Qt.AlignVCenter | Qt.AlignRight
        }
    }
}
