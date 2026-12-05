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
    // Home's weather ({ show, temp, icon, label }); shown in the hover capsule
    property var weather: ({})

    readonly property bool hasTime: hour.length > 0
    readonly property bool hasDate: day.length > 0
    readonly property bool hasWeather: weather.show || false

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

    extra: (hasTime && (hasDate || hasWeather)) ? dateExtra : null

    // Hovered: the date, and the weather beside it when a city is set (Settings → Pages & Home)
    Component {
        id: dateExtra
        Row {
            spacing: Math.round(cb.h * 0.3)

            Column {
                visible: cb.hasDate
                anchors.verticalCenter: parent.verticalCenter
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

            Rectangle {
                visible: cb.hasDate && cb.hasWeather
                anchors.verticalCenter: parent.verticalCenter
                width: 1
                height: Math.round(cb.h * 0.5)
                color: "#26ffffff"
            }

            Column {
                visible: cb.hasWeather
                anchors.verticalCenter: parent.verticalCenter
                spacing: -Math.round(cb.h * 0.07)
                Text {
                    text: cb.weather.label || ""
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: Math.round(cb.h * 0.3)
                    font.weight: Font.Medium
                    color: Backend.theme.text2 || "#99f5f5f7"
                }
                Row {
                    spacing: Math.round(cb.h * 0.1)
                    FluentIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        glyph: cb.weather.icon || "cloud"
                        iconSize: Math.round(cb.h * 0.36)
                        iconColor: (cb.weather.icon === "sun" || cb.weather.icon === "cloud-sun")
                            ? (Backend.theme.orange || "#ff9f0a")
                            : (Backend.theme.text || "#f5f5f7")
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: cb.weather.temp || ""
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: Math.round(cb.h * 0.3)
                        font.weight: Font.DemiBold
                        color: Backend.theme.text || "#f5f5f7"
                    }
                }
            }
        }
    }
}
