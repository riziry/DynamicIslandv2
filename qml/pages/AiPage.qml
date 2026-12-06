import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Effects
import "../components"

Item {
    id: aiPage
    readonly property var a: Backend.ai || ({})
    readonly property var messages: a.messages || []
    readonly property var pendingImages: a.pendingImages || []
    readonly property bool busy: a.busy || false
    property string popupMode: "" // "" | "models" | "usage"

    CascadeBeats { id: beats; pageKey: "ai"; count: 3 }

    Connections {
        target: Backend
        function onFocusInputRequested(target) {
            if (target === "ai") {
                chatInput.forceActiveFocus()
            }
        }
    }

    // Glide to the newest message instead of jumping there
    function scrollToEnd(animate) {
        var target = Math.max(0, msgScroll.contentHeight - msgScroll.height)
        if (animate && Math.abs(target - msgScroll.contentY) > 2) {
            scrollAnim.to = target
            scrollAnim.restart()
        } else {
            scrollAnim.stop()
            msgScroll.contentY = target
        }
    }

    onMessagesChanged: Qt.callLater(function() { aiPage.scrollToEnd(aiPage.visible && beats.animScale > 0.01) })

    // While a reply streams in, stay pinned to the bottom unless the user scrolled up to read
    readonly property var streamBlocks: a.streamBlocks || []
    onStreamBlocksChanged: {
        if (msgScroll.contentY >= msgScroll.contentHeight - msgScroll.height - 48) {
            Qt.callLater(function() { aiPage.scrollToEnd(false) })
        }
    }

    NumberAnimation {
        id: scrollAnim
        target: msgScroll
        property: "contentY"
        duration: Motion.slow
        easing.type: Easing.OutCubic
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 14
        anchors.topMargin: 10
        anchors.bottomMargin: 6
        spacing: 6

        // 1. Header (Provider pills + Model & Method chips + Action icons)
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 5
            opacity: beats.beat(0)
            transform: Translate { y: beats.lift(0) }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                // Provider Switcher
                Rectangle {
                    implicitHeight: 28
                    implicitWidth: provRow.implicitWidth + 6
                    radius: 14
                    color: "#10ffffff"

                    Row {
                        id: provRow
                        anchors.centerIn: parent
                        spacing: 2

                        Repeater {
                            model: [
                                { id: "claude", label: "Claude", dot: "#d97757" },
                                { id: "gemini", label: "Gemini", dot: "#7b9cff" },
                                { id: "gpt", label: "GPT", dot: "#10a37f" }
                            ]

                            delegate: Rectangle {
                                readonly property bool active: (aiPage.a.provider || "claude") === modelData.id
                                height: 24
                                width: pRow.implicitWidth + 18
                                radius: 12
                                color: active ? (Backend.theme.hover || "#2c2c34") : "transparent"

                                Row {
                                    id: pRow
                                    anchors.centerIn: parent
                                    spacing: 5

                                    Rectangle {
                                        width: 7
                                        height: 7
                                        radius: 3.5
                                        color: modelData.dot
                                        anchors.verticalCenter: parent.verticalCenter
                                    }

                                    Text {
                                        text: modelData.label
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 12
                                        font.weight: active ? Font.DemiBold : Font.Medium
                                        color: active ? (Backend.theme.text || "#f5f5f7") : (Backend.theme.text2 || "#99f5f5f7")
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        aiPage.popupMode = ""
                                        Backend.dispatch("ai:setProvider", modelData.id)
                                    }
                                }
                            }
                        }
                    }
                }

                Item { Layout.fillWidth: true }

                // Action Buttons
                IconButton {
                    size: 28
                    glyph: "\uE8D7"
                    iconSize: 12
                    onClicked: Backend.dispatch("ai:signIn", aiPage.a.provider || "claude")
                }

                IconButton {
                    size: 28
                    glyph: "\uEC4A"
                    iconSize: 12
                    normalBg: aiPage.popupMode === "usage" ? (Backend.theme.hover || "#222228") : "transparent"
                    onClicked: {
                        if (aiPage.popupMode === "usage") {
                            aiPage.popupMode = ""
                        } else {
                            aiPage.popupMode = "usage"
                            Backend.dispatch("ai:fetchUsage")
                        }
                    }
                }

                IconButton {
                    size: 28
                    glyph: (Backend.island.aiBig || false) ? "\uE73F" : "\uE740"
                    iconSize: 12
                    onClicked: Backend.dispatch("ai:toggleBig")
                }

                IconButton {
                    size: 28
                    glyph: "\uE932"
                    iconSize: 12
                    onClicked: {
                        aiPage.popupMode = ""
                        Backend.dispatch("ai:newChat")
                    }
                }
            }

            // Model Selector Chip + Connection Method Chip
            Row {
                spacing: 6

                Rectangle {
                    height: 24
                    width: mdlRow.implicitWidth + 18
                    radius: 12
                    color: mChipMa.containsMouse ? (Backend.theme.hover || "#222228") : (Backend.theme.raised || "#17171b")

                    Row {
                        id: mdlRow
                        anchors.centerIn: parent
                        spacing: 5

                        Text {
                            text: aiPage.a.modelLabel || "Default model"
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 11
                            font.weight: Font.Medium
                            color: Backend.theme.text2 || "#99f5f5f7"
                            anchors.verticalCenter: parent.verticalCenter
                        }

                        FluentIcon {
                            glyph: "\uE70D"
                            iconSize: 8
                            iconColor: Backend.theme.text3 || "#66f5f5f7"
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }

                    MouseArea {
                        id: mChipMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (aiPage.popupMode === "models") {
                                aiPage.popupMode = ""
                            } else {
                                aiPage.popupMode = "models"
                                Backend.dispatch("ai:fetchModels")
                            }
                        }
                    }
                }

                Rectangle {
                    height: 24
                    width: methTxt.implicitWidth + 18
                    radius: 12
                    color: methMa.containsMouse ? (Backend.theme.hover || "#222228") : (Backend.theme.raised || "#17171b")

                    Text {
                        id: methTxt
                        anchors.centerIn: parent
                        text: aiPage.a.methodChip || "Auto · Browser"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        font.weight: Font.Medium
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }

                    MouseArea {
                        id: methMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Backend.dispatch("ai:cycleMethod")
                    }
                }
            }
        }

        // High Usage Banner (`>= 80%`)
        Rectangle {
            visible: (aiPage.a.usage && aiPage.a.usage.highWarn) || false
            Layout.fillWidth: true
            height: 24
            radius: 8
            color: Backend.theme.orangeSoft || "#2eff9f0a"

            Text {
                anchors.centerIn: parent
                text: "Approaching rate limit · click usage icon above for details"
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 11
                color: Backend.theme.orange || "#ff9f0a"
            }
        }

        // Error Banner
        Rectangle {
            visible: (aiPage.a.error || "").length > 0
            Layout.fillWidth: true
            height: errTxt.implicitHeight + 12
            radius: 10
            color: Backend.theme.redSoft || "#2eff453a"

            Text {
                id: errTxt
                anchors.fill: parent
                anchors.margins: 6
                text: aiPage.a.error || ""
                wrapMode: Text.WordWrap
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 12
                color: Backend.theme.red || "#ff453a"
            }
        }

        // 2. Message Thread / Empty State
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            opacity: beats.beat(1)
            transform: Translate { y: beats.lift(1) }

            // Empty State
            Column {
                anchors.centerIn: parent
                spacing: 8
                visible: aiPage.messages.length === 0 && !aiPage.busy
                width: parent.width - 16

                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 46
                    height: 46
                    radius: 23
                    color: aiPage.a.brandColor || "#d97757"

                    FluentIcon {
                        anchors.centerIn: parent
                        glyph: "\uE8BD"
                        iconSize: 20
                        iconColor: "#ffffff"
                    }
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: {
                        var nm = (aiPage.a.userName || "").trim()
                        var pv = aiPage.a.providerLabel || "Claude"
                        return (nm.length > 0 ? ("Hi " + nm + "! ") : "") + "Ask " + pv + " anything"
                    }
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                }

                // (Row, not Flow: a Flow lays its lines out from the left, so it can't sit centred)
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 6
                    visible: !(aiPage.a.configured || false)

                    PillButton {
                        pillHeight: 28
                        glyph: "\uE77B"
                        text: (aiPage.a.cliInstalled || false) ? "Sign in with browser" : "Install & sign in"
                        primary: true
                        onClicked: Backend.dispatch("ai:signIn", aiPage.a.provider || "claude")
                    }

                    PillButton {
                        pillHeight: 28
                        text: "Use an API key"
                        onClicked: Backend.dispatch("settings:open", "ai")
                    }
                }

                // Suggestion chips: two centred lines of two
                Column {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 6
                    visible: aiPage.a.configured || false

                    Repeater {
                        model: [
                            ["Summarize my clipboard", "Translate to English"],
                            ["Write a short email", "Explain like I'm 5"]
                        ]
                        delegate: Row {
                            required property var modelData
                            anchors.horizontalCenter: parent.horizontalCenter
                            spacing: 6

                            Repeater {
                                model: parent.modelData
                                delegate: PillButton {
                                    required property string modelData
                                    pillHeight: 26
                                    fontSize: 11
                                    hPad: 11
                                    text: modelData
                                    onClicked: {
                                        Backend.setKeyboardFocusAllowed(true, true)
                                        chatInput.text = modelData + " "
                                        chatInput.forceActiveFocus()
                                        chatInput.cursorPosition = chatInput.text.length
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Item {
                id: msgFadeMask
                anchors.fill: parent
                visible: false
                layer.enabled: true
                readonly property real edge: Math.min(0.45, 18 / Math.max(1, height))

                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: msgScroll.atYBeginning ? "#ffffffff" : "#00ffffff" }
                        GradientStop { position: msgFadeMask.edge; color: "#ffffffff" }
                        GradientStop { position: 1.0 - msgFadeMask.edge; color: "#ffffffff" }
                        GradientStop { position: 1.0; color: msgScroll.atYEnd ? "#ffffffff" : "#00ffffff" }
                    }
                }
            }

            // Conversation Scroll Area
            Flickable {
                id: msgScroll
                anchors.fill: parent
                // Soft fade where more conversation continues past the top / bottom edge
                layer.enabled: contentHeight > height + 1
                layer.effect: MultiEffect {
                    maskEnabled: true
                    maskSource: msgFadeMask
                    maskThresholdMin: 0.5
                    maskSpreadAtMin: 1.0
                }
                contentWidth: width
                contentHeight: msgCol.implicitHeight + 10
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                visible: aiPage.messages.length > 0 || aiPage.busy

                Column {
                    id: msgCol
                    width: msgScroll.width
                    spacing: 12

                    Repeater {
                        model: aiPage.messages.length
                        delegate: Item {
                            id: msgItem
                            // Keep this message's data until it really changes: the AI state is pushed ~15x/s
                            // while a reply streams, and rebinding every past message would re-render all of
                            // their Markdown on each chunk (and make the thread jump).
                            readonly property var src: aiPage.messages[index] || ({})
                            property var msg: ({})
                            property string sig: ""
                            function sigOf(m) {
                                return [m.role || "", m.content || "", m.modelLabel || "",
                                        (m.images || []).length, (m.blocks || []).length].join("␟")
                            }
                            function adopt() {
                                var s = sigOf(src)
                                if (s !== sig) { sig = s; msg = src }
                            }
                            onSrcChanged: adopt()
                            Component.onCompleted: adopt()
                            width: msgCol.width
                            readonly property bool isUser: msgItem.msg.role === "user"
                            implicitHeight: isUser ? userCol.implicitHeight : asstCol.implicitHeight

                            // User Bubble (Right-aligned)
                            Column {
                                id: userCol
                                visible: isUser
                                anchors.right: parent.right
                                spacing: 5

                                Flow {
                                    anchors.right: parent.right
                                    spacing: 4
                                    visible: (msgItem.msg.images || []).length > 0
                                    Repeater {
                                        model: msgItem.msg.images || []
                                        delegate: Rectangle {
                                            width: 84
                                            height: 84
                                            radius: 10
                                            clip: true
                                            color: Backend.theme.raised || "#17171b"
                                            RoundedImage {
                                                anchors.fill: parent
                                                radius: 10
                                                source: modelData
                                                fillMode: Image.PreserveAspectCrop
                                            }
                                        }
                                    }
                                }

                                Rectangle {
                                    anchors.right: parent.right
                                    width: Math.min(msgCol.width - 44, userTxt.implicitWidth + 24)
                                    height: userTxt.implicitHeight + 15
                                    radius: 15
                                    color: Backend.theme.accent || "#0a84ff"

                                    Text {
                                        id: userTxt
                                        x: 12
                                        y: 7
                                        width: Math.min(msgCol.width - 68, implicitWidth)
                                        text: msgItem.msg.content || ""
                                        wrapMode: Text.WordWrap
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 13
                                        color: Backend.theme.onAccent || "#ffffff"
                                    }
                                }
                            }

                            // Assistant Reply (Full-width Markdown)
                            Column {
                                id: asstCol
                                visible: !isUser
                                width: parent.width
                                spacing: 5
                                property bool copiedReply: false

                                HoverHandler { id: asstHover }

                                Timer {
                                    id: replyCopiedTimer
                                    interval: 1400
                                    onTriggered: asstCol.copiedReply = false
                                }

                                RowLayout {
                                    width: parent.width
                                    spacing: 6

                                    Rectangle {
                                        width: 16
                                        height: 16
                                        radius: 8
                                        color: msgItem.msg.brandColor || "#d97757"
                                        FluentIcon {
                                            anchors.centerIn: parent
                                            glyph: "\uE8BD"
                                            iconSize: 9
                                            iconColor: "#ffffff"
                                        }
                                    }

                                    Text {
                                        text: msgItem.msg.providerLabel || "Assistant"
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 11
                                        font.weight: Font.DemiBold
                                        color: Backend.theme.text2 || "#99f5f5f7"
                                        Layout.fillWidth: true
                                    }

                                    PillButton {
                                        visible: asstHover.hovered || asstCol.copiedReply
                                        pillHeight: 20
                                        fontSize: 10
                                        hPad: 9
                                        glyph: asstCol.copiedReply ? "check" : "copy"
                                        text: asstCol.copiedReply ? "Copied" : "Copy"
                                        onClicked: {
                                            Backend.copyText(msgItem.msg.content || "")
                                            asstCol.copiedReply = true
                                            replyCopiedTimer.restart()
                                        }
                                    }
                                }

                                MarkdownBlocks {
                                    width: parent.width
                                    blocks: msgItem.msg.blocks || []
                                }

                                Row {
                                    spacing: 4
                                    FluentIcon {
                                        glyph: "\uE950"
                                        iconSize: 10
                                        iconColor: Backend.theme.text3 || "#66f5f5f7"
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                    Text {
                                        text: msgItem.msg.modelLabel || ""
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 11
                                        color: Backend.theme.text3 || "#66f5f5f7"
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                }
                            }
                        }
                    }

                    // Active Streaming / Thinking Bubble
                    Column {
                        visible: aiPage.busy
                        width: msgCol.width
                        spacing: 6

                        Row {
                            id: thinkRow
                            readonly property bool thinking: aiPage.a.thinking || (aiPage.a.streamText || "").length === 0
                            spacing: 6

                            // Brand mark breathes while the model works
                            Rectangle {
                                width: 16
                                height: 16
                                radius: 8
                                color: aiPage.a.brandColor || "#d97757"
                                anchors.verticalCenter: parent.verticalCenter
                                SequentialAnimation on scale {
                                    running: aiPage.busy && aiPage.visible
                                    loops: Animation.Infinite
                                    NumberAnimation { from: 1.0; to: 0.78; duration: Motion.emphasis; easing.type: Easing.InOutSine }
                                    NumberAnimation { from: 0.78; to: 1.0; duration: Motion.emphasis; easing.type: Easing.InOutSine }
                                }
                                FluentIcon {
                                    anchors.centerIn: parent
                                    glyph: ""
                                    iconSize: 9
                                    iconColor: "#ffffff"
                                }
                            }
                            Text {
                                text: thinkRow.thinking
                                    ? ((aiPage.a.providerLabel || "AI") + " is thinking")
                                    : (aiPage.a.providerLabel || "AI")
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                color: Backend.theme.text2 || "#99f5f5f7"
                                anchors.verticalCenter: parent.verticalCenter
                            }
                            // Three dots that ripple left to right
                            Row {
                                visible: thinkRow.thinking
                                spacing: 3
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.verticalCenterOffset: 2
                                Repeater {
                                    model: 3
                                    delegate: Rectangle {
                                        width: 4
                                        height: 4
                                        radius: 2
                                        color: Backend.theme.text2 || "#99f5f5f7"
                                        opacity: 0.25
                                        SequentialAnimation on opacity {
                                            running: aiPage.busy && aiPage.visible
                                            loops: Animation.Infinite
                                            PauseAnimation { duration: Motion.ms(index * 150) }
                                            NumberAnimation { from: 0.25; to: 1.0; duration: Motion.slow; easing.type: Easing.OutSine }
                                            NumberAnimation { from: 1.0; to: 0.25; duration: Motion.slow; easing.type: Easing.InSine }
                                            PauseAnimation { duration: Motion.ms((2 - index) * 150 + 120) }
                                        }
                                    }
                                }
                            }
                        }

                        MarkdownBlocks {
                            visible: (aiPage.a.streamBlocks || []).length > 0
                            width: parent.width
                            blocks: aiPage.a.streamBlocks || []
                        }
                    }
                }
            }
        }

        // 3. Input Bar & Image Attachments
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: inputCol.implicitHeight + 10
            opacity: beats.beat(2)
            transform: Translate { y: beats.lift(2) }
            radius: 20
            color: Backend.theme.raised || "#17171b"
            border.width: chatInput.activeFocus ? 1.2 : 1
            border.color: chatInput.activeFocus
                ? (Backend.theme.accentEdge || "#730a84ff")
                : (Backend.theme.hairline || "#18ffffff")

            ColumnLayout {
                id: inputCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 5
                spacing: 4

                // Pending Photo Attachments Strip
                Flow {
                    visible: aiPage.pendingImages.length > 0
                    Layout.fillWidth: true
                    Layout.leftMargin: 6
                    spacing: 6

                    Repeater {
                        model: aiPage.pendingImages
                        delegate: Item {
                            width: 48
                            height: 48
                            Rectangle {
                                anchors.fill: parent
                                radius: 8
                                clip: true
                                color: Backend.theme.surface || "#0b0b0d"
                                RoundedImage {
                                    anchors.fill: parent
                                    radius: 8
                                    source: modelData.url || ""
                                    fillMode: Image.PreserveAspectCrop
                                }
                            }
                            IconButton {
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.margins: -3
                                size: 18
                                glyph: "\uE711"
                                iconSize: 8
                                normalBg: Backend.theme.surface || "#0b0b0d"
                                hoverBg: Backend.theme.red || "#ff453a"
                                onClicked: Backend.dispatch("ai:removeImage", modelData.idx)
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    IconButton {
                        size: 30
                        glyph: "\uE723"
                        iconSize: 13
                        onClicked: Backend.dispatch("ai:pickImages")
                    }

                    // Grows with the text up to 88 px, then scrolls (wheel / drag; follows the cursor).
                    ScrollView {
                        id: chatInputScroll
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.min(chatInput.implicitHeight, 88)
                        contentWidth: availableWidth
                        clip: true
                        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

                        TextArea {
                            id: chatInput
                            padding: 4
                            wrapMode: TextEdit.Wrap
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 13
                            color: Backend.theme.text || "#f5f5f7"
                            selectionColor: Backend.theme.accent || "#0a84ff"
                            placeholderText: "Ask anything…"
                            placeholderTextColor: Backend.theme.text3 || "#66f5f5f7"
                            background: null
                            onPressed: Backend.setKeyboardFocusAllowed(true, true)

                            Keys.onPressed: function(event) {
                                if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && !(event.modifiers & Qt.ShiftModifier)) {
                                    event.accepted = true
                                    if (!aiPage.busy && (chatInput.text.trim().length > 0 || aiPage.pendingImages.length > 0)) {
                                        var msg = chatInput.text
                                        chatInput.text = ""
                                        Backend.dispatch("ai:send", msg)
                                    }
                                }
                            }
                        }
                    }

                    IconButton {
                        size: 30
                        glyph: aiPage.busy ? "\uE71A" : "\uE724"
                        iconSize: 12
                        normalBg: (aiPage.busy || chatInput.text.trim().length > 0 || aiPage.pendingImages.length > 0)
                            ? (Backend.theme.accent || "#0a84ff")
                            : "transparent"
                        iconColor: (aiPage.busy || chatInput.text.trim().length > 0 || aiPage.pendingImages.length > 0)
                            ? (Backend.theme.onAccent || "#ffffff")
                            : (Backend.theme.text3 || "#66f5f5f7")
                        onClicked: {
                            if (aiPage.busy) {
                                Backend.dispatch("ai:cancel")
                            } else if (chatInput.text.trim().length > 0 || aiPage.pendingImages.length > 0) {
                                var msg = chatInput.text
                                chatInput.text = ""
                                Backend.dispatch("ai:send", msg)
                            }
                        }
                    }
                }
            }
        }
    }

    // Backdrop click to dismiss popups
    MouseArea {
        anchors.fill: parent
        visible: aiPage.popupMode !== ""
        onClicked: aiPage.popupMode = ""
    }

    // Floating Models / Usage Popup Card
    Rectangle {
        visible: aiPage.popupMode !== ""
        x: 14
        y: 64
        width: 256
        height: Math.min(280, popCol.implicitHeight + 18)
        radius: 14
        color: Backend.theme.surface || "#0b0b0d"
        border.width: 1
        border.color: Backend.theme.hairline || "#24ffffff"
        z: 20

        Column {
            id: popCol
            width: parent.width - 16
            x: 8
            y: 9
            spacing: 4

            // Models Popup
            Repeater {
                model: aiPage.popupMode === "models" ? (aiPage.a.models || []) : []
                delegate: Rectangle {
                    width: popCol.width
                    height: 30
                    radius: 8
                    color: mdlItemMa.containsMouse ? (Backend.theme.hover || "#222228") : "transparent"

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        Text {
                            text: modelData.label || ""
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 12
                            font.weight: modelData.selected ? Font.DemiBold : Font.Normal
                            color: Backend.theme.text || "#f5f5f7"
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                        }
                        FluentIcon {
                            visible: modelData.selected || false
                            glyph: "\uE73E"
                            iconSize: 11
                            iconColor: Backend.theme.accent || "#0a84ff"
                        }
                    }
                    MouseArea {
                        id: mdlItemMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            Backend.dispatch("ai:setModel", modelData.id)
                            aiPage.popupMode = ""
                        }
                    }
                }
            }

            Rectangle {
                visible: aiPage.popupMode === "models"
                width: popCol.width
                height: 28
                radius: 8
                color: Backend.theme.raised || "#17171b"

                TextInput {
                    id: customMdlInput
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    verticalAlignment: TextInput.AlignVCenter
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 12
                    color: Backend.theme.text || "#f5f5f7"
                    clip: true
                    Text {
                        visible: customMdlInput.text.length === 0
                        anchors.verticalCenter: parent.verticalCenter
                        text: "Custom model id… (Enter)"
                        font: customMdlInput.font
                        color: Backend.theme.text3 || "#66f5f5f7"
                    }
                    onAccepted: {
                        Backend.dispatch("ai:setModel", text)
                        text = ""
                        aiPage.popupMode = ""
                    }
                }
            }

            // Usage Popup
            Column {
                visible: aiPage.popupMode === "usage"
                width: popCol.width
                spacing: 8

                Text {
                    text: (aiPage.a.providerLabel || "AI") + ((aiPage.a.usage && aiPage.a.usage.plan) ? (" · " + aiPage.a.usage.plan) : "")
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                }

                Repeater {
                    model: (aiPage.a.usage && aiPage.a.usage.windows) ? aiPage.a.usage.windows : []
                    delegate: Column {
                        width: popCol.width
                        spacing: 3

                        RowLayout {
                            width: parent.width
                            Text {
                                text: modelData.label || ""
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 11
                                color: Backend.theme.text || "#f5f5f7"
                                Layout.fillWidth: true
                            }
                            Text {
                                text: (modelData.percent || 0) + "%"
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                color: modelData.warn ? (Backend.theme.orange || "#ff9f0a") : (Backend.theme.text2 || "#99f5f5f7")
                            }
                        }

                        Rectangle {
                            width: parent.width
                            height: 5
                            radius: 2.5
                            color: Backend.theme.raised || "#17171b"
                            Rectangle {
                                width: parent.width * Math.max(0, Math.min(1, (modelData.percent || 0) / 100.0))
                                height: parent.height
                                radius: parent.radius
                                color: modelData.warn ? (Backend.theme.orange || "#ff9f0a") : (Backend.theme.accent || "#0a84ff")
                            }
                        }

                        Text {
                            visible: ((modelData.detail || "") + (modelData.resetText || "")).length > 0
                            text: (modelData.detail || "") + ((modelData.resetText || "").length > 0 ? (" · " + modelData.resetText) : "")
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 10
                            color: Backend.theme.text3 || "#66f5f5f7"
                        }
                    }
                }

                Text {
                    visible: (aiPage.a.usage && aiPage.a.usage.note || "").length > 0
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: (aiPage.a.usage && aiPage.a.usage.note) || ""
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 11
                    color: Backend.theme.text2 || "#99f5f5f7"
                }

                PillButton {
                    visible: (aiPage.a.usage && aiPage.a.usage.url || "").length > 0
                    pillHeight: 26
                    fontSize: 11
                    glyph: "globe"
                    text: "Open usage dashboard"
                    onClicked: {
                        Backend.dispatch("ai:openUrl", aiPage.a.usage.url)
                        aiPage.popupMode = ""
                    }
                }
            }
        }
    }
}
