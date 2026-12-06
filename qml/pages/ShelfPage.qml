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

    // Clipboard history (Rust keeps it; the Shelf shows it)
    readonly property bool clipOn: sh.clipOn || false
    readonly property var clips: sh.clips || []
    // "" until the user picks one: an empty Shelf then opens on the clipboard
    property string tab: ""
    readonly property bool clipTab: clipOn && (tab === "clips" || (tab === "" && items.length === 0 && clips.length > 0))
    readonly property bool motion: beats.animScale > 0.01
    onClipTabChanged: confirmClear = false

    ListModel { id: clipRows }
    onClipsChanged: ListSync.sync(clipRows, clips, "key")

    CascadeBeats { id: beats; pageKey: "shelf"; count: 2 }

    // Keyed by path so adding / removing a file animates its card instead of rebuilding the row
    ListModel { id: shelfRows }
    onItemsChanged: ListSync.sync(shelfRows, items, "path")
    Component.onCompleted: {
        ListSync.sync(shelfRows, items, "path")
        ListSync.sync(clipRows, clips, "key")
    }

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

            // Files | Clipboard (the second only while clipboard history is on)
            SegmentedControl {
                visible: shelfPage.clipOn
                model: ["Files", "Clipboard"]
                segWidth: 66
                segHeight: 26
                currentIndex: shelfPage.clipTab ? 1 : 0
                onSelected: function(i) { shelfPage.tab = i === 1 ? "clips" : "files" }
            }

            ColumnLayout {
                Layout.fillWidth: true
                // takes what the buttons leave (and elides), never pushes them off the edge
                Layout.minimumWidth: 0
                Layout.preferredWidth: 0
                spacing: 1

                Text {
                    visible: !shelfPage.clipOn
                    text: shelfPage.sh.header || "Shelf"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                // the Clipboard tab's line
                Text {
                    visible: shelfPage.clipTab
                    Layout.fillWidth: true
                    text: shelfPage.clips.length === 0
                        ? "Nothing copied yet"
                        : shelfPage.clips.length + (shelfPage.clips.length === 1 ? " copy" : " copies") + " · click to copy"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 11
                    color: Backend.theme.text2 || "#99f5f5f7"
                    elide: Text.ElideRight
                }

                RowLayout {
                    Layout.fillWidth: true
                    visible: !shelfPage.clipTab
                    spacing: 4
                    FluentIcon {
                        visible: shelfPage.pathsCopied
                        glyph: "check"
                        iconSize: 11
                        iconColor: Backend.theme.green || "#30d158"
                        Layout.alignment: Qt.AlignVCenter
                    }
                    Text {
                        // with the tabs showing, the item count moves here from the title
                        text: shelfPage.pathsCopied ? "Paths copied"
                            : ((shelfPage.clipOn && shelfPage.items.length > 0)
                                ? shelfPage.items.length + (shelfPage.items.length === 1 ? " item · " : " items · ") + (shelfPage.sh.sub || "")
                                : (shelfPage.sh.sub || "Empty"))
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        color: shelfPage.pathsCopied
                            ? (Backend.theme.green || "#30d158")
                            : (Backend.theme.text2 || "#99f5f5f7")
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                        // next to the tabs and buttons it may not fit: better gone than "2 …"
                        opacity: truncated ? 0.0 : 1.0
                    }
                }
            }

            // Sliding Copy vs Move Segmented Switch
            Rectangle {
                visible: !shelfPage.clipTab
                height: 26
                width: 92
                radius: 13
                color: "#10ffffff"
                border.width: 1
                border.color: "#1affffff"

                readonly property bool isMove: (shelfPage.sh.dragMode || "copy") === "move"

                Rectangle {
                    x: parent.isMove ? 46 : 2
                    y: 2
                    width: 44
                    height: 22
                    radius: 11
                    color: parent.isMove ? (Backend.theme.orangeSoft || "#38ff9f0a") : (Backend.theme.hover || "#2c2c34")
                    border.width: 1
                    border.color: parent.isMove ? "#48ff9f0a" : "#22ffffff"

                    Behavior on x { NumberAnimation { duration: Motion.normal; easing.type: Easing.OutQuint } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }

                Row {
                    anchors.fill: parent
                    anchors.margins: 2

                    Item {
                        width: 44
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
                        width: 44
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
                visible: !shelfPage.clipTab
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
                visible: shelfPage.items.length > 0 && !shelfPage.clipTab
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
                visible: shelfPage.items.length > 1 && !shelfPage.clipTab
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
                visible: shelfPage.clipTab ? shelfPage.clips.length > 0 : shelfPage.items.length > 0
                pillHeight: 26
                hPad: 10
                fontSize: 11
                danger: shelfPage.confirmClear
                text: shelfPage.confirmClear ? "Clear all?" : "Clear"
                onClicked: {
                    if (shelfPage.confirmClear) {
                        shelfPage.confirmClear = false
                        clearResetTimer.stop()
                        Backend.dispatch(shelfPage.clipTab ? "clip:clear" : "shelf:clear")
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
            clip: true

            // ---- Files
            Item {
                id: filesLayer
                width: parent.width
                height: parent.height
                visible: opacity > 0.01
                opacity: shelfPage.clipTab ? 0.0 : 1.0
                x: shelfPage.clipTab ? -28 : 0
                Behavior on opacity { enabled: shelfPage.motion; NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic } }
                Behavior on x { enabled: shelfPage.motion; NumberAnimation { duration: Motion.slow; easing.type: Easing.OutCubic } }

    
                Rectangle {
                    anchors.fill: parent
                    anchors.bottomMargin: 4
                    visible: opacity > 0.01
                    opacity: shelfPage.items.length === 0 ? 1.0 : 0.0
                    Behavior on opacity { NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic } }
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
                                    NumberAnimation { from: 0; to: 3; duration: Motion.emphasis; easing.type: Easing.InOutSine }
                                    NumberAnimation { from: 3; to: 0; duration: Motion.emphasis; easing.type: Easing.InOutSine }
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
                            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Motion.normal; easing.type: Easing.OutCubic }
                            NumberAnimation { property: "scale"; from: 0.8; to: 1; duration: Motion.slow; easing.type: Motion.pop }
                        }
                    }
                    remove: Transition {
                        enabled: beats.animScale > 0.01
                        ParallelAnimation {
                            NumberAnimation { property: "opacity"; to: 0; duration: Motion.fast; easing.type: Easing.InCubic }
                            NumberAnimation { property: "scale"; to: 0.75; duration: Motion.normal; easing.type: Easing.InCubic }
                        }
                    }
                    displaced: Transition {
                        enabled: beats.animScale > 0.01
                        NumberAnimation { properties: "x,y"; duration: Motion.slow; easing.type: Easing.OutQuint }
                        NumberAnimation { property: "opacity"; to: 1; duration: Motion.fast }
                        NumberAnimation { property: "scale"; to: 1; duration: Motion.fast }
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
                            Behavior on y { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        }
    
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Behavior on border.color { ColorAnimation { duration: Motion.fast } }
    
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

            // ---- Clipboard: what you copied, newest first. Click pastes it into the app you were
            // in; drag one out as a file; the pin keeps it on the Shelf as a file.
            Item {
                id: clipLayer
                width: parent.width
                height: parent.height
                visible: opacity > 0.01
                opacity: shelfPage.clipTab ? 1.0 : 0.0
                x: shelfPage.clipTab ? 0 : 28
                Behavior on opacity { enabled: shelfPage.motion; NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic } }
                Behavior on x { enabled: shelfPage.motion; NumberAnimation { duration: Motion.slow; easing.type: Easing.OutCubic } }

                Rectangle {
                    anchors.fill: parent
                    anchors.bottomMargin: 4
                    visible: opacity > 0.01
                    opacity: shelfPage.clips.length === 0 ? 1.0 : 0.0
                    Behavior on opacity { NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic } }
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
                                glyph: "copy"
                                iconSize: 18
                                iconColor: Backend.theme.accent || "#0a84ff"
                            }
                        }
                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: "Copy some text"
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                            color: Backend.theme.text || "#f5f5f7"
                        }
                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: "It shows up here · kept in memory only"
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 11
                            color: Backend.theme.text3 || "#66f5f5f7"
                        }
                    }
                }

                ListView {
                    id: clipList
                    anchors.fill: parent
                    orientation: ListView.Horizontal
                    interactive: false
                    spacing: 8
                    clip: true
                    model: clipRows

                    add: Transition {
                        enabled: shelfPage.motion
                        ParallelAnimation {
                            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Motion.normal; easing.type: Easing.OutCubic }
                            NumberAnimation { property: "scale"; from: 0.8; to: 1; duration: Motion.slow; easing.type: Motion.pop }
                        }
                    }
                    remove: Transition {
                        enabled: shelfPage.motion
                        ParallelAnimation {
                            NumberAnimation { property: "opacity"; to: 0; duration: Motion.fast; easing.type: Easing.InCubic }
                            NumberAnimation { property: "scale"; to: 0.75; duration: Motion.normal; easing.type: Easing.InCubic }
                        }
                    }
                    move: Transition {
                        enabled: shelfPage.motion
                        NumberAnimation { properties: "x,y"; duration: Motion.slow; easing.type: Easing.OutQuint }
                    }
                    displaced: Transition {
                        enabled: shelfPage.motion
                        NumberAnimation { properties: "x,y"; duration: Motion.slow; easing.type: Easing.OutQuint }
                        NumberAnimation { property: "opacity"; to: 1; duration: Motion.fast }
                        NumberAnimation { property: "scale"; to: 1; duration: Motion.fast }
                    }

                    WheelHandler {
                        onWheel: function(event) {
                            clipList.contentX = Math.max(0, Math.min(Math.max(0, clipList.contentWidth - clipList.width), clipList.contentX - event.angleDelta.y * 0.6))
                            event.accepted = true
                        }
                    }

                    delegate: Rectangle {
                        id: clipCard
                        // a password (marked private by the app that copied it): dots until the eye
                        // is pressed; Rust only sends its text while revealed
                        readonly property bool secret: model.secret || false
                        readonly property bool shown: !secret || (model.revealed || false)
                        width: 150
                        height: 124
                        radius: 15
                        HoverHandler { id: clipHover }
                        readonly property bool hot: clipHover.hovered
                        color: hot ? "#1affffff" : "#0effffff"
                        border.width: 1
                        border.color: hot ? "#2affffff" : (index === 0 ? (Backend.theme.accentEdge || "#550a84ff") : "#16ffffff")
                        transform: Translate {
                            y: clipCard.hot ? -2.0 : 0.0
                            Behavior on y { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                        // the text (a password: dots, or the password itself while revealed)
                        Text {
                            x: 11
                            y: clipCard.secret ? 30 : 10
                            width: parent.width - 22
                            height: parent.height - (clipCard.secret ? 58 : 38)
                            text: model.text || ""
                            wrapMode: clipCard.shown ? Text.Wrap : Text.NoWrap
                            elide: Text.ElideRight
                            maximumLineCount: clipCard.secret ? 2 : 6
                            lineHeight: 1.05
                            font.family: clipCard.secret && clipCard.shown
                                ? (Backend.theme.monoFontFamily || "JetBrainsMono Nerd Font")
                                : (Backend.theme.fontFamily || "Segoe UI")
                            font.pixelSize: clipCard.shown ? 11 : 15
                            font.letterSpacing: clipCard.shown ? 0 : 1.5
                            color: Backend.theme.text || "#f5f5f7"
                        }

                        // password badge
                        Row {
                            visible: clipCard.secret
                            x: 11
                            y: 10
                            spacing: 5
                            FluentIcon {
                                anchors.verticalCenter: parent.verticalCenter
                                glyph: "lock"
                                iconSize: 11
                                iconColor: Backend.theme.orange || "#ff9f0a"
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: clipCard.shown ? "Password · visible" : "Password"
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                                color: Backend.theme.orange || "#ff9f0a"
                            }
                        }

                        Row {
                            anchors.left: parent.left
                            anchors.leftMargin: 11
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 8
                            spacing: 6
                            FluentIcon {
                                anchors.verticalCenter: parent.verticalCenter
                                glyph: "copy"
                                iconSize: 10
                                iconColor: clipCard.hot ? (Backend.theme.accent || "#0a84ff") : (Backend.theme.text3 || "#66f5f5f7")
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: clipCard.hot ? "Click to copy"
                                    : ((!clipCard.secret && (model.info || "").length > 0) ? model.info + " · " + (model.ago || "") : (model.ago || ""))
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 10
                                font.weight: clipCard.hot ? Font.DemiBold : Font.Normal
                                color: clipCard.hot ? (Backend.theme.accent || "#0a84ff") : (Backend.theme.text3 || "#66f5f5f7")
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            property point downPt: Qt.point(0, 0)
                            property bool dragged: false
                            onPressed: function(mouse) {
                                downPt = Qt.point(mouse.x, mouse.y)
                                dragged = false
                            }
                            onPositionChanged: function(mouse) {
                                // drag out as a .txt file (never a password)
                                if (!clipCard.secret && (mouse.buttons & Qt.LeftButton) && !dragged
                                        && (Math.abs(mouse.x - downPt.x) > 6 || Math.abs(mouse.y - downPt.y) > 6)) {
                                    dragged = true
                                    Backend.dispatch("clip:dragOut", model.id)
                                }
                            }
                            onClicked: {
                                if (!dragged) Backend.dispatch("clip:copy", model.id)
                            }
                        }

                        // show / hide a password · keep it on the Shelf as a file · forget it
                        Row {
                            visible: clipCard.hot || clipCard.secret
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 4
                            spacing: 3
                            z: 3
                            IconButton {
                                visible: clipCard.secret
                                size: 20
                                glyph: clipCard.shown ? "eye-off" : "eye"
                                iconSize: 11
                                normalBg: clipCard.shown ? (Backend.theme.orangeSoft || "#2eff9f0a") : (Backend.theme.surface || "#121216")
                                iconColor: clipCard.shown ? (Backend.theme.orange || "#ff9f0a") : (Backend.theme.text2 || "#99f5f5f7")
                                hoverBg: Backend.theme.orange || "#ff9f0a"
                                hoverIconColor: "#000000"
                                tooltipText: clipCard.shown ? "Hide" : "Show"
                                onClicked: Backend.dispatch("clip:reveal", model.id)
                            }
                            IconButton {
                                visible: !clipCard.secret && clipCard.hot
                                size: 20
                                glyph: "pin"
                                iconSize: 9
                                normalBg: Backend.theme.surface || "#121216"
                                hoverBg: Backend.theme.accent || "#0a84ff"
                                hoverIconColor: "#ffffff"
                                tooltipText: "Keep on the Shelf"
                                onClicked: Backend.dispatch("clip:toShelf", model.id)
                            }
                            IconButton {
                                visible: clipCard.hot
                                size: 20
                                glyph: "close"
                                iconSize: 9
                                normalBg: Backend.theme.surface || "#121216"
                                hoverBg: Backend.theme.red || "#ff453a"
                                hoverIconColor: "#ffffff"
                                tooltipText: "Forget"
                                onClicked: Backend.dispatch("clip:remove", model.id)
                            }
                        }
                    }
                }
            }
        }
    }
}
