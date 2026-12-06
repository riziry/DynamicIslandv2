import QtQuick
import QtQuick.Layouts

// One setting: a title, an optional one-line explanation under it, and its control on the right.
//
//   level      > 0 nests it under the row above (an option of that one): indented, with a guide line
//   available  false dims it and makes it inert (the option it belongs to is off)
//   valueText  a value shown beside the control, e.g. a slider's "1.6 s"
Rectangle {
    id: sRow
    property string title: ""
    property string desc: ""
    property bool descError: false
    property int level: 0
    property bool available: true
    property string valueText: ""
    default property alias control: ctrlHost.data

    Layout.fillWidth: true
    implicitHeight: Math.max(level > 0 ? 40 : 44, txtCol.implicitHeight + 16)
    radius: 10
    color: "transparent"
    enabled: available
    opacity: available ? 1.0 : 0.38

    Behavior on opacity { NumberAnimation { duration: Motion.fast } }

    // the guide that ties a nested option to the one above it
    Rectangle {
        visible: sRow.level > 0
        x: 16 + (sRow.level - 1) * 22
        y: 3
        width: 2
        height: parent.height - 6
        radius: 1
        color: Backend.theme.hairline || "#20ffffff"
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12 + sRow.level * 22
        anchors.rightMargin: 10
        spacing: 14

        ColumnLayout {
            id: txtCol
            Layout.fillWidth: true
            spacing: 2

            Text {
                text: sRow.title
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: sRow.level > 0 ? 12 : 13
                font.weight: Font.Medium
                color: Backend.theme.text || "#f5f5f7"
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }

            Text {
                visible: sRow.desc.length > 0
                text: sRow.desc
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 12
                lineHeight: 1.12
                color: sRow.descError ? (Backend.theme.red || "#ff453a") : (Backend.theme.text2 || "#99f5f5f7")
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }

        Text {
            visible: sRow.valueText.length > 0
            text: sRow.valueText
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 12
            font.weight: Font.DemiBold
            font.features: { "tnum": 1 }
            color: Backend.theme.text2 || "#99f5f5f7"
            horizontalAlignment: Text.AlignRight
            Layout.minimumWidth: 52
            Layout.alignment: Qt.AlignVCenter | Qt.AlignRight
        }

        Row {
            id: ctrlHost
            spacing: 8
            Layout.alignment: Qt.AlignVCenter | Qt.AlignRight
        }
    }
}
