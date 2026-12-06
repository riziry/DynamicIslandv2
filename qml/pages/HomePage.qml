import QtQuick
import QtQuick.Layouts
import "../components"

Item {
    id: homePage
    readonly property var home: Backend.island.home || ({})
    readonly property var batt: Backend.island.battery || ({})
    readonly property var nowCard: home.nowCard || ({})
    readonly property var tiles: home.tiles || []
    // the island flies this into the closed pill's clock when it collapses from Home
    readonly property Item heroClock: heroClockText
    CascadeBeats { id: beats; pageKey: "home"; count: 3 }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 20
        anchors.rightMargin: 20
        anchors.topMargin: 14
        anchors.bottomMargin: 4
        spacing: 9

        // Beat 1: Studio Header (Greeting + Hero Clock + Live Status Pills)
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            opacity: beats.beat(0)
            transform: Translate { y: beats.lift(0) }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Text {
                    id: greetLine
                    // The greeting and the date, in the longest form that fits beside the status
                    // stack: the full date, a short one, or the greeting alone (then "…"). A wide
                    // font (JetBrains Mono) with the weather beside it cut the full date mid-word.
                    readonly property string greet: homePage.home.greeting || "Good day"
                    readonly property string full: greet + "  ·  " + (homePage.home.date || "")
                    readonly property string brief: greet + "  ·  " + (homePage.home.dateShort || homePage.home.date || "")
                    TextMetrics { id: fullFit; font: greetLine.font; text: greetLine.full }
                    TextMetrics { id: briefFit; font: greetLine.font; text: greetLine.brief }
                    Layout.fillWidth: true
                    // asks for the full line whichever form shows, so the choice can't feed back
                    // into the room it gets
                    Layout.preferredWidth: Math.ceil(fullFit.advanceWidth)
                    elide: Text.ElideRight
                    text: fullFit.advanceWidth <= width + 0.5 ? full
                        : (briefFit.advanceWidth <= width + 0.5 ? brief : greet)
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                    color: Backend.theme.text2 || "#a0f5f5f7"
                }

                Row {
                    spacing: 6
                    RollingText {
                        id: heroClockText
                        text: homePage.home.clock || "12:00"
                        pixelSize: 38
                        weight: Font.Light
                        spacing: -0.8
                        color: Backend.theme.text || "#f5f5f7"
                    }
                    Text {
                        visible: (homePage.home.ampm || "").length > 0
                        text: homePage.home.ampm || ""
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        color: Backend.theme.text3 || "#77f5f5f7"
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 8
                    }
                }
            }

            // A nested layout whose children can't stretch is capped at its preferred width,
            // so fillWidth on it alone doesn't push the status stack to the right edge.
            Item { Layout.fillWidth: true }

            // Right Status Stack (Caffeine / DND / Battery), the weather under it
            Column {
                Layout.alignment: Qt.AlignTop | Qt.AlignRight
                spacing: 4

            Row {
                spacing: 6
                anchors.right: parent.right
                // nothing to show on a desktop with caffeine and DND off: no gap above the weather
                visible: (Backend.island.caffeine || false) || (Backend.island.doNotDisturb || false)
                    || !(homePage.batt.noBattery || false)

                Rectangle {
                    visible: Backend.island.caffeine || false
                    height: 24
                    width: 28
                    radius: 12
                    color: Backend.theme.orangeSoft || "#33ff9f0a"
                    border.width: 1
                    border.color: "#44ff9f0a"

                    FluentIcon {
                        anchors.centerIn: parent
                        glyph: "caffeine"
                        iconSize: 13
                        iconColor: Backend.theme.orange || "#ff9f0a"
                    }
                }

                Rectangle {
                    visible: Backend.island.doNotDisturb || false
                    height: 24
                    width: 28
                    radius: 12
                    color: "#28a78bfa"
                    border.width: 1
                    border.color: "#44a78bfa"

                    FluentIcon {
                        anchors.centerIn: parent
                        glyph: "moon"
                        iconSize: 12
                        iconColor: "#c4b5fd"
                    }
                }

                BatteryPill {
                    visible: !(homePage.batt.noBattery || false)
                    percent: homePage.batt.percent !== undefined ? homePage.batt.percent : 100
                    charging: homePage.batt.charging || false
                }
            }

            // Weather (Settings → Pages & Home → Weather on Home): high / low, icon and temperature; the
            // conditions (and the chance of rain) under them. Hovered, the second line shows the
            // place and the "feels like".
            Item {
                id: weatherBox
                readonly property var w: homePage.home.weather || ({})
                readonly property string infoLine: (w.label || "")
                    + ((w.rain || "").length > 0 ? " · " + w.rain : "")
                readonly property string placeLine: (w.place || "") + " · feels " + (w.feels || "")
                visible: w.show || false
                anchors.right: parent.right
                // Always as wide as the wider of its two second lines (hovering swaps them), and
                // never wider than 180. A chip that resized under the pointer flickered between
                // the two at its edge, and one too wide pushed the header past the island's edge.
                implicitWidth: Math.min(180, Math.ceil(Math.max(wTop.implicitWidth,
                    infoMetrics.advanceWidth, placeMetrics.advanceWidth)))
                implicitHeight: wTop.implicitHeight + wLine.implicitHeight
                width: implicitWidth
                height: implicitHeight

                TextMetrics { id: infoMetrics; font: wLine.font; text: weatherBox.infoLine }
                TextMetrics { id: placeMetrics; font: wLine.font; text: weatherBox.placeLine }

                Row {
                    id: wTop
                    anchors.right: parent.right
                    spacing: 5
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: (weatherBox.w.hilo || "").length > 0
                        rightPadding: 2
                        text: weatherBox.w.hilo || ""
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        font.weight: Font.Medium
                        font.features: { "tnum": 1 }
                        color: Backend.theme.text3 || "#77f5f5f7"
                    }
                    FluentIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        glyph: weatherBox.w.icon || "cloud"
                        iconSize: 17
                        iconColor: (weatherBox.w.icon === "sun" || weatherBox.w.icon === "cloud-sun")
                            ? (Backend.theme.orange || "#ff9f0a")
                            : (Backend.theme.text2 || "#a0f5f5f7")
                    }
                    RollingText {
                        anchors.verticalCenter: parent.verticalCenter
                        text: weatherBox.w.temp || ""
                        pixelSize: 20
                        weight: Font.Light
                        autoDirection: true
                        color: Backend.theme.text || "#f5f5f7"
                    }
                }

                Text {
                    id: wLine
                    anchors.right: parent.right
                    anchors.top: wTop.bottom
                    width: weatherBox.width
                    horizontalAlignment: Text.AlignRight
                    elide: Text.ElideRight
                    text: wHover.hovered ? weatherBox.placeLine : weatherBox.infoLine
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 10
                    font.weight: Font.Medium
                    color: Backend.theme.text3 || "#77f5f5f7"
                }

                HoverHandler { id: wHover }
            }
            }
        }

        // Beat 2: Interactive Live Activity Bento Card (with Inline 1-Click Action!)
        Rectangle {
            id: nowBox
            Layout.fillWidth: true
            Layout.preferredHeight: 54
            radius: 16
            opacity: beats.beat(1)
            color: nowMa.containsMouse ? "#1affffff" : "#10ffffff"
            border.width: 1
            border.color: nowMa.containsMouse ? "#2affffff" : "#16ffffff"
            scale: nowMa.pressed ? 0.985 : 1.0
            transform: Translate { y: beats.lift(1) }

            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Behavior on border.color { ColorAnimation { duration: Motion.fast } }
            Behavior on scale { NumberAnimation { duration: Motion.fast; easing.type: Motion.pop } }

            MouseArea {
                id: nowMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Backend.dispatch("page:go", homePage.nowCard.page || "todo")
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10
                spacing: 11
                z: 2

                Rectangle {
                    width: 36
                    height: 36
                    radius: 11
                    clip: true
                    border.width: 1
                    border.color: "#1affffff"
                    color: {
                        if (homePage.nowCard.kind === "timer") {
                            // orange while counting / focusing, green on a Focus break
                            const c = Qt.color(homePage.nowCard.barColor || Backend.theme.orange || "#ff9f0a")
                            return Qt.rgba(c.r, c.g, c.b, 0.18)
                        }
                        return Backend.theme.accentSoft || "#2e0a84ff"
                    }

                    RoundedImage {
                        anchors.fill: parent
                        radius: 11
                        source: homePage.nowCard.artUrl || ""
                        fillMode: Image.PreserveAspectCrop
                        visible: (homePage.nowCard.artUrl || "").length > 0
                        cache: false
                    }
                    // hairline on top of the artwork so it sits crisply on the dark island
                    Rectangle {
                        anchors.fill: parent
                        radius: 11
                        color: "transparent"
                        border.width: 1
                        border.color: "#1fffffff"
                    }

                    FluentIcon {
                        anchors.centerIn: parent
                        visible: (homePage.nowCard.artUrl || "").length === 0
                        glyph: homePage.nowCard.glyph || "check"
                        iconSize: 16
                        iconColor: homePage.nowCard.kind === "timer"
                            ? (homePage.nowCard.barColor || Backend.theme.orange || "#ff9f0a")
                            : (Backend.theme.accent || "#0a84ff")
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Text {
                        text: homePage.nowCard.title || ""
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        color: Backend.theme.text || "#f5f5f7"
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    Text {
                        text: homePage.nowCard.sub || ""
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        color: Backend.theme.text2 || "#99f5f5f7"
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    Rectangle {
                        visible: homePage.nowCard.showProgress || false
                        Layout.fillWidth: true
                        Layout.topMargin: 2
                        height: 3
                        radius: 1.5
                        color: "#1affffff"

                        Rectangle {
                            width: parent.width * Math.max(0, Math.min(1, homePage.nowCard.progress || 0))
                            height: parent.height
                            radius: parent.radius
                            color: homePage.nowCard.barColor || (Backend.theme.accent || "#0a84ff")
                            Behavior on width { NumberAnimation { duration: Motion.slow; easing.type: Motion.enter } }
                        }
                    }
                }

                // Inline Quick-Action Pill (Play/Pause Media or Pause/Resume Timer right from Home!)
                Rectangle {
                    readonly property bool hasQuick: (homePage.nowCard.quickAction || "").length > 0
                    implicitWidth: hasQuick ? 32 : 24
                    implicitHeight: hasQuick ? 32 : 24
                    radius: width * 0.5
                    color: hasQuick ? (quickMa.containsMouse ? "#30ffffff" : "#1cffffff") : "transparent"
                    border.width: hasQuick ? 1 : 0
                    border.color: "#22ffffff"
                    scale: quickMa.pressed ? 0.88 : 1.0

                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on scale { NumberAnimation { duration: Motion.fast; easing.type: Motion.pop } }

                    FluentIcon {
                        anchors.centerIn: parent
                        glyph: homePage.nowCard.quickGlyph || "chevron-right"
                        iconSize: parent.hasQuick ? 13 : 12
                        iconColor: parent.hasQuick
                            ? (Backend.theme.text || "#f5f5f7")
                            : (Backend.theme.text3 || "#77f5f5f7")
                    }

                    MouseArea {
                        id: quickMa
                        anchors.fill: parent
                        enabled: parent.hasQuick
                        hoverEnabled: parent.hasQuick
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Backend.dispatch(homePage.nowCard.quickAction)
                    }
                }
            }
        }

        // Beat 3: Bento Quick-Action Dock Tiles (1..5 squircle cards)
        RowLayout {
            Layout.fillWidth: true
            spacing: 7
            opacity: beats.beat(2)
            transform: Translate { y: beats.lift(2) }

            Repeater {
                // Count model + lookup by index so tiles survive the frequent island pushes (no hover flicker)
                model: homePage.tiles.length
                delegate: Rectangle {
                    id: tileRect
                    readonly property var tile: homePage.tiles[index] || ({})
                    Layout.fillWidth: true
                    Layout.preferredHeight: 58
                    radius: 15
                    scale: tileMa.pressed ? 0.93 : 1.0
                    transform: Translate {
                        y: (!tileMa.pressed && tileMa.containsMouse) ? -2.0 : 0.0
                        Behavior on y { NumberAnimation { duration: Motion.fast; easing.type: Motion.enter } }
                    }
                    color: {
                        if (tileRect.tile.active) return Backend.theme.orangeSoft || "#34ff9f0a"
                        return tileMa.containsMouse ? "#1cffffff" : "#0effffff"
                    }
                    border.width: 1
                    border.color: {
                        if (tileRect.tile.active) return "#55ff9f0a"
                        return tileMa.containsMouse ? "#2cffffff" : "#15ffffff"
                    }

                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on border.color { ColorAnimation { duration: Motion.fast } }
                    Behavior on scale { NumberAnimation { duration: Motion.fast; easing.type: Motion.pop } }

                    Column {
                        anchors.centerIn: parent
                        spacing: 5

                        FluentIcon {
                            anchors.horizontalCenter: parent.horizontalCenter
                            glyph: tileRect.tile.glyph || "search"
                            iconSize: 16
                            strokeWeight: 2.0
                            iconColor: tileRect.tile.active
                                ? (Backend.theme.orange || "#ff9f0a")
                                : (tileMa.containsMouse ? (Backend.theme.accent || "#0a84ff") : (Backend.theme.text || "#f5f5f7"))
                        }

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: tileRect.tile.label || ""
                            // a step smaller when a wide font doesn't fit the tile ("Wallpapers")
                            TextMetrics { id: tileFit; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 11; font.weight: Font.DemiBold; text: tileRect.tile.label || "" }
                            readonly property real room: Math.max(20, tileRect.width - 10)
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: tileFit.advanceWidth > room ? Math.max(8, Math.floor(11 * room / tileFit.advanceWidth)) : 11
                            font.weight: Font.DemiBold
                            color: tileRect.tile.active
                                ? (Backend.theme.text || "#f5f5f7")
                                : (tileMa.containsMouse ? (Backend.theme.text || "#f5f5f7") : (Backend.theme.text2 || "#99f5f5f7"))
                        }
                    }

                    // Live Pill Badge
                    Rectangle {
                        visible: (tileRect.tile.badge || "").length > 0
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.rightMargin: 5
                        anchors.topMargin: 5
                        height: 16
                        width: Math.max(16, badgeTxt.implicitWidth + 8)
                        radius: 8
                        color: {
                            if (tileRect.tile.badgeKind === "orange") return Backend.theme.orange || "#ff9f0a"
                            if (tileRect.tile.badgeKind === "green") return Backend.theme.green || "#30d158"
                            return Backend.theme.accent || "#0a84ff"
                        }

                        Text {
                            id: badgeTxt
                            anchors.centerIn: parent
                            text: tileRect.tile.badge || ""
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 9
                            font.weight: Font.Bold
                            color: "#000000"
                        }
                    }

                    MouseArea {
                        id: tileMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Backend.dispatch("home:tile", tileRect.tile.id)
                    }
                }
            }
        }
    }
}
