import QtQuick

Row {
    id: batt
    property int percent: 100
    property bool charging: false
    spacing: 5

    readonly property color fillCol: charging
        ? (Backend.theme.green || "#30d158")
        : (percent <= 20 ? (Backend.theme.red || "#ff453a") : (Backend.theme.text || "#f5f5f7"))

    Text {
        text: batt.percent + "%"
        font.family: Backend.theme.fontFamily || "Segoe UI"
        font.pixelSize: 12
        font.weight: Font.DemiBold
        font.features: { "tnum": 1 }
        color: batt.charging ? (Backend.theme.green || "#30d158") : (Backend.theme.text2 || "#99f5f5f7")
        anchors.verticalCenter: parent.verticalCenter
    }

    FluentIcon {
        visible: batt.charging
        glyph: "\uE945"
        iconSize: 10
        iconColor: Backend.theme.green || "#30d158"
        anchors.verticalCenter: parent.verticalCenter
    }

    Item {
        width: 26
        height: 12
        anchors.verticalCenter: parent.verticalCenter

        Rectangle {
            id: body
            width: 23
            height: 11
            y: 0.5
            radius: 3.2
            color: "transparent"
            border.width: 1.3
            border.color: Backend.theme.text2 || "#99f5f5f7"

            Rectangle {
                x: 2
                y: 2
                height: parent.height - 4
                width: Math.max(2, (parent.width - 4) * Math.max(0, Math.min(100, batt.percent)) / 100.0)
                radius: 1.5
                color: batt.fillCol
                Behavior on width { NumberAnimation { duration: Motion.slow; easing.type: Easing.OutCubic } }
            }
        }

        Rectangle {
            x: 23.8
            y: 3.5
            width: 2
            height: 5
            radius: 1
            color: Backend.theme.text3 || "#66f5f5f7"
        }
    }
}
