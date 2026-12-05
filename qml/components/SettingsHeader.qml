import QtQuick
import QtQuick.Layouts

// The title of a Settings section and one line saying what's in it.
ColumnLayout {
    property string title: ""
    property string subtitle: ""
    Layout.fillWidth: true
    Layout.bottomMargin: 2
    spacing: 4

    Text {
        text: parent.title
        font.family: Backend.theme.fontFamily || "Segoe UI"
        font.pixelSize: 22
        font.weight: Font.DemiBold
        color: Backend.theme.text || "#f5f5f7"
    }
    Text {
        visible: text.length > 0
        text: parent.subtitle
        font.family: Backend.theme.fontFamily || "Segoe UI"
        font.pixelSize: 12
        color: Backend.theme.text2 || "#99f5f5f7"
        wrapMode: Text.WordWrap
        Layout.fillWidth: true
    }
}
