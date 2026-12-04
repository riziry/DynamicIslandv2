import QtQuick

// The clock beside the pill while an activity (music, a timer) holds it: hours over minutes in the
// circle; hovered, the capsule shows the date. Motion and shape: LiquidBubble.
LiquidBubble {
    id: cb
    side: 1

    property string hour: ""
    property string minute: ""
    property string weekday: ""
    property string day: ""

    readonly property bool hasTime: hour.length > 0
    readonly property bool hasDate: day.length > 0

    face: Component {
        Item {
            // hours over minutes (or the date alone, when the clock is off)
            Column {
                anchors.centerIn: parent
                anchors.verticalCenterOffset: 0.5
                spacing: -Math.round(cb.h * 0.1)

                RollingText {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: cb.hasTime ? cb.hour : cb.weekday
                    pixelSize: Math.round(cb.h * (cb.hasTime ? 0.385 : 0.3))
                    weight: Font.Bold
                    color: Backend.theme.text || "#f5f5f7"
                }
                // minutes a step smaller than the hour, so the hour leads
                RollingText {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: cb.hasTime ? cb.minute : cb.day.split(" ")[0]
                    pixelSize: Math.round(cb.h * (cb.hasTime ? 0.31 : 0.36))
                    weight: cb.hasTime ? Font.DemiBold : Font.Bold
                    color: cb.hasTime ? (Backend.theme.text2 || "#99f5f5f7") : (Backend.theme.text || "#f5f5f7")
                }
            }
        }
    }

    extra: (hasTime && hasDate) ? dateExtra : null

    Component {
        id: dateExtra
        Column {
            spacing: -Math.round(cb.h * 0.07)
            Text {
                text: cb.weekday
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: Math.round(cb.h * 0.3)
                font.weight: Font.Medium
                color: Backend.theme.text2 || "#99f5f5f7"
            }
            Text {
                text: cb.day
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: Math.round(cb.h * 0.3)
                font.weight: Font.DemiBold
                color: Backend.theme.text || "#f5f5f7"
            }
        }
    }
}
