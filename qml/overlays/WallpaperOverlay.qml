import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../components"

Item {
    id: wallView
    readonly property var w: Backend.wallpapers || ({})
    readonly property bool isOnline: (w.tab || "local") === "online"
    readonly property var localItems: w.localItems || []
    readonly property var onlineItems: w.onlineItems || []
    readonly property string cats: w.cats || "111"
    readonly property string pbits: w.purityBits || "100"
    readonly property string curProvider: w.onlineProvider || "wallhaven"
    readonly property string errText: w.error || ""
    readonly property bool isLoading: w.loading || false

    onCurProviderChanged: {
        wallSearchInput.text = w.query || ""
        gridScroll.contentY = 0
    }

    onIsOnlineChanged: {
        gridScroll.contentY = 0
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 16
        anchors.topMargin: 14
        anchors.bottomMargin: 10
        spacing: 8

        // Header Row
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Text {
                    text: "Wallpapers"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                }

                Item {
                    Layout.fillWidth: true
                    height: 16

                    Row {
                        id: subFolderRow
                        spacing: 4
                        anchors.verticalCenter: parent.verticalCenter

                        Text {
                            text: wallView.isOnline
                                ? ("From " + (wallView.w.onlineProviderLabel || "Wallhaven") + "  ·  saves to " + (wallView.w.folder || ""))
                                : ((wallView.w.localCount || 0) + " images  ·  " + (wallView.w.folder || ""))
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 11
                            color: folderMa.containsMouse ? (Backend.theme.text || "#f5f5f7") : (Backend.theme.text2 || "#99f5f5f7")
                            elide: Text.ElideMiddle
                            width: Math.min(310, implicitWidth)
                        }
                        FluentIcon {
                            glyph: "folder"
                            iconSize: 10
                            iconColor: Backend.theme.text3 || "#77f5f5f7"
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }

                    MouseArea {
                        id: folderMa
                        width: subFolderRow.implicitWidth
                        height: parent.height
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Backend.dispatch("wall:browseFolder")
                    }
                }
            }

            SegmentedControl {
                model: ["Local", "Online"]
                segWidth: 66
                segHeight: 30
                currentIndex: wallView.isOnline ? 1 : 0
                onSelected: function(idx) {
                    Backend.dispatch("wall:setTab", idx === 1 ? "online" : "local")
                }
            }

            PillButton {
                pillHeight: 30
                hPad: 11
                glyph: "maximize"
                text: wallView.w.fitLabel || "Fill"
                onClicked: Backend.dispatch("wall:cycleFit")
            }

            IconButton {
                visible: !wallView.isOnline
                size: 30
                glyph: "shuffle"
                iconSize: 13
                normalBg: "#12ffffff"
                border.width: 1
                border.color: "#18ffffff"
                onClicked: Backend.dispatch("wall:shuffleLocal")
            }

            IconButton {
                size: 30
                glyph: "folder"
                iconSize: 13
                normalBg: "#12ffffff"
                border.width: 1
                border.color: "#18ffffff"
                onClicked: Backend.dispatch("wall:openFolder")
            }

            IconButton {
                size: 30
                glyph: "close"
                iconSize: 12
                normalBg: "#12ffffff"
                border.width: 1
                border.color: "#18ffffff"
                onClicked: Backend.dispatch("island:collapse")
            }
        }

        // Online Controls Bar (Providers, Sorts, Search, Wallhaven Chips)
        ColumnLayout {
            visible: wallView.isOnline
            Layout.fillWidth: true
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                SegmentedControl {
                    model: wallView.w.onlineProviders || []
                    segWidth: 78
                    segHeight: 28
                    currentIndex: {
                        var list = wallView.w.onlineProviders || []
                        for (var i = 0; i < list.length; ++i) {
                            if (list[i].id === wallView.curProvider) return i
                        }
                        return 0
                    }
                    onSelected: function(idx) {
                        var list = wallView.w.onlineProviders || []
                        if (idx < list.length) Backend.dispatch("wall:setProvider", list[idx].id)
                    }
                }

                Item { Layout.fillWidth: true }

                SegmentedControl {
                    model: wallView.w.onlineSorts || ["Top"]
                    segWidth: 58
                    segHeight: 28
                    opacity: ((wallView.w.query || "").trim().length > 0) ? 0.42 : 1.0
                    enabled: (wallView.w.query || "").trim().length === 0
                    currentIndex: Math.max(0, Math.min(((wallView.w.onlineSorts || ["Top"]).length - 1), wallView.w.onlineSort || 0))
                    onSelected: function(idx) {
                        Backend.dispatch("wall:setSort", idx)
                    }
                }

                IconButton {
                    size: 28
                    glyph: "refresh"
                    iconSize: 12
                    normalBg: "#12ffffff"
                    border.width: 1
                    border.color: "#18ffffff"
                    onClicked: Backend.dispatch("wall:retryOnline")
                }
            }

            // Search Input + Wallhaven Category & Purity Filter Row
            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                visible: wallView.w.searchable || false

                Rectangle {
                    Layout.fillWidth: true
                    height: 30
                    radius: 15
                    color: wallSearchInput.activeFocus ? "#18ffffff" : "#10ffffff"
                    border.width: 1
                    border.color: wallSearchInput.activeFocus
                        ? (Backend.theme.accentEdge || "#730a84ff")
                        : "#1affffff"

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 11
                        anchors.rightMargin: 4
                        spacing: 6

                        FluentIcon {
                            glyph: "search"
                            iconSize: 12
                            iconColor: wallSearchInput.activeFocus
                                ? (Backend.theme.accent || "#0a84ff")
                                : (Backend.theme.text3 || "#77f5f5f7")
                        }

                        TextInput {
                            id: wallSearchInput
                            Layout.fillWidth: true
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 12
                            color: Backend.theme.text || "#f5f5f7"
                            selectionColor: Backend.theme.accent || "#0a84ff"
                            clip: true
                            Text {
                                visible: wallSearchInput.text.length === 0
                                text: wallView.curProvider === "konachan"
                                    ? "Search anime tags (e.g. scenery, sky)…"
                                    : "Search Wallhaven (e.g. cyberpunk, mountains)…"
                                font: wallSearchInput.font
                                color: Backend.theme.text3 || "#66f5f5f7"
                            }
                            onAccepted: {
                                gridScroll.contentY = 0
                                Backend.dispatch("wall:search", text)
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.IBeamCursor
                                onPressed: function(mouse) {
                                    Backend.setKeyboardFocusAllowed(true, true)
                                    mouse.accepted = false
                                }
                            }
                        }

                        IconButton {
                            visible: wallSearchInput.text.length > 0 || (wallView.w.query || "").length > 0
                            size: 22
                            glyph: "close"
                            iconSize: 9
                            onClicked: {
                                wallSearchInput.text = ""
                                gridScroll.contentY = 0
                                Backend.dispatch("wall:search", "")
                            }
                        }

                        PillButton {
                            visible: wallSearchInput.text.trim() !== (wallView.w.query || "").trim()
                            pillHeight: 22
                            hPad: 9
                            fontSize: 10
                            text: "Go"
                            primary: true
                            onClicked: {
                                gridScroll.contentY = 0
                                Backend.dispatch("wall:search", wallSearchInput.text)
                            }
                        }
                    }
                }

                // Wallhaven Category & Purity Chips inline when Wallhaven is active
                Row {
                    visible: wallView.curProvider === "wallhaven"
                    spacing: 4

                    Repeater {
                        model: ["Gen", "Anime", "Ppl"]
                        delegate: PillButton {
                            pillHeight: 26
                            fontSize: 10
                            hPad: 8
                            text: modelData
                            primary: wallView.cats.charAt(index) === "1"
                            onClicked: Backend.dispatch("wall:toggleCat", index)
                        }
                    }

                    Rectangle {
                        width: 1
                        height: 16
                        color: "#22ffffff"
                        anchors.verticalCenter: parent.verticalCenter
                    }

                    Repeater {
                        model: ["SFW", "Sketchy", "NSFW"]
                        delegate: PillButton {
                            pillHeight: 26
                            fontSize: 10
                            hPad: 8
                            text: modelData
                            primary: wallView.pbits.charAt(index) === "1" && index < 2
                            danger: wallView.pbits.charAt(index) === "1" && index === 2
                            onClicked: Backend.dispatch("wall:togglePurity", index)
                        }
                    }
                }
            }
        }

        // Gallery Area (Error/Empty Card OR 3-Column Non-Destructive Tile Grid)
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            // Error / Empty Online Card with Retry / Settings Button
            Rectangle {
                anchors.centerIn: parent
                width: Math.min(460, parent.width - 24)
                height: 132
                radius: 16
                color: "#10ffffff"
                border.width: 1
                border.color: "#1effffff"
                visible: wallView.isOnline && !wallView.isLoading && wallView.onlineItems.length === 0
                z: 5

                Column {
                    anchors.centerIn: parent
                    spacing: 8
                    width: parent.width - 32

                    FluentIcon {
                        anchors.horizontalCenter: parent.horizontalCenter
                        glyph: wallView.errText.length > 0 ? "info" : "wallpaper"
                        iconSize: 22
                        iconColor: wallView.errText.length > 0
                            ? (Backend.theme.orange || "#ff9f0a")
                            : (Backend.theme.text3 || "#77f5f5f7")
                    }

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        text: wallView.errText.length > 0
                            ? wallView.errText
                            : "No wallpapers matched this filter."
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 12
                        font.weight: Font.Medium
                        color: Backend.theme.text || "#f5f5f7"
                    }

                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 8

                        PillButton {
                            pillHeight: 28
                            hPad: 14
                            fontSize: 11
                            glyph: "refresh"
                            text: "Retry"
                            primary: true
                            onClicked: Backend.dispatch("wall:retryOnline")
                        }

                        PillButton {
                            visible: wallView.errText.indexOf("API key") >= 0
                            pillHeight: 28
                            hPad: 12
                            fontSize: 11
                            glyph: "settings"
                            text: "Open Settings"
                            onClicked: Backend.dispatch("settings:open", "launcher")
                        }
                    }
                }
            }

            // Empty Local Folder State
            Rectangle {
                anchors.centerIn: parent
                width: Math.min(420, parent.width - 24)
                height: 120
                radius: 16
                color: "#10ffffff"
                border.width: 1
                border.color: "#1affffff"
                visible: !wallView.isOnline && wallView.localItems.length === 0
                z: 5

                Column {
                    anchors.centerIn: parent
                    spacing: 8

                    FluentIcon {
                        anchors.horizontalCenter: parent.horizontalCenter
                        glyph: "folder"
                        iconSize: 22
                        iconColor: Backend.theme.text3 || "#77f5f5f7"
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "No images in this folder yet"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        color: Backend.theme.text || "#f5f5f7"
                    }

                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 8

                        PillButton {
                            pillHeight: 26
                            fontSize: 11
                            glyph: "folder"
                            text: "Choose folder"
                            onClicked: Backend.dispatch("wall:browseFolder")
                        }

                        PillButton {
                            pillHeight: 26
                            fontSize: 11
                            primary: true
                            text: "Browse Online"
                            onClicked: Backend.dispatch("wall:setTab", "online")
                        }
                    }
                }
            }

            Flickable {
                id: gridScroll
                anchors.fill: parent
                contentWidth: width
                contentHeight: gridFlow.implicitHeight + 12
                clip: true

                onContentYChanged: {
                    if (wallView.isOnline && (wallView.w.hasMore || false) && !wallView.isLoading) {
                        if (contentY + height > contentHeight - 180) {
                            Backend.dispatch("wall:loadMore")
                        }
                    }
                }

                Flow {
                    id: gridFlow
                    width: gridScroll.width
                    spacing: 8

                    // Skeleton Shimmer Cards while initial online list is loading
                    Repeater {
                        model: (wallView.isOnline && wallView.isLoading && wallView.onlineItems.length === 0) ? 6 : 0
                        delegate: Rectangle {
                            width: Math.floor((gridFlow.width - 16) / 3)
                            height: 114
                            radius: 13
                            color: "#12ffffff"
                            border.width: 1
                            border.color: "#18ffffff"

                            SequentialAnimation on opacity {
                                running: true
                                loops: Animation.Infinite
                                NumberAnimation { from: 0.45; to: 0.9; duration: Motion.emphasis; easing.type: Easing.InOutSine }
                                NumberAnimation { from: 0.9; to: 0.45; duration: Motion.emphasis; easing.type: Easing.InOutSine }
                            }

                            FluentIcon {
                                anchors.centerIn: parent
                                glyph: "wallpaper"
                                iconSize: 18
                                iconColor: "#33ffffff"
                            }
                        }
                    }

                    // 1. Local Tiles (Integer count model so delegates never destroy mid-click!)
                    Repeater {
                        model: wallView.isOnline ? 0 : wallView.localItems.length
                        delegate: Rectangle {
                            readonly property var itemData: wallView.localItems[index] || ({})
                            readonly property string thumbSrc: itemData.thumbUrl || ""
                            readonly property bool isCur: itemData.isCurrent || false

                            width: Math.floor((gridFlow.width - 16) / 3)
                            height: 114
                            radius: 13
                            color: "#12ffffff"
                            border.width: isCur ? 2 : 1
                            border.color: isCur
                                ? (Backend.theme.accent || "#0a84ff")
                                : (locMa.containsMouse ? "#32ffffff" : "#18ffffff")
                            clip: true
                            scale: locMa.pressed ? 0.97 : (locMa.containsMouse ? 1.02 : 1.0)
                            Behavior on scale { NumberAnimation { duration: Motion.fast; easing.type: Motion.pop } }

                            FluentIcon {
                                anchors.centerIn: parent
                                visible: thumbSrc.length === 0
                                glyph: "wallpaper"
                                iconSize: 18
                                iconColor: "#30ffffff"
                            }

                            RoundedImage {
                                anchors.fill: parent
                                radius: 13
                                source: thumbSrc
                                fillMode: Image.PreserveAspectCrop
                                visible: thumbSrc.length > 0
                                cache: false
                                opacity: status === Image.Ready ? 1.0 : 0.0
                                Behavior on opacity { NumberAnimation { duration: Motion.normal } }
                            }

                            // tile outline drawn above the thumbnail (the tile's own border sits underneath it)
                            Rectangle {
                                anchors.fill: parent
                                radius: 13
                                color: "transparent"
                                border.width: parent.border.width
                                border.color: parent.border.color
                            }

                            Rectangle {
                                visible: isCur
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.margins: 6
                                height: 22
                                width: activeWallRow.implicitWidth + 14
                                radius: 11
                                color: Backend.theme.accent || "#0a84ff"

                                Row {
                                    id: activeWallRow
                                    anchors.centerIn: parent
                                    spacing: 4
                                    FluentIcon {
                                        glyph: "check"
                                        iconSize: 10
                                        strokeWeight: 2.5
                                        iconColor: Backend.theme.onAccent || "#ffffff"
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                    Text {
                                        text: "Active"
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 10
                                        font.weight: Font.Bold
                                        color: Backend.theme.onAccent || "#ffffff"
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                }
                            }

                            MouseArea {
                                id: locMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (itemData.path) {
                                        Backend.dispatch("wall:applyLocal", { path: itemData.path, close: false })
                                    }
                                }
                                onDoubleClicked: {
                                    if (itemData.path) {
                                        Backend.dispatch("wall:applyLocal", { path: itemData.path, close: true })
                                    }
                                }
                            }
                        }
                    }

                    // 2. Online Tiles (Integer count model so delegates NEVER destroy while thumbnails stream!)
                    Repeater {
                        model: wallView.isOnline ? wallView.onlineItems.length : 0
                        delegate: Rectangle {
                            readonly property var itemData: wallView.onlineItems[index] || ({})
                            readonly property string thumbSrc: itemData.thumbUrl || ""
                            readonly property string blurSrc: itemData.blurUrl || thumbSrc
                            readonly property bool isNsfw: itemData.nsfw || false
                            readonly property bool isDl: itemData.downloading || false
                            readonly property real dlProg: itemData.progress !== undefined ? itemData.progress : 0.0
                            readonly property bool showBlur: isNsfw && (wallView.w.blurNsfw || false) && !onMa.containsMouse

                            width: Math.floor((gridFlow.width - 16) / 3)
                            height: 114
                            radius: 13
                            color: "#12ffffff"
                            border.width: 1
                            border.color: onMa.containsMouse ? "#38ffffff" : "#18ffffff"
                            clip: true
                            scale: onMa.pressed ? 0.97 : (onMa.containsMouse ? 1.02 : 1.0)
                            Behavior on scale { NumberAnimation { duration: Motion.fast; easing.type: Motion.pop } }

                            // Placeholder shimmer while thumbnail downloads
                            FluentIcon {
                                anchors.centerIn: parent
                                visible: thumbSrc.length === 0
                                glyph: "wallpaper"
                                iconSize: 18
                                iconColor: "#30ffffff"
                            }

                            RoundedImage {
                                anchors.fill: parent
                                radius: 13
                                source: showBlur ? blurSrc : thumbSrc
                                fillMode: Image.PreserveAspectCrop
                                visible: thumbSrc.length > 0
                                cache: false
                                opacity: status === Image.Ready ? 1.0 : 0.0
                                Behavior on opacity { NumberAnimation { duration: Motion.normal; easing.type: Easing.OutCubic } }
                            }

                            Rectangle {
                                anchors.fill: parent
                                radius: 13
                                color: "transparent"
                                border.width: parent.border.width
                                border.color: parent.border.color
                            }

                            // NSFW Badge
                            Rectangle {
                                visible: isNsfw
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.margins: 6
                                height: 18
                                width: 42
                                radius: 9
                                color: Backend.theme.red || "#ff453a"
                                Text {
                                    anchors.centerIn: parent
                                    text: "NSFW"
                                    font.family: Backend.theme.fontFamily || "Segoe UI"
                                    font.pixelSize: 9
                                    font.weight: Font.Bold
                                    color: "#ffffff"
                                }
                            }

                            // Hover Footer Bar (Resolution + Click Hint)
                            Rectangle {
                                visible: onMa.containsMouse && !isDl
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                height: 24
                                gradient: Gradient {
                                    GradientStop { position: 0.0; color: "transparent" }
                                    GradientStop { position: 1.0; color: "#cc000000" }
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8

                                    Text {
                                        text: itemData.res || ""
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 10
                                        font.weight: Font.DemiBold
                                        color: "#e6ffffff"
                                        Layout.fillWidth: true
                                    }

                                    Text {
                                        text: "Apply"
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 10
                                        font.weight: Font.Bold
                                        color: Backend.theme.accent || "#0a84ff"
                                    }
                                }
                            }

                            // Active Download Scrim + Progress Ring
                            Rectangle {
                                visible: isDl
                                anchors.fill: parent
                                color: "#aa000000"

                                Column {
                                    anchors.centerIn: parent
                                    spacing: 4

                                    ProgressRing {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        width: 34
                                        height: 34
                                        strokeWidth: 3.2
                                        progress: Math.max(0.12, dlProg)
                                        ringColor: Backend.theme.accent || "#0a84ff"
                                    }

                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: "Downloading…"
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 10
                                        font.weight: Font.DemiBold
                                        color: "#ffffff"
                                    }
                                }
                            }

                            MouseArea {
                                id: onMa
                                anchors.fill: parent
                                hoverEnabled: true
                                acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                                cursorShape: Qt.PointingHandCursor
                                onClicked: function(mouse) {
                                    if (mouse.button === Qt.MiddleButton && (itemData.pageUrl || "").length > 0) {
                                        Backend.dispatch("wall:openPage", itemData.pageUrl)
                                    } else if (mouse.button === Qt.RightButton) {
                                        Backend.dispatch("wall:downloadOnline", { idx: index, apply: false })
                                    } else {
                                        Backend.dispatch("wall:downloadOnline", { idx: index, apply: true })
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Bottom Status Strip
        RowLayout {
            Layout.fillWidth: true
            visible: wallView.isLoading || (wallView.errText.length > 0 && wallView.onlineItems.length > 0) || wallView.isOnline

            Text {
                text: {
                    if (wallView.isLoading) return "Fetching wallpapers from " + (wallView.w.onlineProviderLabel || "provider") + "…"
                    if (wallView.errText.length > 0) return wallView.errText
                    if (wallView.isOnline) return "Left-click to download & apply  ·  Right-click to save  ·  Middle-click for source"
                    return ""
                }
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 10
                color: wallView.errText.length > 0
                    ? (Backend.theme.orange || "#ff9f0a")
                    : (Backend.theme.text3 || "#66f5f5f7")
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
        }
    }
}
