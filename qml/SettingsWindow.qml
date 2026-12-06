import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import "components"
import "settings"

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
        duration: Motion.normal
        easing.type: Easing.OutQuint
    }

    width: Math.min(900, Screen.desktopAvailableWidth - 40)
    height: Math.min(720, Screen.desktopAvailableHeight - 40)
    x: Math.round((Screen.width - width) * 0.5)
    y: Math.round((Screen.height - height) * 0.5)
    visible: winState.settingsOpen || false
    color: "transparent"
    objectName: "settingsWindow"
    title: Backend.appName + " Settings"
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

    // Takes keyboard focus off text fields (a section starting to record a hotkey calls this).
    function focusShell() { shell.forceActiveFocus() }

    // While searching: does the section with this key show (it matches)? Used by the sidebar.
    function sectionShown(key) {
        for (var i = 0; i < contentCol.children.length; ++i) {
            var c = contentCol.children[i]
            if (c.sectionKey === key) return c.visible
        }
        return false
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

                            Behavior on color { ColorAnimation { duration: Motion.normal } }

                            SequentialAnimation {
                                id: squishAnim
                                NumberAnimation { target: brandPill; property: "scale"; from: 1.0; to: 1.3; duration: Motion.fast; easing.type: Easing.OutQuad }
                                NumberAnimation { target: brandPill; property: "scale"; to: 0.92; duration: Motion.fast; easing.type: Easing.InOutQuad }
                                NumberAnimation { target: brandPill; property: "scale"; to: 1.0; duration: Motion.fast; easing.type: Motion.pop }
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
                            text: Backend.appName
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
                                    text: "Search  (Ctrl+F)"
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
                                    { group: "", key: "general", title: "General", glyph: "user" },
                                    { group: "ISLAND", key: "look", title: "Appearance", glyph: "palette" },
                                    { group: "", key: "size", title: "Size & position", glyph: "maximize" },
                                    { group: "", key: "visibility", title: "Visibility & clock", glyph: "eye" },
                                    { group: "", key: "mouse", title: "Mouse & animation", glyph: "target" },
                                    { group: "", key: "events", title: "Notifications", glyph: "bell" },
                                    { group: "PAGES", key: "pages", title: "Pages & Home", glyph: "layers" },
                                    { group: "", key: "media", title: "Media", glyph: "music" },
                                    { group: "", key: "tools", title: "Timer, To-do & Shelf", glyph: "timer" },
                                    { group: "", key: "ai", title: "AI chat", glyph: "ai" },
                                    { group: "", key: "launcher", title: "Launcher & wallpapers", glyph: "search" },
                                    { group: "SYSTEM", key: "shortcuts", title: "Shortcuts", glyph: "keyboard" },
                                    { group: "", key: "advanced", title: "Advanced", glyph: "settings" },
                                    { group: "", key: "about", title: "About", glyph: "info" }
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
                                        topPadding: 8
                                        bottomPadding: 2
                                        leftPadding: 8
                                    }

                                    Rectangle {
                                        width: navCol.width
                                        height: 32
                                        radius: 10
                                        readonly property bool active: settingsWin.searchQuery.trim().length === 0 && settingsWin.currentSection === modelData.key
                                        // while searching, the sections that match stay bright and the rest fade
                                        readonly property bool searching: settingsWin.searchQuery.trim().length > 0
                                        readonly property bool matched: searching && settingsWin.sectionShown(modelData.key)
                                        opacity: searching && !matched ? 0.38 : 1.0
                                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                                        color: active
                                            ? "#1affffff"
                                            : (navMa.containsMouse ? "#0dffffff" : "transparent")
                                        border.width: active ? 1 : 0
                                        border.color: "#22ffffff"

                                        Behavior on color { ColorAnimation { duration: Motion.fast } }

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
                    boundsBehavior: Flickable.StopAtBounds
                    opacity: 0.35 + 0.65 * settingsWin.secEnter
                    transform: Translate { y: (1.0 - settingsWin.secEnter) * 8.0 }

                    // thin, and only while there is more to see
                    ScrollBar.vertical: ScrollBar {
                        policy: pageScroll.contentHeight > pageScroll.height + 1 ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
                        width: 10
                        contentItem: Rectangle {
                            implicitWidth: 4
                            radius: 2
                            color: Backend.theme.text3 || "#66f5f5f7"
                            opacity: parent.active ? 0.9 : 0.45
                        }
                    }

                    ColumnLayout {
                        id: contentCol
                        width: pageScroll.width - 68
                        x: 32
                        y: 10
                        spacing: 18

                        // sections that match the search (or the open one)
                        readonly property int shownCount: {
                            var n = 0
                            for (var i = 0; i < children.length; ++i)
                                if (children[i] !== noMatch && children[i].visible) n++
                            return n
                        }

                        // One file per section, in qml/settings/. Each shows itself while it is the
                        // open section (or matches the search) through win.showSec().
                        GeneralSection { win: settingsWin }
                        AppearanceSection { win: settingsWin }
                        SizeSection { win: settingsWin }
                        VisibilitySection { win: settingsWin }
                        MouseSection { win: settingsWin }
                        NotificationsSection { win: settingsWin }
                        PagesSection { win: settingsWin }
                        MediaSection { win: settingsWin }
                        ToolsSection { win: settingsWin }
                        AiSection { win: settingsWin }
                        LauncherSection { win: settingsWin }
                        ShortcutsSection { win: settingsWin }
                        AdvancedSection { win: settingsWin }
                        AboutSection { win: settingsWin }

                        // a search that finds nothing says so, instead of an empty page
                        ColumnLayout {
                            id: noMatch
                            visible: settingsWin.searchQuery.trim().length > 0 && contentCol.shownCount === 0
                            Layout.preferredWidth: contentCol.width
                            Layout.topMargin: 60
                            spacing: 8
                            FluentIcon {
                                Layout.alignment: Qt.AlignHCenter
                                glyph: "search"
                                iconSize: 28
                                iconColor: Backend.theme.text3 || "#66f5f5f7"
                            }
                            Text {
                                Layout.alignment: Qt.AlignHCenter
                                text: "Nothing matches “" + settingsWin.searchQuery.trim() + "”"
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 15
                                font.weight: Font.DemiBold
                                color: Backend.theme.text || "#f5f5f7"
                            }
                            Text {
                                Layout.alignment: Qt.AlignHCenter
                                text: "Try another word, like clock, volume, theme or lyrics."
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 12
                                color: Backend.theme.text2 || "#99f5f5f7"
                            }
                        }
                    }
                }
            }
        }
    }
}
