import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import "components"

Window {
    id: settingsWin
    readonly property var s: Backend.settings || ({})
    readonly property var winState: Backend.windows || ({})
    readonly property var upd: winState.updater || ({})

    // Starts at the section Settings was opened at; after that it is local (sidebar clicks) unless
    // the backend asks for a different section (see onWindowsChanged).
    property string currentSection: "general"
    // the section the backend asked for last
    property string requestedSection: ""
    property string searchQuery: ""
    property string recordingHotkeyId: ""
    property int logoTaps: 0
    property real secEnter: 1.0

    onCurrentSectionChanged: {
        pageScroll.contentY = 0
        secAnim.restart()
    }

    NumberAnimation {
        id: secAnim
        target: settingsWin
        property: "secEnter"
        from: 0.0
        to: 1.0
        duration: 240
        easing.type: Easing.OutQuint
    }

    width: Math.min(900, Screen.desktopAvailableWidth - 40)
    height: Math.min(660, Screen.desktopAvailableHeight - 40)
    x: Math.round((Screen.width - width) * 0.5)
    y: Math.round((Screen.height - height) * 0.5)
    visible: winState.settingsOpen || false
    color: "transparent"
    title: "Dynamic Island Settings"
    flags: Qt.FramelessWindowHint | Qt.Window
    // Loaded by a Loader with no window of its own: without this, Qt 6.7+ makes the Loader
    // the transient parent and defers showing this window forever.
    transientParent: null

    function openAtRequestedSection() {
        requestedSection = winState.settingsSection || "general"
        currentSection = requestedSection
    }

    Component.onCompleted: openAtRequestedSection()

    onVisibleChanged: {
        if (visible) {
            Backend.registerAuxWindow("settings", settingsWin)
            openAtRequestedSection()
            settingsWin.requestActivate()
        } else {
            recordingHotkeyId = ""
        }
    }

    Connections {
        target: Backend
        // Follow the backend only when it asks for a *different* section than last time (a hotkey,
        // IPC, "open Settings at…"). The windows data is re-sent for unrelated reasons too (the
        // updater reports its progress while About checks for updates), and following every re-send
        // threw people out of the section they had just clicked.
        function onWindowsChanged() {
            var sec = Backend.windows.settingsSection || ""
            if (!sec || sec === settingsWin.requestedSection) return
            settingsWin.requestedSection = sec
            if (sec !== settingsWin.currentSection && settingsWin.searchQuery.length === 0) {
                settingsWin.currentSection = sec
            }
        }
        function onSettingsSearchRequested(q) {
            settingsSearchInput.text = q
            settingsSearchInput.forceActiveFocus()
        }
    }

    function setField(key, val) {
        Backend.dispatch("settings:set", { key: key, value: val })
    }

    function showSec(secKey, keywords) {
        var q = searchQuery.trim().toLowerCase()
        if (q.length === 0) return currentSection === secKey
        var terms = q.split(/\s+/)
        var hay = (secKey + " " + keywords).toLowerCase()
        for (var i = 0; i < terms.length; ++i) {
            if (hay.indexOf(terms[i]) < 0) return false
        }
        return true
    }

    function formatQtHotkey(event) {
        var mods = []
        if (event.modifiers & Qt.ControlModifier) mods.push("Ctrl")
        if (event.modifiers & Qt.AltModifier) mods.push("Alt")
        if (event.modifiers & Qt.ShiftModifier) mods.push("Shift")
        if (event.modifiers & Qt.MetaModifier) mods.push("Win")
        if (mods.length === 0) return ""

        var k = event.key
        if (k === Qt.Key_Control || k === Qt.Key_Alt || k === Qt.Key_Shift || k === Qt.Key_Meta) return ""
        var keyName = ""
        if (k >= Qt.Key_A && k <= Qt.Key_Z) keyName = String.fromCharCode(k)
        else if (k >= Qt.Key_0 && k <= Qt.Key_9) keyName = String.fromCharCode(k)
        else if (k >= Qt.Key_F1 && k <= Qt.Key_F12) keyName = "F" + (k - Qt.Key_F1 + 1)
        else if (k === Qt.Key_Space) keyName = "Space"
        else if (k === Qt.Key_Tab) keyName = "Tab"
        else if (k === Qt.Key_Return || k === Qt.Key_Enter) keyName = "Enter"
        else if (k === Qt.Key_Up) keyName = "Up"
        else if (k === Qt.Key_Down) keyName = "Down"
        else if (k === Qt.Key_Left) keyName = "Left"
        else if (k === Qt.Key_Right) keyName = "Right"
        else if (k === Qt.Key_Slash) keyName = "/"
        else if (k === Qt.Key_Minus) keyName = "-"
        else if (k === Qt.Key_Equal) keyName = "="
        if (keyName === "") return ""
        mods.push(keyName)
        return mods.join("+")
    }

    Timer {
        id: logoCoolTimer
        interval: 1500
        onTriggered: settingsWin.logoTaps = 0
    }

    // Outer Rounded Window Frame
    Rectangle {
        id: shell
        anchors.fill: parent
        radius: 16
        color: Backend.theme.surface || "#0e0e12"
        border.width: 1
        border.color: Backend.theme.hairline || "#22ffffff"
        clip: true
        focus: true

        Keys.onPressed: function(event) {
            if (settingsWin.recordingHotkeyId !== "") {
                event.accepted = true
                if (event.key === Qt.Key_Escape) {
                    settingsWin.recordingHotkeyId = ""
                    return
                }
                if (event.key === Qt.Key_Backspace || event.key === Qt.Key_Delete) {
                    Backend.dispatch("settings:setHotkey", { id: settingsWin.recordingHotkeyId, combo: "" })
                    settingsWin.recordingHotkeyId = ""
                    return
                }
                var combo = settingsWin.formatQtHotkey(event)
                if (combo.length > 0) {
                    Backend.dispatch("settings:setHotkey", { id: settingsWin.recordingHotkeyId, combo: combo })
                    settingsWin.recordingHotkeyId = ""
                }
                return
            }

            if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_F) {
                settingsSearchInput.forceActiveFocus()
                settingsSearchInput.selectAll()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Escape) {
                if (settingsSearchInput.text.length > 0) {
                    settingsSearchInput.text = ""
                } else {
                    Backend.dispatch("settings:close")
                }
                event.accepted = true
            }
        }

        // Top Window Drag Region
        MouseArea {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            height: 54
            onPressed: Backend.startWindowDrag(settingsWin)
        }

        RowLayout {
            anchors.fill: parent
            spacing: 0

            // ================================================================
            // Left Navigation Sidebar (`236 px`)
            // ================================================================
            Rectangle {
                Layout.preferredWidth: 236
                Layout.fillHeight: true
                color: Backend.theme.island || "#08080a"

                Rectangle {
                    anchors.right: parent.right
                    width: 1
                    height: parent.height
                    color: Backend.theme.hairline || "#18ffffff"
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    anchors.topMargin: 18
                    anchors.bottomMargin: 14
                    spacing: 12

                    // Brand Row + 7-Tap Easter Egg Pill
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        Rectangle {
                            id: brandPill
                            width: 30
                            height: 12
                            radius: 6
                            color: {
                                if (settingsWin.logoTaps > 0) {
                                    var rcols = Backend.theme.rainbow || ["#ff5f6d", "#ffa74f", "#ffe066", "#7ae582", "#5ac8fa", "#a78bfa", "#f472b6"]
                                    return rcols[Math.min(settingsWin.logoTaps - 1, rcols.length - 1)]
                                }
                                return "#000000"
                            }
                            border.width: (settingsWin.s.EasterEgg || false) ? 1.5 : 1
                            border.color: (settingsWin.s.EasterEgg || false)
                                ? "#a78bfa"
                                : (Backend.theme.text3 || "#66f5f5f7")

                            Behavior on color { ColorAnimation { duration: 180 } }

                            SequentialAnimation {
                                id: squishAnim
                                NumberAnimation { target: brandPill; property: "scale"; from: 1.0; to: 1.3; duration: 110; easing.type: Easing.OutQuad }
                                NumberAnimation { target: brandPill; property: "scale"; to: 0.92; duration: 120; easing.type: Easing.InOutQuad }
                                NumberAnimation { target: brandPill; property: "scale"; to: 1.0; duration: 160; easing.type: Easing.OutBack }
                            }

                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    settingsWin.logoTaps += 1
                                    logoCoolTimer.restart()
                                    squishAnim.restart()
                                    if (settingsWin.logoTaps >= 7) {
                                        settingsWin.logoTaps = 0
                                        Backend.dispatch("settings:party")
                                    }
                                }
                            }
                        }

                        Text {
                            text: "Dynamic Island"
                            font.family: Backend.theme.fontFamily || "Segoe UI"
                            font.pixelSize: 15
                            font.weight: Font.DemiBold
                            color: Backend.theme.text || "#f5f5f7"
                        }
                    }

                    // Search Box (`Ctrl+F`)
                    Rectangle {
                        Layout.fillWidth: true
                        height: 34
                        radius: 10
                        color: Backend.theme.raised || "#17171b"
                        border.width: settingsSearchInput.activeFocus ? 1.2 : 1
                        border.color: settingsSearchInput.activeFocus
                            ? (Backend.theme.accentEdge || "#730a84ff")
                            : (Backend.theme.hairline || "#18ffffff")

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 8
                            spacing: 6

                            TextInput {
                                id: settingsSearchInput
                                Layout.fillWidth: true
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 12
                                color: Backend.theme.text || "#f5f5f7"
                                selectionColor: Backend.theme.accent || "#0a84ff"
                                clip: true
                                onTextChanged: settingsWin.searchQuery = text

                                Text {
                                    visible: settingsSearchInput.text.length === 0
                                    text: "Search settings  (Ctrl+F)"
                                    font: settingsSearchInput.font
                                    color: Backend.theme.text3 || "#66f5f5f7"
                                }
                            }

                            FluentIcon {
                                visible: settingsSearchInput.text.length === 0
                                glyph: "\uE721"
                                iconSize: 12
                                iconColor: Backend.theme.text3 || "#66f5f5f7"
                            }

                            IconButton {
                                visible: settingsSearchInput.text.length > 0
                                size: 20
                                glyph: "\uE711"
                                iconSize: 8
                                onClicked: settingsSearchInput.text = ""
                            }
                        }
                    }

                    // Grouped Navigation Items
                    Flickable {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        contentWidth: width
                        contentHeight: navCol.implicitHeight
                        clip: true

                        Column {
                            id: navCol
                            width: parent.width
                            spacing: 2

                            Repeater {
                                model: [
                                    { group: "PERSONAL", key: "general", title: "General", glyph: "\uE77B" },
                                    { group: "ISLAND", key: "look", title: "Appearance", glyph: "\uE790" },
                                    { group: "", key: "size", title: "Size & position", glyph: "\uE740" },
                                    { group: "", key: "behavior", title: "Behavior", glyph: "\uE713" },
                                    { group: "", key: "motion", title: "Motion", glyph: "\uE945" },
                                    { group: "", key: "events", title: "Notifications", glyph: "\uEA8F" },
                                    { group: "PAGES", key: "pages", title: "Pages", glyph: "\uE8A9" },
                                    { group: "", key: "tools", title: "Timer, To-do & Shelf", glyph: "\uE9D5" },
                                    { group: "", key: "ai", title: "AI chat", glyph: "\uE8BD" },
                                    { group: "", key: "launcher", title: "Launcher & Wallpapers", glyph: "\uE721" },
                                    { group: "SYSTEM", key: "shortcuts", title: "Shortcuts", glyph: "\uE765" },
                                    { group: "", key: "about", title: "About", glyph: "\uE946" }
                                ]

                                delegate: Column {
                                    width: navCol.width
                                    spacing: 2

                                    Text {
                                        visible: modelData.group.length > 0
                                        text: modelData.group
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 10
                                        font.weight: Font.Bold
                                        color: Backend.theme.text3 || "#66f5f5f7"
                                        topPadding: index === 0 ? 2 : 10
                                        bottomPadding: 2
                                        leftPadding: 8
                                    }

                                    Rectangle {
                                        width: navCol.width
                                        height: 34
                                        radius: 10
                                        readonly property bool active: settingsWin.searchQuery.trim().length === 0 && settingsWin.currentSection === modelData.key
                                        color: active
                                            ? "#1affffff"
                                            : (navMa.containsMouse ? "#0dffffff" : "transparent")
                                        border.width: active ? 1 : 0
                                        border.color: "#22ffffff"

                                        Behavior on color { ColorAnimation { duration: 120 } }

                                        Rectangle {
                                            visible: parent.active
                                            x: 0
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: 3
                                            height: 16
                                            radius: 1.5
                                            color: Backend.theme.accent || "#0a84ff"
                                        }

                                        RowLayout {
                                            anchors.fill: parent
                                            anchors.leftMargin: 10
                                            anchors.rightMargin: 10
                                            spacing: 10

                                            FluentIcon {
                                                glyph: modelData.glyph
                                                iconSize: 13
                                                iconColor: parent.parent.active
                                                    ? (Backend.theme.accent || "#0a84ff")
                                                    : (Backend.theme.text2 || "#99f5f5f7")
                                            }

                                            Text {
                                                text: modelData.title
                                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                                font.pixelSize: 13
                                                font.weight: parent.parent.active ? Font.DemiBold : Font.Normal
                                                color: parent.parent.active
                                                    ? (Backend.theme.text || "#f5f5f7")
                                                    : (Backend.theme.text2 || "#b3f5f5f7")
                                                Layout.fillWidth: true
                                                elide: Text.ElideRight
                                            }
                                        }

                                        MouseArea {
                                            id: navMa
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                settingsSearchInput.text = ""
                                                settingsWin.currentSection = modelData.key
                                                // keep the backend's idea of the open section in step
                                                Backend.dispatch("settings:section", modelData.key)
                                                if (modelData.key === "about") {
                                                    Backend.dispatch("updater:check")
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ================================================================
            // Right Content Scroll Area
            // ================================================================
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                IconButton {
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 12
                    size: 32
                    glyph: "\uE711"
                    iconSize: 11
                    z: 10
                    onClicked: Backend.dispatch("settings:close")
                }

                Flickable {
                    id: pageScroll
                    anchors.fill: parent
                    anchors.topMargin: 12
                    anchors.bottomMargin: 12
                    contentWidth: width
                    contentHeight: contentCol.implicitHeight + 36
                    clip: true
                    opacity: 0.35 + 0.65 * settingsWin.secEnter
                    transform: Translate { y: (1.0 - settingsWin.secEnter) * 8.0 }

                    ColumnLayout {
                        id: contentCol
                        width: pageScroll.width - 68
                        x: 32
                        y: 10
                        spacing: 18

                        // ----------------------------------------------------
                        // 1. GENERAL
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("general", "name profile greeting hello welcome startup windows login")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "General"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "Who you are and how the island greets you."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "PROFILE"
                                SettingRow {
                                    title: "Your name"
                                    desc: "Used in the greeting, on Home and in the AI chat."
                                    Rectangle {
                                        width: 220; height: 32; radius: 8
                                        color: Backend.theme.surface || "#0b0b0d"
                                        border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                        TextInput {
                                            clip: true
                                            anchors.fill: parent; anchors.leftMargin: 10; anchors.rightMargin: 10
                                            verticalAlignment: TextInput.AlignVCenter
                                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 13
                                            color: Backend.theme.text || "#f5f5f7"
                                            text: settingsWin.s.UserName || ""
                                            onEditingFinished: settingsWin.setField("UserName", text)
                                        }
                                    }
                                }
                            }

                            SettingCard {
                                header: "GREETING"
                                SettingRow {
                                    title: "Say hello on start"
                                    desc: "The island greets you when it starts."
                                    ToggleSwitch {
                                        checked: settingsWin.s.Welcome !== false
                                        onToggled: function(v) { settingsWin.setField("Welcome", v) }
                                    }
                                }
                                SettingRow {
                                    visible: settingsWin.s.Welcome !== false
                                    title: "When"
                                    SegmentedControl {
                                        model: ["Every start", "Once per login"]
                                        segWidth: 112
                                        currentIndex: settingsWin.s.WelcomeMode || 0
                                        onSelected: function(i) { settingsWin.setField("WelcomeMode", i) }
                                    }
                                }
                                SettingRow {
                                    visible: settingsWin.s.Welcome !== false
                                    title: "Greeting text"
                                    desc: "Empty = time-of-day greeting. {name} becomes your name."
                                    Rectangle {
                                        width: 220; height: 32; radius: 8
                                        color: Backend.theme.surface || "#0b0b0d"
                                        border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                        TextInput {
                                            clip: true
                                            anchors.fill: parent; anchors.leftMargin: 10; anchors.rightMargin: 10
                                            verticalAlignment: TextInput.AlignVCenter
                                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 13
                                            color: Backend.theme.text || "#f5f5f7"
                                            text: settingsWin.s.GreetingText || ""
                                            onEditingFinished: settingsWin.setField("GreetingText", text)
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Preview"
                                    PillButton {
                                        text: "Show greeting"
                                        onClicked: Backend.dispatch("settings:previewWelcome")
                                    }
                                }
                            }

                            SettingCard {
                                header: "STARTUP"
                                SettingRow {
                                    title: "Start with Windows"
                                    desc: "The island appears right after you sign in."
                                    ToggleSwitch {
                                        checked: settingsWin.s.startup || false
                                        onToggled: function(v) { Backend.dispatch("settings:setStartup", v) }
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 2. APPEARANCE
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("look", "appearance theme palette color custom accent font inter jetbrains notch pill shape fill outline shadow glow ambient")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "Appearance"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "Theme, font and the island's own look. Everything switches live."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            Text { text: "THEME"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 11; font.weight: Font.Bold; color: Backend.theme.text3 || "#66f5f5f7" }

                            Flow {
                                Layout.fillWidth: true
                                spacing: 8
                                Repeater {
                                    model: Backend.theme.palettes || []
                                    delegate: Rectangle {
                                        width: 136; height: 78; radius: 12
                                        color: modelData.surface || "#141418"
                                        border.width: (settingsWin.s.Palette || "oled") === modelData.key ? 2 : 1
                                        border.color: (settingsWin.s.Palette || "oled") === modelData.key
                                            ? (Backend.theme.accent || "#0a84ff")
                                            : (Backend.theme.hairline || "#20ffffff")

                                        Column {
                                            anchors.centerIn: parent
                                            spacing: 8
                                            Rectangle {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                width: 72; height: 22; radius: 11
                                                color: modelData.island || "#000000"
                                                border.width: 1; border.color: "#26ffffff"
                                                Rectangle {
                                                    anchors.right: parent.right; anchors.rightMargin: 6
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    width: 10; height: 10; radius: 5
                                                    color: modelData.accent || "#0a84ff"
                                                }
                                            }
                                            Text {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: modelData.label || ""
                                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                                font.pixelSize: 12; font.weight: Font.DemiBold
                                                color: modelData.text || "#f5f5f7"
                                            }
                                        }
                                        MouseArea {
                                            anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                            onClicked: settingsWin.setField("Palette", modelData.key)
                                        }
                                    }
                                }
                            }

                            SettingCard {
                                visible: (settingsWin.s.Palette || "oled") === "custom"
                                header: "CUSTOM THEME"
                                SettingRow {
                                    title: "Accent (#rrggbb)"
                                    Rectangle {
                                        width: 110; height: 30; radius: 8
                                        color: Backend.theme.surface || "#0b0b0d"
                                        border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                        TextInput {
                                            clip: true
                                            anchors.fill: parent; anchors.margins: 6
                                            font.family: Backend.theme.monoFontFamily || "Consolas"; font.pixelSize: 12
                                            color: Backend.theme.text || "#f5f5f7"
                                            text: settingsWin.s.CustomAccent || "#7aa2f7"
                                            onEditingFinished: settingsWin.setField("CustomAccent", text)
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Accent 2 (gradient)"
                                    Rectangle {
                                        width: 110; height: 30; radius: 8
                                        color: Backend.theme.surface || "#0b0b0d"
                                        border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                        TextInput {
                                            clip: true
                                            anchors.fill: parent; anchors.margins: 6
                                            font.family: Backend.theme.monoFontFamily || "Consolas"; font.pixelSize: 12
                                            color: Backend.theme.text || "#f5f5f7"
                                            text: settingsWin.s.CustomAccent2 || "#bb9af7"
                                            onEditingFinished: settingsWin.setField("CustomAccent2", text)
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Background hue"
                                    SliderBar {
                                        width: 180; from: 0; to: 1; stepSize: 0.01
                                        value: settingsWin.s.TintHue !== undefined ? settingsWin.s.TintHue : 0.64
                                        onMoved: function(v) { settingsWin.setField("TintHue", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Tint strength"
                                    SliderBar {
                                        width: 180; from: 0; to: 1; stepSize: 0.01
                                        value: settingsWin.s.TintStrength !== undefined ? settingsWin.s.TintStrength : 0.25
                                        onMoved: function(v) { settingsWin.setField("TintStrength", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Depth"
                                    SliderBar {
                                        width: 180; from: 0; to: 1; stepSize: 0.01
                                        value: settingsWin.s.Depth !== undefined ? settingsWin.s.Depth : 0.4
                                        onMoved: function(v) { settingsWin.setField("Depth", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Reset custom theme"
                                    PillButton {
                                        glyph: "\uE72C"; text: "Reset"
                                        onClicked: Backend.dispatch("settings:resetCustomTheme")
                                    }
                                }
                            }

                            SettingCard {
                                header: "FONT & ISLAND"
                                SettingRow {
                                    title: "Typeface"
                                    desc: "Inter and JetBrainsMono Nerd Font are bundled."
                                    SegmentedControl {
                                        model: ["Inter", "Segoe UI", "Custom", "JetBrains"]
                                        segWidth: 74
                                        currentIndex: settingsWin.s.Font !== undefined ? settingsWin.s.Font : 3
                                        onSelected: function(i) { settingsWin.setField("Font", i) }
                                    }
                                }
                                SettingRow {
                                    visible: (settingsWin.s.Font || 0) === 2
                                    title: "Custom font family"
                                    Rectangle {
                                        width: 200; height: 30; radius: 8
                                        color: Backend.theme.surface || "#0b0b0d"
                                        border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                        TextInput {
                                            clip: true
                                            anchors.fill: parent; anchors.margins: 6
                                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12
                                            color: Backend.theme.text || "#f5f5f7"
                                            text: settingsWin.s.FontCustom || ""
                                            onEditingFinished: settingsWin.setField("FontCustom", text)
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Style"
                                    desc: "Notch hangs from the top edge with curved shoulders."
                                    SegmentedControl {
                                        model: ["Pill", "Notch"]
                                        segWidth: 78
                                        currentIndex: settingsWin.s.Style || 0
                                        onSelected: function(i) { settingsWin.setField("Style", i) }
                                    }
                                }
                                SettingRow {
                                    title: "Shape"
                                    desc: "Corner rounding of the island."
                                    SegmentedControl {
                                        model: ["Capsule", "Rounded", "Square"]
                                        segWidth: 76
                                        currentIndex: settingsWin.s.Shape || 0
                                        onSelected: function(i) { settingsWin.setField("Shape", i) }
                                    }
                                }
                                SettingRow {
                                    title: "Fill"
                                    SegmentedControl {
                                        model: ["Island", "Surface", "Accent", "Gradient"]
                                        segWidth: 72
                                        currentIndex: settingsWin.s.Tint || 0
                                        onSelected: function(i) { settingsWin.setField("Tint", i) }
                                    }
                                }
                                SettingRow {
                                    title: "Outline"
                                    SegmentedControl {
                                        model: ["None", "Subtle", "Accent", "Gradient"]
                                        segWidth: 72
                                        currentIndex: settingsWin.s.Outline !== undefined ? settingsWin.s.Outline : 1
                                        onSelected: function(i) { settingsWin.setField("Outline", i) }
                                    }
                                }
                                SettingRow {
                                    visible: (settingsWin.s.Outline !== undefined ? settingsWin.s.Outline : 1) !== 0
                                    title: "Outline width"
                                    SliderBar {
                                        width: 160; from: 0.5; to: 3.0; stepSize: 0.25
                                        value: settingsWin.s.OutlineWidth !== undefined ? settingsWin.s.OutlineWidth : 1.0
                                        onMoved: function(v) { settingsWin.setField("OutlineWidth", v) }
                                    }
                                }
                            }

                            SettingCard {
                                header: "EFFECTS"
                                SettingRow {
                                    title: "Shadow"
                                    desc: "Soft shadow under the open island."
                                    ToggleSwitch {
                                        checked: settingsWin.s.Shadows !== false
                                        onToggled: function(v) { settingsWin.setField("Shadows", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Glow while playing"
                                    desc: "The island glows in the album art colour while music plays."
                                    ToggleSwitch {
                                        checked: settingsWin.s.ExtraMotion || false
                                        onToggled: function(v) { settingsWin.setField("ExtraMotion", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Ambient album art"
                                    desc: "Blurred artwork behind the Media page."
                                    ToggleSwitch {
                                        checked: settingsWin.s.AmbientMedia !== false
                                        onToggled: function(v) { settingsWin.setField("AmbientMedia", v) }
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 3. SIZE & POSITION
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("size", "size scale width compact large position offset horizontal vertical")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "Size & position"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "How big the island is and where it sits."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "SIZE"
                                SettingRow {
                                    title: "Preset"
                                    desc: "Pill height and widths of the compact views."
                                    SegmentedControl {
                                        model: ["Compact", "Default", "Large"]
                                        segWidth: 82
                                        currentIndex: settingsWin.s.Size !== undefined ? settingsWin.s.Size : 1
                                        onSelected: function(i) { settingsWin.setField("Size", i) }
                                    }
                                }
                                SettingRow {
                                    title: "Scale (" + Math.round((settingsWin.s.Scale || 1.0) * 100) + "%)"
                                    desc: "Scales the whole island, open or closed."
                                    SliderBar {
                                        width: 180; from: 0.6; to: 1.6; stepSize: 0.05
                                        value: settingsWin.s.Scale || 1.0
                                        onMoved: function(v) { settingsWin.setField("Scale", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Open width (" + (settingsWin.s.ExpandedWidth || 420) + " px)"
                                    desc: "Width of the expanded pages."
                                    SliderBar {
                                        width: 180; from: 380; to: 560; stepSize: 10
                                        value: settingsWin.s.ExpandedWidth || 420
                                        onMoved: function(v) { settingsWin.setField("ExpandedWidth", Math.round(v)) }
                                    }
                                }
                            }

                            SettingCard {
                                header: "POSITION"
                                SettingRow {
                                    title: "Horizontal offset (" + (settingsWin.s.OffsetX || 0) + " px)"
                                    desc: "Nudge left or right from the centre."
                                    SliderBar {
                                        width: 180; from: -600; to: 600; stepSize: 2
                                        value: settingsWin.s.OffsetX || 0
                                        onMoved: function(v) { settingsWin.setField("OffsetX", Math.round(v)) }
                                    }
                                }
                                SettingRow {
                                    title: "Vertical offset (" + (settingsWin.s.OffsetY || 0) + " px)"
                                    desc: "Distance from the top edge."
                                    SliderBar {
                                        width: 180; from: 0; to: 80; stepSize: 1
                                        value: settingsWin.s.OffsetY || 0
                                        onMoved: function(v) { settingsWin.setField("OffsetY", Math.round(v)) }
                                    }
                                }
                                SettingRow {
                                    title: "Reset position"
                                    PillButton {
                                        glyph: "\uE72C"; text: "Reset"
                                        onClicked: Backend.dispatch("settings:resetPos")
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 4. BEHAVIOR
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("behavior", "visibility smart auto hide fullscreen clock 24h seconds date bubble music timer activities hover delay scroll volume swipe")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "Behavior"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "When the island shows, what it shows while idle, and how it reacts."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "VISIBILITY"
                                SettingRow {
                                    title: "Mode"
                                    desc: "Smart tucks into a tiny tab when a window sits under it."
                                    SegmentedControl {
                                        model: ["Always", "Smart", "Auto-hide"]
                                        segWidth: 80
                                        currentIndex: settingsWin.s.Visibility !== undefined ? settingsWin.s.Visibility : 1
                                        onSelected: function(i) { settingsWin.setField("Visibility", i) }
                                    }
                                }
                                SettingRow {
                                    title: "Mini notch in fullscreen"
                                    desc: "Tucks into a small tab over fullscreen video and games."
                                    ToggleSwitch {
                                        checked: settingsWin.s.FullscreenNotch !== false
                                        onToggled: function(v) { settingsWin.setField("FullscreenNotch", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Quiet in fullscreen"
                                    desc: "Song changes ping the tab instead of opening over fullscreen."
                                    ToggleSwitch {
                                        checked: settingsWin.s.FullscreenQuiet !== false
                                        onToggled: function(v) { settingsWin.setField("FullscreenQuiet", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Show when idle"
                                    desc: "Off hides the island when nothing is happening."
                                    ToggleSwitch {
                                        checked: settingsWin.s.ShowWhenIdle !== false
                                        onToggled: function(v) { settingsWin.setField("ShowWhenIdle", v) }
                                    }
                                }
                            }

                            SettingCard {
                                header: "IDLE ISLAND"
                                SettingRow {
                                    title: "Clock"
                                    ToggleSwitch {
                                        checked: settingsWin.s.IdleClock !== false
                                        onToggled: function(v) { settingsWin.setField("IdleClock", v) }
                                    }
                                }
                                SettingRow {
                                    visible: settingsWin.s.IdleClock !== false
                                    title: "24-hour time"
                                    ToggleSwitch {
                                        checked: settingsWin.s.Clock24h !== false
                                        onToggled: function(v) { settingsWin.setField("Clock24h", v) }
                                    }
                                }
                                SettingRow {
                                    visible: settingsWin.s.IdleClock !== false
                                    title: "Seconds"
                                    ToggleSwitch {
                                        checked: settingsWin.s.ClockSeconds || false
                                        onToggled: function(v) { settingsWin.setField("ClockSeconds", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Date"
                                    ToggleSwitch {
                                        checked: settingsWin.s.IdleDate !== false
                                        onToggled: function(v) { settingsWin.setField("IdleDate", v) }
                                    }
                                }
                                SettingRow {
                                    visible: settingsWin.s.IdleClock !== false || settingsWin.s.IdleDate !== false
                                    title: "Keep it beside activities"
                                    desc: "While music or a timer has the island, the clock splits off into a round bubble beside it. Hover it to see the date; click it to open Home."
                                    ToggleSwitch {
                                        checked: settingsWin.s.ClockBubble !== false
                                        onToggled: function(v) { settingsWin.setField("ClockBubble", v) }
                                    }
                                }
                            }

                            SettingCard {
                                header: "POINTER & TOUCHPAD"
                                SettingRow {
                                    title: "Open on hover"
                                    desc: "Rest the pointer on the island to open it."
                                    ToggleSwitch {
                                        checked: settingsWin.s.HoverExpand !== false
                                        onToggled: function(v) { settingsWin.setField("HoverExpand", v) }
                                    }
                                }
                                SettingRow {
                                    visible: settingsWin.s.HoverExpand !== false
                                    title: "Hover delay (" + (settingsWin.s.HoverDelay || 260) + " ms)"
                                    SliderBar {
                                        width: 170; from: 80; to: 900; stepSize: 20
                                        value: settingsWin.s.HoverDelay || 260
                                        onMoved: function(v) { settingsWin.setField("HoverDelay", Math.round(v)) }
                                    }
                                }
                                SettingRow {
                                    title: "Pause on hover"
                                    desc: "Events stay while the pointer is over the island."
                                    ToggleSwitch {
                                        checked: settingsWin.s.PauseOnHover !== false
                                        onToggled: function(v) { settingsWin.setField("PauseOnHover", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Scroll for volume"
                                    desc: "Scroll over the closed island to change the volume."
                                    ToggleSwitch {
                                        checked: settingsWin.s.ScrollVolume !== false
                                        onToggled: function(v) { settingsWin.setField("ScrollVolume", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Reverse swipe"
                                    ToggleSwitch {
                                        checked: settingsWin.s.InvertSwipe || false
                                        onToggled: function(v) { settingsWin.setField("InvertSwipe", v) }
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 5. MOTION
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("motion", "animation speed springy renderer gpu compatible")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "Motion"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "Speed and character of every animation."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "ANIMATIONS"
                                SettingRow {
                                    title: "Speed"
                                    SegmentedControl {
                                        model: ["Off", "Light", "Normal", "Relaxed", "Custom"]
                                        segWidth: 66
                                        currentIndex: settingsWin.s.AnimMode !== undefined ? settingsWin.s.AnimMode : 2
                                        onSelected: function(i) { settingsWin.setField("AnimMode", i) }
                                    }
                                }
                                SettingRow {
                                    visible: (settingsWin.s.AnimMode || 0) === 4
                                    title: "Custom speed (" + (settingsWin.s.AnimCustom || 1.0).toFixed(2) + "×)"
                                    SliderBar {
                                        width: 170; from: 0.3; to: 2.0; stepSize: 0.05
                                        value: settingsWin.s.AnimCustom || 1.0
                                        onMoved: function(v) { settingsWin.setField("AnimCustom", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Springy"
                                    desc: "Soft overshoot when the island changes shape."
                                    ToggleSwitch {
                                        checked: settingsWin.s.Springy !== false
                                        onToggled: function(v) { settingsWin.setField("Springy", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Try it"
                                    PillButton {
                                        text: "Play a sample event"
                                        onClicked: Backend.dispatch("settings:sampleEvent")
                                    }
                                }
                            }

                            SettingCard {
                                header: "RENDERING"
                                SettingRow {
                                    title: "Renderer"
                                    desc: "GPU is smoothest. Compatible uses software rendering (restart required)."
                                    SegmentedControl {
                                        model: ["GPU", "Compatible"]
                                        segWidth: 92
                                        currentIndex: settingsWin.s.Renderer || 0
                                        onSelected: function(i) { settingsWin.setField("Renderer", i) }
                                    }
                                }
                                SettingRow {
                                    title: "Restart to apply"
                                    PillButton {
                                        text: "Restart"
                                        onClicked: Backend.dispatch("settings:restart")
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 6. NOTIFICATIONS
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("events", "notifications volume brightness charging battery network bluetooth display microphone track clipboard do not disturb dnd muted privacy camera webcam dot indicator")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "Notifications"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "What may pop up on the island, and for how long."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "SYSTEM EVENTS"
                                Repeater {
                                    model: [
                                        { key: "EvVolume", title: "Volume", desc: "Icon · bar · % (drag the bar to change it)." },
                                        { key: "EvBrightness", title: "Brightness", desc: "Laptops / WMI monitors." },
                                        { key: "EvCharging", title: "Charging", desc: "Plug in or unplug alerts." },
                                        { key: "EvLowBattery", title: "Low battery", desc: "Warnings at low & critical thresholds." },
                                        { key: "EvNetwork", title: "Network", desc: "Wi-Fi / Ethernet connected or dropped." },
                                        { key: "EvBluetooth", title: "Bluetooth", desc: "Device connected or disconnected." },
                                        { key: "EvDisplay", title: "Displays", desc: "Monitor plugged in or removed." },
                                        { key: "EvMic", title: "Microphone", desc: "Mic muted or unmuted." },
                                        { key: "EvTrack", title: "Track change", desc: "Artwork, title and artist peek." },
                                        { key: "EvClipboard", title: "Clipboard", desc: "\"Copied\" when you copy something." }
                                    ]
                                    delegate: SettingRow {
                                        title: modelData.title
                                        desc: modelData.desc
                                        ToggleSwitch {
                                            checked: settingsWin.s[modelData.key] !== false
                                            onToggled: function(v) { settingsWin.setField(modelData.key, v) }
                                        }
                                    }
                                }
                            }

                            SettingCard {
                                header: "CAMERA & MICROPHONE"
                                SettingRow {
                                    title: "Privacy dots"
                                    desc: "A green dot on the island while an app uses the camera, an orange one while an app uses the microphone."
                                    ToggleSwitch {
                                        checked: settingsWin.s.PrivacyDots !== false
                                        onToggled: function(v) { settingsWin.setField("PrivacyDots", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Say which app"
                                    desc: "A short note naming the app when it starts using the camera or microphone."
                                    ToggleSwitch {
                                        checked: settingsWin.s.EvPrivacy !== false
                                        onToggled: function(v) { settingsWin.setField("EvPrivacy", v) }
                                    }
                                }
                            }

                            SettingCard {
                                header: "OTHER APPS"
                                SettingRow {
                                    title: "Notifications from other apps"
                                    desc: (settingsWin.s.notifyStatus === "active")
                                        ? "WhatsApp, Discord, browsers, mail…"
                                        : ("Windows notification access: " + (settingsWin.s.notifyStatus || "checking"))
                                    ToggleSwitch {
                                        checked: settingsWin.s.EvApps !== false
                                        onToggled: function(v) { settingsWin.setField("EvApps", v) }
                                    }
                                }
                                SettingRow {
                                    visible: settingsWin.s.notifyStatus === "denied" || settingsWin.s.notifyStatus === "not allowed yet"
                                    title: "Allow access"
                                    desc: "Enable notification access in Windows Privacy settings."
                                    PillButton {
                                        text: "Open Windows settings"
                                        onClicked: Backend.dispatch("settings:openUrl", "ms-settings:privacy-notifications")
                                    }
                                }
                                SettingRow {
                                    title: "Do not disturb"
                                    desc: "Holds app notifications and summarizes them when turned off."
                                    ToggleSwitch {
                                        checked: settingsWin.s.DoNotDisturb || false
                                        onToggled: function(v) { settingsWin.setField("DoNotDisturb", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Show message text"
                                    desc: "Off shows only the app name (handy while screen-sharing)."
                                    ToggleSwitch {
                                        checked: settingsWin.s.NotifyShowText !== false
                                        onToggled: function(v) { settingsWin.setField("NotifyShowText", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Muted apps (comma separated)"
                                    Rectangle {
                                        width: 220; height: 30; radius: 8
                                        color: Backend.theme.surface || "#0b0b0d"
                                        border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                        TextInput {
                                            clip: true
                                            anchors.fill: parent; anchors.margins: 6
                                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12
                                            color: Backend.theme.text || "#f5f5f7"
                                            text: settingsWin.s.notifyMutedCsv || ""
                                            onEditingFinished: Backend.dispatch("settings:setMutedCsv", text)
                                        }
                                    }
                                }
                                // One-click mute chips for apps that have notified recently
                                Flow {
                                    visible: (settingsWin.s.recentNotifyApps || []).length > 0
                                    Layout.fillWidth: true
                                    Layout.leftMargin: 16; Layout.rightMargin: 16; Layout.bottomMargin: 12
                                    spacing: 6
                                    Repeater {
                                        model: settingsWin.s.recentNotifyApps || []
                                        delegate: PillButton {
                                            required property var modelData
                                            text: modelData.name
                                            glyph: modelData.muted ? "volume-x" : "bell"
                                            danger: modelData.muted
                                            pillHeight: 26
                                            fontSize: 11
                                            hPad: 10
                                            onClicked: Backend.dispatch("settings:toggleMuteApp", modelData.name)
                                        }
                                    }
                                }
                            }

                            SettingCard {
                                header: "TIMING & BATTERY THRESHOLDS"
                                SettingRow {
                                    title: "Volume / brightness (" + ((settingsWin.s.OsdMs || 1600) / 1000).toFixed(1) + " s)"
                                    SliderBar {
                                        width: 170; from: 800; to: 5000; stepSize: 100
                                        value: settingsWin.s.OsdMs || 1600
                                        onMoved: function(v) { settingsWin.setField("OsdMs", Math.round(v)) }
                                    }
                                }
                                SettingRow {
                                    title: "System events (" + ((settingsWin.s.SystemMs || 3500) / 1000).toFixed(1) + " s)"
                                    SliderBar {
                                        width: 170; from: 1500; to: 8000; stepSize: 100
                                        value: settingsWin.s.SystemMs || 3500
                                        onMoved: function(v) { settingsWin.setField("SystemMs", Math.round(v)) }
                                    }
                                }
                                SettingRow {
                                    title: "Low battery (" + (settingsWin.s.LowBattery || 20) + "%)"
                                    SliderBar {
                                        width: 170; from: 5; to: 50; stepSize: 1
                                        value: settingsWin.s.LowBattery || 20
                                        onMoved: function(v) { settingsWin.setField("LowBattery", Math.round(v)) }
                                    }
                                }
                                SettingRow {
                                    title: "Critical battery (" + (settingsWin.s.CriticalBattery || 10) + "%)"
                                    SliderBar {
                                        width: 170; from: 3; to: 30; stepSize: 1
                                        value: settingsWin.s.CriticalBattery || 10
                                        onMoved: function(v) { settingsWin.setField("CriticalBattery", Math.round(v)) }
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 7. PAGES
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("pages", "pages order visibility home shortcuts dock waveform visualizer equalizer bars audio weather city temperature celsius fahrenheit lyrics lrclib song words")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "Pages"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "Pick which pages appear, their order, and Home shortcuts."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "OPENING"
                                SettingRow {
                                    title: "Open to"
                                    desc: "Smart opens running timer or playing song first, else Home."
                                    SegmentedControl {
                                        model: ["Smart", "Home", "Last page"]
                                        segWidth: 86
                                        currentIndex: settingsWin.s.OpenTo || 0
                                        onSelected: function(i) { settingsWin.setField("OpenTo", i) }
                                    }
                                }
                                SettingRow {
                                    title: "Loop pages"
                                    ToggleSwitch {
                                        checked: settingsWin.s.LoopPages !== false
                                        onToggled: function(v) { settingsWin.setField("LoopPages", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Media waveform"
                                    desc: "Bars follow what you hear, live. Full updates 30× a second, Reduced about 14×, Off keeps them still."
                                    SegmentedControl {
                                        model: ["Full", "Reduced", "Off"]
                                        segWidth: 74
                                        currentIndex: settingsWin.s.Waveform !== undefined ? settingsWin.s.Waveform : 1
                                        onSelected: function(i) { settingsWin.setField("Waveform", i) }
                                    }
                                }
                            }

                            SettingCard {
                                header: "ORDER & VISIBILITY"
                                Repeater {
                                    model: settingsWin.s.pageRows || []
                                    delegate: SettingRow {
                                        title: modelData.label || ""
                                        desc: modelData.note || ""
                                        IconButton {
                                            size: 26; glyph: "\uE70E"; iconSize: 10
                                            enabled: index > 0
                                            onClicked: Backend.dispatch("settings:movePage", { key: modelData.key, dir: -1 })
                                        }
                                        IconButton {
                                            size: 26; glyph: "\uE70D"; iconSize: 10
                                            enabled: index < (settingsWin.s.pageRows || []).length - 1
                                            onClicked: Backend.dispatch("settings:movePage", { key: modelData.key, dir: 1 })
                                        }
                                        ToggleSwitch {
                                            visible: modelData.canHide || false
                                            checked: modelData.visible !== false
                                            onToggled: Backend.dispatch("settings:togglePageVis", modelData.key)
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Reset page order"
                                    PillButton {
                                        glyph: "\uE72C"; text: "Default order, show all"
                                        onClicked: Backend.dispatch("settings:resetPages")
                                    }
                                }
                            }

                            SettingCard {
                                header: "HOME SHORTCUTS (UP TO 5)"
                                Flow {
                                    Layout.fillWidth: true
                                    Layout.margins: 8
                                    spacing: 6
                                    Repeater {
                                        model: settingsWin.s.homeCatalog || []
                                        delegate: PillButton {
                                            pillHeight: 28
                                            glyph: modelData.glyph
                                            text: modelData.selected ? (modelData.order + " · " + modelData.label) : modelData.label
                                            primary: modelData.selected || false
                                            onClicked: Backend.dispatch("settings:toggleHomeTile", modelData.id)
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Reset shortcuts"
                                    PillButton {
                                        glyph: "\uE72C"; text: "Default"
                                        onClicked: Backend.dispatch("settings:resetHomeTiles")
                                    }
                                }
                            }

                            SettingCard {
                                header: "HOME WEATHER"
                                SettingRow {
                                    title: "City"
                                    desc: settingsWin.s.weatherStatus || "Off: type a city to show the weather on Home."
                                    descError: (settingsWin.s.weatherStatus || "").indexOf("Couldn't") === 0
                                    Rectangle {
                                        width: 190; height: 30; radius: 8
                                        color: Backend.theme.surface || "#0b0b0d"
                                        border.width: 1
                                        border.color: cityInput.activeFocus ? (Backend.theme.accent || "#0a84ff") : (Backend.theme.hairline || "#20ffffff")
                                        TextInput {
                                            id: cityInput
                                            clip: true
                                            anchors.fill: parent; anchors.margins: 6
                                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12
                                            color: Backend.theme.text || "#f5f5f7"
                                            text: settingsWin.s.WeatherCity || ""
                                            onEditingFinished: {
                                                if (text.trim() !== (settingsWin.s.WeatherCity || "").trim())
                                                    settingsWin.setField("WeatherCity", text.trim())
                                            }
                                            Text {
                                                anchors.fill: parent
                                                visible: cityInput.text.length === 0 && !cityInput.activeFocus
                                                text: "e.g. Jakarta, ID"
                                                font: cityInput.font
                                                color: Backend.theme.text3 || "#66f5f5f7"
                                            }
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Units"
                                    desc: "Looked up on Open-Meteo every 20 minutes. Only the city's name and coordinates are sent."
                                    SegmentedControl {
                                        model: ["\u00B0C", "\u00B0F"]
                                        segWidth: 48
                                        currentIndex: settingsWin.s.WeatherFahrenheit ? 1 : 0
                                        onSelected: function(i) { settingsWin.setField("WeatherFahrenheit", i === 1) }
                                    }
                                }
                            }

                            SettingCard {
                                header: "MEDIA LYRICS"
                                SettingRow {
                                    title: "Lyrics"
                                    desc: "Words that scroll with the song on the Media page, and the line being sung on the closed island. The Lyrics button beside the bars on the Media page turns this on and off too. They come from LRCLIB (lrclib.net, no account needed): only the song's title, artist and length are sent, and nothing is sent while this is off."
                                    ToggleSwitch {
                                        checked: settingsWin.s.Lyrics || false
                                        onToggled: function(v) { settingsWin.setField("Lyrics", v) }
                                    }
                                }
                                SettingRow {
                                    visible: settingsWin.s.Lyrics || false
                                    title: "On the island"
                                    desc: "While music has the closed island, the line being sung shows on it too (songs with timed lyrics). The island widens a little for the song's lines; between lines it shows the title."
                                    ToggleSwitch {
                                        checked: settingsWin.s.LyricsOnPill !== false
                                        onToggled: function(v) { settingsWin.setField("LyricsOnPill", v) }
                                    }
                                }
                                SettingRow {
                                    id: lyricsTiming
                                    visible: settingsWin.s.Lyrics || false
                                    readonly property real delay: settingsWin.s.LyricsDelay || 0
                                    title: "Timing"
                                    desc: "Every song's lyrics a little earlier (−) or later (+), for example for Bluetooth headphones that lag. One song that's off: nudge just that one with − / + beside the Lyrics button on the Media page (hold to move faster)."
                                    IconButton {
                                        size: 26; glyph: "minus"; iconSize: 10
                                        onClicked: settingsWin.setField("LyricsDelay", Math.round((lyricsTiming.delay - 0.1) * 20) / 20)
                                    }
                                    Text {
                                        width: 50
                                        anchors.verticalCenter: parent.verticalCenter
                                        horizontalAlignment: Text.AlignHCenter
                                        text: Math.abs(lyricsTiming.delay) < 0.01 ? "0.0 s"
                                            : ((lyricsTiming.delay > 0 ? "+" : "−") + Math.abs(lyricsTiming.delay).toFixed(2) + " s")
                                        font.family: Backend.theme.fontFamily || "Segoe UI"
                                        font.pixelSize: 12
                                        font.weight: Font.DemiBold
                                        font.features: { "tnum": 1 }
                                        color: Math.abs(lyricsTiming.delay) < 0.01 ? (Backend.theme.text2 || "#99f5f5f7") : (Backend.theme.accent || "#0a84ff")
                                        MouseArea {
                                            anchors.fill: parent
                                            enabled: Math.abs(lyricsTiming.delay) >= 0.01
                                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                            onClicked: settingsWin.setField("LyricsDelay", 0)
                                        }
                                    }
                                    IconButton {
                                        size: 26; glyph: "plus"; iconSize: 10
                                        onClicked: settingsWin.setField("LyricsDelay", Math.round((lyricsTiming.delay + 0.1) * 20) / 20)
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 8. TIMER, TO-DO & SHELF
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("tools", "timer presets sound focus pomodoro break rounds todo shelf copy move max clipboard history copy password")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "Timer, To-do & Shelf"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "Small tools that live on the island's pages."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "TIMER"
                                SettingRow {
                                    title: "Presets (minutes)"
                                    desc: "Comma separated, up to six."
                                    Rectangle {
                                        width: 190; height: 30; radius: 8
                                        color: Backend.theme.surface || "#0b0b0d"
                                        border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                        TextInput {
                                            clip: true
                                            anchors.fill: parent; anchors.margins: 6
                                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12
                                            color: Backend.theme.text || "#f5f5f7"
                                            text: settingsWin.s.TimerPresets || "1, 5, 10, 15, 25, 45"
                                            onEditingFinished: settingsWin.setField("TimerPresets", text)
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Sound when done"
                                    ToggleSwitch {
                                        checked: settingsWin.s.TimerSound !== false
                                        onToggled: function(v) { settingsWin.setField("TimerSound", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Focus: start the next phase by itself"
                                    desc: "Off: after each focus or break the timer waits, paused, until you resume it. Lengths and rounds are set on the Timer page (Focus)."
                                    ToggleSwitch {
                                        checked: settingsWin.s.FocusAutoNext !== false
                                        onToggled: function(v) { settingsWin.setField("FocusAutoNext", v) }
                                    }
                                }
                            }

                            SettingCard {
                                header: "TO-DO & SHELF"
                                SettingRow {
                                    title: "Max to-dos (" + (settingsWin.s.TodoMax || 20) + ")"
                                    SliderBar {
                                        width: 170; from: 5; to: 50; stepSize: 1
                                        value: settingsWin.s.TodoMax || 20
                                        onMoved: function(v) { settingsWin.setField("TodoMax", Math.round(v)) }
                                    }
                                }
                                SettingRow {
                                    title: "Shelf drag mode"
                                    desc: "Copy leaves original in place; Move moves it."
                                    SegmentedControl {
                                        model: ["Copy", "Move"]
                                        segWidth: 76
                                        currentIndex: (settingsWin.s.ShelfDragMode || "copy") === "move" ? 1 : 0
                                        onSelected: function(i) { settingsWin.setField("ShelfDragMode", i === 1 ? "move" : "copy") }
                                    }
                                }
                                SettingRow {
                                    title: "Keep files after dragging out"
                                    ToggleSwitch {
                                        checked: settingsWin.s.ShelfKeepAfterDrag || false
                                        onToggled: function(v) { settingsWin.setField("ShelfKeepAfterDrag", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Max shelf items (" + (settingsWin.s.ShelfMax || 30) + ")"
                                    SliderBar {
                                        width: 170; from: 5; to: 60; stepSize: 1
                                        value: settingsWin.s.ShelfMax || 30
                                        onMoved: function(v) { settingsWin.setField("ShelfMax", Math.round(v)) }
                                    }
                                }
                                SettingRow {
                                    title: "Clipboard history"
                                    desc: "The Shelf's Clipboard tab keeps your last 40 text copies. Click one to copy it again, then paste it wherever you like. Passwords (copies a password manager marks as private) are kept hidden behind dots; press the eye to see one. Kept in memory only, never saved. Turning it off forgets them."
                                    ToggleSwitch {
                                        checked: settingsWin.s.ClipHistory !== false
                                        onToggled: function(v) { settingsWin.setField("ClipHistory", v) }
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 9. AI CHAT
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("ai", "ai chat claude gemini gpt api key browser cli effort system prompt")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "AI chat"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "Sign in with your browser (official CLIs) or paste an encrypted API key."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "DEFAULTS"
                                SettingRow {
                                    title: "Provider"
                                    SegmentedControl {
                                        model: ["Claude", "Gemini", "GPT"]
                                        segWidth: 76
                                        currentIndex: {
                                            var p = settingsWin.s.AiProvider || "claude"
                                            return p === "gemini" ? 1 : (p === "gpt" ? 2 : 0)
                                        }
                                        onSelected: function(i) {
                                            Backend.dispatch("ai:setProvider", ["claude", "gemini", "gpt"][i])
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Method"
                                    SegmentedControl {
                                        model: ["Auto", "Browser", "Key"]
                                        segWidth: 76
                                        currentIndex: {
                                            var m = settingsWin.s.AiMethod || "auto"
                                            return m === "cli" ? 1 : (m === "key" ? 2 : 0)
                                        }
                                        onSelected: function(i) {
                                            Backend.dispatch("ai:setMethod", ["auto", "cli", "key"][i])
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Claude effort (API key)"
                                    SegmentedControl {
                                        model: ["Low", "Medium", "High"]
                                        segWidth: 72
                                        currentIndex: {
                                            var e = settingsWin.s.Effort || "low"
                                            return e === "medium" ? 1 : (e === "high" ? 2 : 0)
                                        }
                                        onSelected: function(i) {
                                            settingsWin.setField("Effort", ["low", "medium", "high"][i])
                                        }
                                    }
                                }
                            }

                            Repeater {
                                model: ["claude", "gemini", "gpt"]
                                delegate: SettingCard {
                                    readonly property var st: (Backend.ai.statuses && Backend.ai.statuses[modelData]) || ({})
                                    header: (st.label || modelData).toUpperCase()

                                    SettingRow {
                                        title: st.statusLine || ""
                                        PillButton {
                                            glyph: "\uE77B"
                                            text: !(st.cli || false) ? "Install & sign in" : ((st.signedIn || false) ? "Sign in again" : "Sign in with browser")
                                            onClicked: Backend.dispatch("ai:signIn", modelData)
                                        }
                                        PillButton {
                                            visible: st.cli || false
                                            text: "Update CLI"
                                            onClicked: Backend.dispatch("ai:updateCli", modelData)
                                        }
                                    }

                                    SettingRow {
                                        title: (st.label || modelData) + " API key"
                                        desc: st.keyHint || ""
                                        Rectangle {
                                            width: 220; height: 30; radius: 8
                                            color: Backend.theme.surface || "#0b0b0d"
                                            border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                            TextInput {
                                                clip: true
                                                id: keyInput
                                                anchors.fill: parent; anchors.margins: 6
                                                echoMode: TextInput.Password
                                                font.family: Backend.theme.monoFontFamily || "Consolas"; font.pixelSize: 12
                                                color: Backend.theme.text || "#f5f5f7"
                                                Text {
                                                    visible: keyInput.text.length === 0
                                                    text: (st.hasSavedKey || false) ? "•••••••• (saved)" : "Paste API key…"
                                                    font: keyInput.font
                                                    color: Backend.theme.text3 || "#66f5f5f7"
                                                }
                                                onEditingFinished: {
                                                    if (text.trim().length > 0) {
                                                        Backend.dispatch("ai:setApiKey", { provider: modelData, key: text })
                                                        text = ""
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            SettingCard {
                                header: "SYSTEM INSTRUCTIONS"
                                Rectangle {
                                    Layout.fillWidth: true; Layout.margins: 8; Layout.preferredHeight: 96; radius: 8
                                    color: Backend.theme.surface || "#0b0b0d"
                                    border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                    ScrollView {
                                        anchors.fill: parent
                                        contentWidth: availableWidth
                                        clip: true
                                        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
                                        TextArea {
                                            id: sysPromptBox
                                            padding: 8
                                            wrapMode: TextEdit.Wrap
                                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12
                                            color: Backend.theme.text || "#f5f5f7"
                                            background: null
                                            // Typing breaks a plain `text:` binding, after which "Reset prompt"
                                            // changed the setting but not the box (and the next focus-out wrote
                                            // the old text back). So the box is filled by hand from the setting
                                            // whenever it isn't being edited, and saves itself while typing
                                            // (debounced): editingFinished alone never fired if Settings was
                                            // closed with the cursor still in the box.
                                            readonly property string saved: settingsWin.s.SystemPrompt || ""
                                            Component.onCompleted: text = saved
                                            onSavedChanged: if (!activeFocus && text !== saved) text = saved
                                            onTextChanged: if (activeFocus) sysPromptSave.restart()
                                            onEditingFinished: sysPromptBox.flush()
                                            Component.onDestruction: sysPromptBox.flush()

                                            function flush() {
                                                sysPromptSave.stop()
                                                // straight to the backend: this also runs while the window is torn down
                                                if (text !== saved) Backend.dispatch("settings:set", { key: "SystemPrompt", value: text })
                                            }

                                            Timer {
                                                id: sysPromptSave
                                                interval: 700
                                                onTriggered: sysPromptBox.flush()
                                            }
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Actions"
                                    // result of the last "Check status again", or progress while it runs
                                    desc: {
                                        var ai = Backend.ai || ({})
                                        if (ai.statusChecking) return "Checking the CLIs and keys\u2026"
                                        if (!(ai.statusCheckedAt || "")) return ""
                                        var sts = ai.statuses || ({})
                                        var parts = []
                                        var keys = ["claude", "gemini", "gpt"]
                                        for (var i = 0; i < keys.length; ++i) {
                                            var st = sts[keys[i]] || ({})
                                            var state = (st.signedIn ? "signed in" : (st.cli ? "CLI not signed in" : "no CLI"))
                                                + (st.key ? " + key" : "")
                                            parts.push((st.label || keys[i]) + ": " + state)
                                        }
                                        return "Checked " + ai.statusCheckedAt + " \u00B7 " + parts.join(" \u00B7 ")
                                    }
                                    PillButton {
                                        readonly property bool busy: (Backend.ai && Backend.ai.statusChecking) || false
                                        text: busy ? "Checking\u2026" : "Check status again"
                                        enabled: !busy
                                        onClicked: Backend.dispatch("ai:checkStatus")
                                    }
                                    PillButton {
                                        glyph: "\uE72C"; text: "Reset prompt"
                                        onClicked: {
                                            var def = settingsWin.s.defaultPrompt || ""
                                            sysPromptSave.stop()
                                            sysPromptBox.text = def
                                            settingsWin.setField("SystemPrompt", def)
                                        }
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 10. LAUNCHER & WALLPAPERS
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("launcher", "launcher search google duckduckgo bing apps wallpaper folder fit wallhaven nsfw")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "Launcher & Wallpapers"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "Search apps, calculate, and browse local & online wallpapers."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "LAUNCHER"
                                SettingRow {
                                    title: "Web search (?term)"
                                    SegmentedControl {
                                        model: ["Google", "DuckDuckGo", "Bing"]
                                        segWidth: 88
                                        currentIndex: {
                                            var e = settingsWin.s.SearchEngine || "google"
                                            return e === "duckduckgo" ? 1 : (e === "bing" ? 2 : 0)
                                        }
                                        onSelected: function(i) {
                                            settingsWin.setField("SearchEngine", ["google", "duckduckgo", "bing"][i])
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "App index"
                                    desc: (settingsWin.s.appsIndexedCount || 0) + " apps indexed."
                                    PillButton {
                                        text: "Re-index"
                                        onClicked: Backend.dispatch("settings:reindexApps")
                                    }
                                    PillButton {
                                        glyph: "\uE72C"; text: "Reset ranking"
                                        onClicked: Backend.dispatch("settings:resetLaunchCounts")
                                    }
                                }
                            }

                            SettingCard {
                                header: "WALLPAPERS"
                                SettingRow {
                                    title: "Wallpaper folder"
                                    desc: settingsWin.s.WallpaperDir || ""
                                    PillButton {
                                        text: "Browse…"
                                        onClicked: Backend.dispatch("wall:browseFolder")
                                    }
                                }
                                SettingRow {
                                    title: "Fit"
                                    SegmentedControl {
                                        model: ["Fill", "Fit", "Center", "Span"]
                                        segWidth: 64
                                        currentIndex: settingsWin.s.WallpaperFit || 0
                                        onSelected: function(i) { settingsWin.setField("WallpaperFit", i) }
                                    }
                                }
                                SettingRow {
                                    id: whPurityRow
                                    title: "Wallhaven content"
                                    // The picker's SFW / Sketchy / NSFW chips can make combinations these presets don't cover
                                    readonly property string pbits: settingsWin.s.wallhavenPurityBitsResolved || "100"
                                    desc: ["100", "110", "111", "001"].indexOf(pbits) >= 0 ? "" : "Custom from the picker: " + ["SFW", "Sketchy", "NSFW"].filter(function(n, i) { return pbits.charAt(i) === "1" }).join(" + ")
                                    SegmentedControl {
                                        model: ["SFW", "+ Sketchy", "All", "NSFW only"]
                                        segWidth: 78
                                        currentIndex: ["100", "110", "111", "001"].indexOf(whPurityRow.pbits)
                                        onSelected: function(i) { settingsWin.setField("WallhavenPurity", i) }
                                    }
                                }
                                SettingRow {
                                    title: "Blur NSFW thumbnails"
                                    desc: "Sharpened while hovered."
                                    ToggleSwitch {
                                        checked: settingsWin.s.WallhavenBlurNsfw !== false
                                        onToggled: function(v) { settingsWin.setField("WallhavenBlurNsfw", v) }
                                    }
                                }
                                SettingRow {
                                    title: "Wallhaven API key (DPAPI encrypted)"
                                    Rectangle {
                                        width: 210; height: 30; radius: 8
                                        color: Backend.theme.surface || "#0b0b0d"
                                        border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                        TextInput {
                                            clip: true
                                            id: whKeyBox
                                            anchors.fill: parent; anchors.margins: 6
                                            echoMode: TextInput.Password
                                            font.family: Backend.theme.monoFontFamily || "Consolas"; font.pixelSize: 12
                                            color: Backend.theme.text || "#f5f5f7"
                                            Text {
                                                visible: whKeyBox.text.length === 0
                                                text: (settingsWin.s.hasWallhavenKey || false) ? "•••••••• (saved)" : "Optional key…"
                                                font: whKeyBox.font
                                                color: Backend.theme.text3 || "#66f5f5f7"
                                            }
                                            onEditingFinished: {
                                                settingsWin.setField("WallhavenKeyPlain", text)
                                                text = ""
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 11. SHORTCUTS & LINUX WIN KEYS
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("shortcuts", "shortcuts hotkeys keyboard linux win workspaces hyprland terminal")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "Shortcuts"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "Click a shortcut pill and press a new combination (Esc cancels, Backspace clears)."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "GLOBAL HOTKEYS"
                                Repeater {
                                    model: settingsWin.s.hotkeyRows || []
                                    delegate: SettingRow {
                                        readonly property bool rec: settingsWin.recordingHotkeyId === modelData.id
                                        title: modelData.label || ""
                                        desc: modelData.conflict ? "Taken by another app, pick another combination." : ""
                                        descError: modelData.conflict || false

                                        PillButton {
                                            pillHeight: 28
                                            primary: rec
                                            danger: (modelData.conflict || false) && !rec
                                            text: rec ? "Press a combination…" : ((modelData.combo || "").length > 0 ? modelData.combo : "—")
                                            onClicked: {
                                                shell.forceActiveFocus()
                                                settingsWin.recordingHotkeyId = rec ? "" : modelData.id
                                            }
                                        }

                                        IconButton {
                                            size: 28; glyph: "\uE72C"; iconSize: 11
                                            onClicked: Backend.dispatch("settings:resetHotkey", modelData.id)
                                        }
                                    }
                                }
                                SettingRow {
                                    title: "Reset all shortcuts"
                                    PillButton {
                                        glyph: "\uE72C"; text: "Reset all"
                                        onClicked: Backend.dispatch("settings:resetAllHotkeys")
                                    }
                                }
                            }

                            SettingCard {
                                header: "LINUX-STYLE WIN KEYS"
                                SettingRow {
                                    title: "Enable Linux-style Win shortcuts"
                                    desc: "Win+1…9 workspaces · Win+Shift+1…9 move window · Win+Enter terminal · Win+Q close"
                                    ToggleSwitch {
                                        checked: settingsWin.s.LinuxWinKeys || false
                                        onToggled: function(v) { settingsWin.setField("LinuxWinKeys", v) }
                                    }
                                }
                                SettingRow {
                                    visible: settingsWin.s.LinuxWinKeys || false
                                    title: "Follow moved window"
                                    ToggleSwitch {
                                        checked: settingsWin.s.WinMoveFollow !== false
                                        onToggled: function(v) { settingsWin.setField("WinMoveFollow", v) }
                                    }
                                }
                                SettingRow {
                                    visible: settingsWin.s.LinuxWinKeys || false
                                    title: "Terminal (Win+Enter)"
                                    Rectangle {
                                        width: 190; height: 30; radius: 8
                                        color: Backend.theme.surface || "#0b0b0d"
                                        border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                        TextInput {
                                            clip: true
                                            anchors.fill: parent; anchors.margins: 6
                                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12
                                            color: Backend.theme.text || "#f5f5f7"
                                            text: settingsWin.s.WinTerminal || "wt.exe"
                                            onEditingFinished: settingsWin.setField("WinTerminal", text)
                                        }
                                    }
                                }
                            }
                        }

                        // ----------------------------------------------------
                        // 12. ABOUT
                        // ----------------------------------------------------
                        ColumnLayout {
                            visible: settingsWin.showSec("about", "about version update github data folder setup wizard restart")
                            Layout.fillWidth: true
                            spacing: 14

                            ColumnLayout {
                                spacing: 2
                                Text { text: "About"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 22; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                                Text { text: "Dynamic Island for Windows · Rust + Qt 6 QML edition."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 12; color: Backend.theme.text2 || "#99f5f5f7" }
                            }

                            SettingCard {
                                header: "UPDATES"
                                SettingRow {
                                    title: "Version " + (settingsWin.s.version || "")
                                    desc: {
                                        var st = settingsWin.upd.state || "idle"
                                        if (st === "checking") return "Checking GitHub…"
                                        if (st === "upToDate") return "You're on the latest version."
                                        if (st === "available") return "Version " + (settingsWin.upd.latestVersion || "") + " is available."
                                        if (st === "downloading") return "Downloading… " + (settingsWin.upd.progress || 0) + "%"
                                        if (st === "installing") return "Installing, the island will restart…"
                                        if (st === "error") return settingsWin.upd.error || "Update check failed."
                                        if ((settingsWin.s.repo || "").length === 0) return "No update source yet: this build isn't linked to a GitHub repository, so it never checks for or installs updates."
                                        return "Updates come from github.com/" + settingsWin.s.repo
                                    }

                                    PillButton {
                                        visible: (settingsWin.upd.state || "idle") === "available" && (settingsWin.upd.hasAsset || false)
                                        primary: true
                                        text: "Update to " + (settingsWin.upd.latestVersion || "")
                                        onClicked: Backend.dispatch("updater:install")
                                    }

                                    PillButton {
                                        visible: (settingsWin.s.repo || "").length > 0
                                            && ["idle", "upToDate", "error"].indexOf(settingsWin.upd.state || "idle") >= 0
                                        text: (settingsWin.upd.state === "upToDate") ? "Check again" : "Check for updates"
                                        onClicked: Backend.dispatch("updater:check")
                                    }
                                }

                                SettingRow {
                                    visible: (settingsWin.s.repo || "").length > 0
                                    title: "Check for updates at start"
                                    ToggleSwitch {
                                        checked: settingsWin.s.AutoCheckUpdates !== false
                                        onToggled: function(v) { settingsWin.setField("AutoCheckUpdates", v) }
                                    }
                                }
                            }

                            SettingCard {
                                header: "SYSTEM STATUS & ACTIONS"
                                SettingRow {
                                    title: "Services"
                                    desc: "Audio: " + (settingsWin.s.audioAvailable ? "active" : "off")
                                        + " · Media: " + (settingsWin.s.mediaAvailable ? "active" : "off")
                                        + " · Brightness: " + (settingsWin.s.brightnessAvailable ? "active" : "off")
                                        + " · Bluetooth: " + (settingsWin.s.btAvailable ? "active" : "off")
                                    PillButton {
                                        visible: (settingsWin.s.repo || "").length > 0
                                        text: "Open on GitHub"
                                        onClicked: Backend.dispatch("settings:openUrl", "https://github.com/" + settingsWin.s.repo)
                                    }
                                }
                                SettingRow {
                                    title: "Data folder"
                                    desc: settingsWin.s.dataDir || ""
                                    PillButton {
                                        text: "Open"
                                        onClicked: Backend.dispatch("settings:openDataDir")
                                    }
                                }
                                SettingRow {
                                    title: "Setup wizard"
                                    desc: "Walk through first-run setup again."
                                    PillButton {
                                        text: "Run setup"
                                        onClicked: Backend.dispatch("wizard:open", 0)
                                    }
                                }
                                SettingRow {
                                    title: "Restart"
                                    PillButton {
                                        text: "Restart"
                                        onClicked: Backend.dispatch("settings:restart")
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
