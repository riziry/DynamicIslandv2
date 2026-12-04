import QtQuick
import QtQuick.Layouts
import "../components"
import "../components/listsync.js" as ListSync

Item {
    id: shelfPage
    readonly property var sh: Backend.shelf || ({})
    readonly property var items: sh.items || []
    property bool confirmClear: false
    property bool pathsCopied: false

    CascadeBeats { id: beats; pageKey: "shelf"; count: 2 }

    // Keyed by path so adding / removing a file animates its card instead of rebuilding the row
    ListModel { id: shelfRows }
    onItemsChanged: ListSync.sync(shelfRows, items, "path")
    Component.onCompleted: ListSync.sync(shelfRows, items, "path")

    Timer {
        id: clearResetTimer
        interval: 3000
        onTriggered: shelfPage.confirmClear = false
    }

    Timer {
        id: copyResetTimer
        interval: 1400
        onTriggered: shelfPage.pathsCopied = false
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 16
        anchors.topMargin: 11
        anchors.bottomMargin: 4
        spacing: 8

        // Header Row
        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: 32
            spacing: 6
            opacity: beats.beat(0)
            transform: Translate { y: beats.lift(0) }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Text {
                    text: shelfPage.sh.header || "Shelf"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                Row {
                    spacing: 4
                    FluentIcon {
                        visible: shelfPage.pathsCopied
                        glyph: "check"
                        iconSize: 11
                        iconColor: Backend.theme.green || "#30d158"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: shelfPage.pathsCopied ? "Paths copied" : (shelfPage.sh.sub || "Empty")
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        color: shelfPage.pathsCopied
                            ? (Backend.theme.green || "#30d158")
                            : (Backend.theme.text2 || "#99f5f5f7")
                        elide: Text.ElideRight
                    }
                }
            }

            // Sliding Copy vs Move Segmented Switch
            Rectangle {
                height: 26
                width: 112
                radius: 13
                color: "#10ffffff"
                border.width: 1
                border.color: "#1affffff"

                readonly property bool isMove: (shelfPage.sh.dragMode || "copy") === "move"

                Rectangle {
                    x: parent.isMove ? 56 : 2
                    y: 2
                    width: 54
                    height: 22
                    radius: 11
                    color: parent.isMove ? (Backend.theme.orangeSoft || "#38ff9f0a") : (Backend.theme.hover || "#2c2c34")
                    border.width: 1
                    border.color: parent.isMove ? "#48ff9f0a" : "#22ffffff"

                    Behavior on x { NumberAnimation { duration: 200; easing.type: Easing.OutQuint } }
                    Behavior on color { ColorAnimation { duration: 150 } }
                }

                Row {
                    anchors.fill: parent
                    anchors.margins: 2

                    Item {
                        width: 54
                        height: 22
                        Text {
                            anchors.centerIn: parent
                            text: "Copy"
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            color: (shelfPage.sh.dragMode || "copy") === "copy"
                                ? (Backend.theme.text || "#f5f5f7")
                                : (Backend.theme.text2 || "#99f5f5f7")
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Backend.dispatch("shelf:setMode", "copy")
                        }
                    }

                    Item {
                        width: 54
                        height: 22
                        Text {
                            anchors.centerIn: parent
                            text: "Move"
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            color: (shelfPage.sh.dragMode || "copy") === "move"
                                ? (Backend.theme.orange || "#ff9f0a")
                                : (Backend.theme.text2 || "#99f5f5f7")
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Backend.dispatch("shelf:setMode", "move")
                        }
                    }
                }
            }

            // Keep on Shelf Pin Toggle
            IconButton {
                size: 26
                glyph: "pin"
                iconSize: 12
                normalBg: (shelfPage.sh.keepAfterDrag || false) ? (Backend.theme.accentSoft || "#2e0a84ff") : "#0affffff"
                iconColor: (shelfPage.sh.keepAfterDrag || false)
                    ? (Backend.theme.accent || "#0a84ff")
                    : (Backend.theme.text2 || "#99f5f5f7")
                border.width: 1
                border.color: (shelfPage.sh.keepAfterDrag || false) ? "#480a84ff" : "#14ffffff"
                onClicked: Backend.dispatch("shelf:toggleKeep")
            }

            // Copy All Paths
            IconButton {
                visible: shelfPage.items.length > 0
                size: 26
                glyph: "copy"
                iconSize: 12
                normalBg: "#0affffff"
                border.width: 1
                border.color: "#14ffffff"
                onClicked: {
                    Backend.dispatch("shelf:copyPaths")
                    shelfPage.pathsCopied = true
                    copyResetTimer.restart()
                }
            }

            // Drag All Handle
            Rectangle {
                visible: shelfPage.items.length > 1
                width: 26
                height: 26
                radius: 13
                color: dragAllMa.containsMouse ? "#22ffffff" : "#0affffff"
                border.width: 1
                border.color: "#18ffffff"

                FluentIcon {
                    anchors.centerIn: parent
                    glyph: "drag"
                    iconSize: 12
                    iconColor: Backend.theme.text || "#f5f5f7"
                }

                MouseArea {
                    id: dragAllMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.SizeAllCursor
                    property point downPt: Qt.point(0, 0)
                    property bool started: false
                    onPressed: function(mouse) {
                        downPt = Qt.point(mouse.x, mouse.y)
                        started = false
                    }
                    onPositionChanged: function(mouse) {
                        if ((mouse.buttons & Qt.LeftButton) && !started) {
                            if (Math.abs(mouse.x - downPt.x) > 5 || Math.abs(mouse.y - downPt.y) > 5) {
                                started = true
                                Backend.dispatch("shelf:dragOut", -1)
                            }
                        }
                    }
                }
            }

            // Two-Tap Clear Button
            PillButton {
                visible: shelfPage.items.length > 0
                pillHeight: 26
                hPad: 10
                fontSize: 11
                danger: shelfPage.confirmClear
                text: shelfPage.confirmClear ? "Clear all?" : "Clear"
                onClicked: {
                    if (shelfPage.confirmClear) {
                        shelfPage.confirmClear = false
                        clearResetTimer.stop()
                        Backend.dispatch("shelf:clear")
                    } else {
                        shelfPage.confirmClear = true
                        clearResetTimer.restart()
                    }
                }
            }
        }

        // Body: Empty Dropzone OR Horizontal Frosted File Cards
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            opacity: beats.beat(1)
            transform: Translate { y: beats.lift(1) }

            Rectangle {
                anchors.fill: parent
                anchors.bottomMargin: 4
                visible: opacity > 0.01
                opacity: shelfPage.items.length === 0 ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
                radius: 16
                color: "#0affffff"
                border.width: 1
                border.color: "#1cffffff"

                Column {
                    anchors.centerIn: parent
                    spacing: 6

                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 42
                        height: 42
                        radius: 21
                        color: Backend.theme.accentSoft || "#240a84ff"
                        border.width: 1
                        border.color: "#400a84ff"

                        FluentIcon {
                            anchors.centerIn: parent
                            glyph: "drop"
                            iconSize: 18
                            iconColor: Backend.theme.accent || "#0a84ff"
                            SequentialAnimation on anchors.verticalCenterOffset {
                                running: beats.openHere && shelfPage.items.length === 0 && beats.motionOn
                                loops: Animation.Infinite
                                NumberAnimation { from: 0; to: 3; duration: 640; easing.type: Easing.InOutSine }
                                NumberAnimation { from: 3; to: 0; duration: 640; easing.type: Easing.InOutSine }
                            }
                        }
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Drop files onto the island"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        color: Backend.theme.text || "#f5f5f7"
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Park files temporarily · drag them out anywhere later"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        color: Backend.theme.text3 || "#66f5f5f7"
                    }
                }
            }

            ListView {
                id: cardsList
                anchors.fill: parent
                orientation: ListView.Horizontal
                interactive: false
                spacing: 8
                clip: true
                model: shelfRows

                add: Transition {
                    enabled: beats.animScale > 0.01
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 220; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "scale"; from: 0.8; to: 1; duration: 360; easing.type: Easing.OutBack }
                    }
                }
                remove: Transition {
                    enabled: beats.animScale > 0.01
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; to: 0; duration: 170; easing.type: Easing.InCubic }
                        NumberAnimation { property: "scale"; to: 0.75; duration: 190; easing.type: Easing.InCubic }
                    }
                }
                displaced: Transition {
                    enabled: beats.animScale > 0.01
                    NumberAnimation { properties: "x,y"; duration: 280; easing.type: Easing.OutQuint }
                    NumberAnimation { property: "opacity"; to: 1; duration: 120 }
                    NumberAnimation { property: "scale"; to: 1; duration: 120 }
                }

                WheelHandler {
                    onWheel: function(event) {
                        cardsList.contentX = Math.max(0, Math.min(Math.max(0, cardsList.contentWidth - cardsList.width), cardsList.contentX - event.angleDelta.y * 0.6))
                        event.accepted = true
                    }
                }

                delegate: Rectangle {
                    id: card
                    width: 92
                    height: 124
                    radius: 15
                    // Passive hover for the whole card: unlike cardMa.containsMouse it stays true while the
                    // cursor is on the remove button, so the button doesn't hide itself (flicker).
                    HoverHandler { id: cardHover }
                    readonly property bool hot: cardHover.hovered

                    color: hot ? "#1affffff" : "#0effffff"
                    border.width: 1
                    border.color: hot ? "#2affffff" : "#16ffffff"
                    transform: Translate {
                        y: card.hot ? -2.0 : 0.0
                        Behavior on y { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                    }

                    Behavior on color { ColorAnimation { duration: 130 } }
                    Behavior on border.color { ColorAnimation { duration: 130 } }

                    Column {
                        anchors.centerIn: parent
                        spacing: 5

                        Item {
                            width: 60
                            height: 60
                            anchors.horizontalCenter: parent.horizontalCenter

                            Rectangle {
                                anchors.fill: parent
                                radius: 12
                                color: Backend.theme.raised || "#17171b"
                                border.width: 1
                                border.color: "#1affffff"
                                clip: true

                                RoundedImage {
                                    anchors.fill: parent
                                    radius: 12
                                    source: model.iconUrl || ""
                                    fillMode: Image.PreserveAspectFit
                                    visible: (model.iconUrl || "").length > 0
                                    cache: false
                                }

                                FluentIcon {
                                    anchors.centerIn: parent
                                    visible: (model.iconUrl || "").length === 0
                                    glyph: model.isDir ? "folder" : "file"
                                    iconSize: 22
                                    iconColor: Backend.theme.text2 || "#99f5f5f7"
                                }
                            }

                            Rectangle {
                                visible: !(model.isDir || false) && (model.ext || "").length > 0
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                anchors.rightMargin: -4
                                anchors.bottomMargin: -2
                                height: 15
                                width: Math.min(48, extTxt.implicitWidth + 8)
                                radius: 5
                                color: Backend.theme.surface || "#0b0b0d"
                                border.width: 1
                                border.color: "#26ffffff"

                                Text {
                                    id: extTxt
                                    anchors.centerIn: parent
                                    text: model.ext || ""
                                    font.family: Backend.theme.fontFamily || "Segoe UI"
                                    font.pixelSize: 9
                                    font.weight: Font.Bold
                                    color: Backend.theme.text2 || "#aaf5f5f7"
                                }
                            }
                        }

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 80
                            horizontalAlignment: Text.AlignHCenter
                            text: model.name || ""
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            color: Backend.theme.text || "#f5f5f7"
                            elide: Text.ElideMiddle
                        }

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: model.sizeText || ""
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 10
                            color: Backend.theme.text3 || "#66f5f5f7"
                        }
                    }

                    MouseArea {
                        id: cardMa
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        property point downPt: Qt.point(0, 0)
                        property bool dragged: false

                        onPressed: function(mouse) {
                            downPt = Qt.point(mouse.x, mouse.y)
                            dragged = false
                        }
                        onPositionChanged: function(mouse) {
                            if ((mouse.buttons & Qt.LeftButton) && !dragged) {
                                if (Math.abs(mouse.x - downPt.x) > 6 || Math.abs(mouse.y - downPt.y) > 6) {
                                    dragged = true
                                    Backend.dispatch("shelf:dragOut", model.idx)
                                }
                            }
                        }
                        onClicked: function(mouse) {
                            if (dragged) return
                            if (mouse.button === Qt.RightButton) {
                                Backend.dispatch("shelf:reveal", model.idx)
                            } else {
                                Backend.dispatch("shelf:open", model.idx)
                            }
                        }
                    }

                    IconButton {
                        visible: card.hot
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 4
                        size: 20
                        glyph: "close"
                        iconSize: 9
                        normalBg: Backend.theme.surface || "#121216"
                        hoverBg: Backend.theme.red || "#ff453a"
                        hoverIconColor: "#ffffff"
                        z: 3
                        onClicked: Backend.dispatch("shelf:remove", model.idx)
                    }
                }
            }
        }
    }
}
