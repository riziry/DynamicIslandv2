import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import "components"

Window {
    id: wizWin
    readonly property var s: Backend.settings || ({})
    readonly property var wState: Backend.windows || ({})
    readonly property int step: wState.wizardStep || 0
    property real stepEnter: 1.0
    property int prevStep: 0
    property real stepDir: 1.0

    onStepChanged: {
        stepDir = step >= prevStep ? 1.0 : -1.0
        prevStep = step
        wizStepAnim.restart()
    }

    NumberAnimation {
        id: wizStepAnim
        target: wizWin
        property: "stepEnter"
        from: 0.0
        to: 1.0
        duration: Motion.normal
        easing.type: Easing.OutQuint
    }

    property bool doInstall: !(wState.runningInstalled || false)
    property bool desktopShortcut: wState.hasDesktopShortcut || false
    property bool startWithWindows: (wState.startup || false) || (wState.firstRun || false)

    width: Math.min(760, Screen.desktopAvailableWidth - 40)
    height: Math.min(560, Screen.desktopAvailableHeight - 40)
    x: Math.round((Screen.width - width) * 0.5)
    y: Math.round((Screen.height - height) * 0.5)
    visible: wState.wizardOpen || false
    color: "transparent"
    objectName: "wizardWindow"
    title: Backend.appName + " Setup"
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Window
    // Loaded by a Loader with no window of its own: without this, Qt 6.7+ makes the Loader
    // the transient parent and defers showing this window forever.
    transientParent: null

    onVisibleChanged: {
        if (visible) {
            Backend.registerAuxWindow("wizard", wizWin)
            doInstall = !(wState.runningInstalled || false)
            desktopShortcut = wState.hasDesktopShortcut || false
            startWithWindows = (wState.startup || false) || (wState.firstRun || false)
            wizWin.requestActivate()
        }
    }

    function goNext() {
        if (step === 1) {
            Backend.dispatch("wizard:install", {
                doInstall: wizWin.doInstall,
                desktop: wizWin.desktopShortcut,
                startup: wizWin.startWithWindows
            })
            return
        }
        if (step >= 7) {
            Backend.dispatch("wizard:finish", true)
            return
        }
        Backend.dispatch("wizard:setStep", step + 1)
    }

    Rectangle {
        anchors.fill: parent
        radius: 16
        color: Backend.theme.surface || "#0e0e12"
        border.width: 1
        border.color: Backend.theme.hairline || "#22ffffff"
        clip: true
        focus: true

        Keys.onEscapePressed: Backend.dispatch("wizard:finish", false)

        // Top Drag Area
        MouseArea {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            height: 58
            onPressed: Backend.startWindowDrag(wizWin)
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.leftMargin: 32
            anchors.rightMargin: 28
            anchors.topMargin: 22
            anchors.bottomMargin: 24
            spacing: 16

            // Header Bar (8 Progress Dots + Step Label + Skip/Close Button)
            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                Row {
                    spacing: 5
                    Repeater {
                        model: 8
                        delegate: Rectangle {
                            height: 6
                            width: index === wizWin.step ? 18 : 6
                            radius: 3
                            color: index <= wizWin.step
                                ? (Backend.theme.accent || "#0a84ff")
                                : (Backend.theme.hairline || "#24ffffff")
                            Behavior on width { NumberAnimation { duration: Motion.normal; easing.type: Motion.pop } }
                        }
                    }
                }

                Text {
                    text: {
                        if (wizWin.step >= 1 && wizWin.step <= 6) {
                            var names = ["", "Install", "You", "Look", "Pages", "Notifications & AI", "Shortcuts"]
                            return "Step " + wizWin.step + " of 6 · " + names[wizWin.step]
                        }
                        return ""
                    }
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 12
                    color: Backend.theme.text3 || "#66f5f5f7"
                    Layout.fillWidth: true
                }

                IconButton {
                    size: 30
                    glyph: "\uE711"
                    iconSize: 10
                    onClicked: Backend.dispatch("wizard:finish", false)
                }
            }

            // Step Stage
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                opacity: 0.25 + 0.75 * wizWin.stepEnter
                transform: Translate { x: (1.0 - wizWin.stepEnter) * 18.0 * wizWin.stepDir }

                // Step 0: Welcome
                Column {
                    anchors.centerIn: parent
                    spacing: 14
                    visible: wizWin.step === 0

                    Rectangle {
                        id: heroPill
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 204
                        height: 46
                        radius: 23
                        color: "#000000"
                        border.width: 1
                        border.color: Backend.theme.accentEdge || "#730a84ff"

                        SequentialAnimation on scale {
                            running: wizWin.visible && wizWin.step === 0
                            loops: Animation.Infinite
                            NumberAnimation { from: 1.0; to: 1.04; duration: Motion.ms(1800); easing.type: Easing.InOutSine }
                            NumberAnimation { from: 1.04; to: 1.0; duration: Motion.ms(1800); easing.type: Easing.InOutSine }
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 14
                            spacing: 10

                            Rectangle {
                                width: 26; height: 26; radius: 7
                                color: Backend.theme.accent || "#0a84ff"
                                FluentIcon {
                                    anchors.centerIn: parent
                                    glyph: "\uE8D6"; iconSize: 12; iconColor: "#ffffff"
                                }
                            }

                            Text {
                                text: "Now playing"
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 13; font.weight: Font.DemiBold
                                color: "#f5f5f7"
                                Layout.fillWidth: true
                            }

                            EqualizerBars {
                                barCount: 4; barWidth: 3; maxBarHeight: 16
                                barColor: Backend.theme.accent || "#0a84ff"
                                playing: true; mode: 0
                            }
                        }
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Welcome to " + Backend.appName
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 28; font.weight: Font.DemiBold
                        color: Backend.theme.text || "#f5f5f7"
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 500
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        text: "A living notch at the top of your screen: music, timers, notifications, files, AI chat and more.\nLet's set it up — it takes about a minute."
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 14
                        lineHeight: 1.35
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }
                }

                // Step 1: Install
                ColumnLayout {
                    anchors.fill: parent
                    spacing: 14
                    visible: wizWin.step === 1

                    ColumnLayout {
                        spacing: 3
                        Text {
                            text: (wizWin.wState.runningInstalled || false) ? "Installed" : "Install on this PC"
                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 24; font.weight: Font.DemiBold
                            color: Backend.theme.text || "#f5f5f7"
                        }
                        Text {
                            text: "Copies " + Backend.appName + " to your user Programs folder (no admin needed), with Start Menu & Apps & features entries."
                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 13
                            color: Backend.theme.text2 || "#99f5f5f7"
                            wrapMode: Text.WordWrap; Layout.fillWidth: true
                        }
                    }

                    SettingCard {
                        SettingRow {
                            visible: !(wizWin.wState.runningInstalled || false)
                            title: "Install to user folder"
                            desc: wizWin.wState.installDir || "%LOCALAPPDATA%\\Programs\\DynamicIsland"
                            ToggleSwitch {
                                checked: wizWin.doInstall
                                onToggled: function(v) { wizWin.doInstall = v }
                            }
                        }
                        SettingRow {
                            title: "Start with Windows"
                            desc: "The island appears right after you sign in."
                            ToggleSwitch {
                                checked: wizWin.startWithWindows
                                onToggled: function(v) { wizWin.startWithWindows = v }
                            }
                        }
                        SettingRow {
                            title: "Desktop shortcut"
                            ToggleSwitch {
                                checked: wizWin.desktopShortcut
                                onToggled: function(v) { wizWin.desktopShortcut = v }
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }
                }

                // Step 2: You
                ColumnLayout {
                    anchors.fill: parent
                    spacing: 14
                    visible: wizWin.step === 2

                    ColumnLayout {
                        spacing: 3
                        Text { text: "What should we call you?"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 24; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                        Text { text: "Your name appears in the greeting, on Home and in the AI chat."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 13; color: Backend.theme.text2 || "#99f5f5f7" }
                    }

                    Rectangle {
                        Layout.fillWidth: true; height: 44; radius: 12
                        color: Backend.theme.raised || "#17171b"
                        border.width: 1; border.color: Backend.theme.accentEdge || "#730a84ff"
                        TextInput {
                            clip: true
                            id: wizNameInput
                            anchors.fill: parent; anchors.leftMargin: 14; anchors.rightMargin: 14
                            verticalAlignment: TextInput.AlignVCenter
                            font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 15
                            color: Backend.theme.text || "#f5f5f7"
                            // Seeded once, not bound: every keystroke saves the trimmed name, and a binding
                            // would feed it straight back (a binding loop that also ate the space between
                            // first and last name as you typed it).
                            Component.onCompleted: text = wizWin.s.UserName || ""
                            Text {
                                visible: wizNameInput.text.length === 0
                                anchors.verticalCenter: parent.verticalCenter
                                text: "Your name (optional)"
                                font: wizNameInput.font; color: Backend.theme.text3 || "#66f5f5f7"
                            }
                            onTextChanged: Backend.dispatch("settings:set", { key: "UserName", value: text.trim() })
                            onAccepted: wizWin.goNext()
                        }
                    }

                    SettingCard {
                        SettingRow {
                            title: "Say hello on start"
                            ToggleSwitch {
                                checked: wizWin.s.Welcome !== false
                                onToggled: function(v) { Backend.dispatch("settings:set", { key: "Welcome", value: v }) }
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

                    Item { Layout.fillHeight: true }
                }

                // Step 3: Look
                ColumnLayout {
                    anchors.fill: parent
                    spacing: 14
                    visible: wizWin.step === 3

                    ColumnLayout {
                        spacing: 3
                        Text { text: "Make it yours"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 24; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                        Text { text: "Everything changes live on the island at the top of your screen."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 13; color: Backend.theme.text2 || "#99f5f5f7" }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        Repeater {
                            model: [
                                { id: 0, title: "Pill", sub: "Floats below the top edge" },
                                { id: 1, title: "Notch", sub: "Hangs from the top edge" }
                            ]
                            delegate: Rectangle {
                                Layout.fillWidth: true; height: 86; radius: 14
                                color: Backend.theme.raised || "#17171b"
                                border.width: (wizWin.s.Style || 0) === modelData.id ? 2 : 1
                                border.color: (wizWin.s.Style || 0) === modelData.id
                                    ? (Backend.theme.accent || "#0a84ff")
                                    : (Backend.theme.hairline || "#18ffffff")

                                Column {
                                    anchors.centerIn: parent; spacing: 4
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: modelData.title
                                        font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 14; font.weight: Font.DemiBold
                                        color: Backend.theme.text || "#f5f5f7"
                                    }
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: modelData.sub
                                        font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 11
                                        color: Backend.theme.text2 || "#99f5f5f7"
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                    onClicked: Backend.dispatch("settings:set", { key: "Style", value: modelData.id })
                                }
                            }
                        }
                    }

                    SettingCard {
                        SettingRow {
                            title: "Theme"
                            Row {
                                spacing: 6
                                Repeater {
                                    model: (Backend.theme.palettes || []).slice(1, 9)
                                    delegate: Rectangle {
                                        width: 34; height: 34; radius: 17
                                        color: modelData.surface || "#111"
                                        border.width: (wizWin.s.Palette || "oled") === modelData.key ? 2 : 1
                                        border.color: (wizWin.s.Palette || "oled") === modelData.key
                                            ? (Backend.theme.accent || "#0a84ff")
                                            : "#33ffffff"
                                        Rectangle {
                                            anchors.centerIn: parent
                                            width: 14; height: 14; radius: 7
                                            color: modelData.accent || "#0a84ff"
                                        }
                                        MouseArea {
                                            anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                            onClicked: Backend.dispatch("settings:set", { key: "Palette", value: modelData.key })
                                        }
                                    }
                                }
                            }
                        }
                        SettingRow {
                            title: "Typeface"
                            SegmentedControl {
                                model: ["Inter", "Segoe UI", "JetBrains"]
                                segWidth: 84
                                currentIndex: (wizWin.s.Font === 0) ? 0 : ((wizWin.s.Font === 1) ? 1 : 2)
                                onSelected: function(i) {
                                    Backend.dispatch("settings:set", { key: "Font", value: [0, 1, 3][i] })
                                }
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }
                }

                // Step 4: Pages
                ColumnLayout {
                    anchors.fill: parent
                    spacing: 14
                    visible: wizWin.step === 4

                    ColumnLayout {
                        spacing: 3
                        Text { text: "Pick your pages"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 24; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                        Text { text: "Turn off what you won't use — you can reorder them any time in Settings → Pages & Home."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 13; color: Backend.theme.text2 || "#99f5f5f7" }
                    }

                    GridLayout {
                        Layout.fillWidth: true
                        columns: 2
                        columnSpacing: 10
                        rowSpacing: 8

                        Repeater {
                            model: (wizWin.s.pageRows || []).filter(function(r) { return r.canHide })
                            delegate: Rectangle {
                                Layout.fillWidth: true; height: 48; radius: 12
                                color: Backend.theme.raised || "#17171b"
                                border.width: 1; border.color: Backend.theme.hairline || "#18ffffff"

                                RowLayout {
                                    anchors.fill: parent; anchors.leftMargin: 14; anchors.rightMargin: 12; spacing: 10
                                    FluentIcon {
                                        glyph: modelData.glyph || "\uE80F"; iconSize: 15
                                        iconColor: Backend.theme.accent || "#0a84ff"
                                    }
                                    Text {
                                        text: modelData.label || ""
                                        font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 13; font.weight: Font.Medium
                                        color: Backend.theme.text || "#f5f5f7"
                                        Layout.fillWidth: true
                                    }
                                    ToggleSwitch {
                                        checked: modelData.visible !== false
                                        onToggled: Backend.dispatch("settings:togglePageVis", modelData.key)
                                    }
                                }
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }
                }

                // Step 5: Notifications & AI
                ColumnLayout {
                    anchors.fill: parent
                    spacing: 14
                    visible: wizWin.step === 5

                    ColumnLayout {
                        spacing: 3
                        Text { text: "Notifications & AI"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 24; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                        Text { text: "Both are optional and can be customized later in Settings."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 13; color: Backend.theme.text2 || "#99f5f5f7" }
                    }

                    SettingCard {
                        SettingRow {
                            title: "Notifications from other apps"
                            ToggleSwitch {
                                checked: wizWin.s.EvApps !== false
                                onToggled: function(v) { Backend.dispatch("settings:set", { key: "EvApps", value: v }) }
                            }
                        }
                        SettingRow {
                            title: "System events"
                            desc: "Volume, battery, charging, Bluetooth, Wi-Fi…"
                            ToggleSwitch {
                                checked: (wizWin.s.EvVolume !== false) || (wizWin.s.EvCharging !== false)
                                onToggled: function(v) { Backend.dispatch("settings:toggleSystemEventsMaster", v) }
                            }
                        }
                    }

                    SettingCard {
                        SettingRow {
                            title: "AI chat"
                            desc: "Sign in through the official CLI in your browser, or skip for now."
                            SegmentedControl {
                                model: ["Claude", "Gemini", "GPT"]
                                segWidth: 74
                                currentIndex: {
                                    var p = wizWin.s.AiProvider || "claude"
                                    return p === "gemini" ? 1 : (p === "gpt" ? 2 : 0)
                                }
                                onSelected: function(i) {
                                    Backend.dispatch("ai:setProvider", ["claude", "gemini", "gpt"][i])
                                }
                            }
                            PillButton {
                                glyph: "\uE77B"; text: "Sign in"
                                onClicked: Backend.dispatch("ai:signIn", wizWin.s.AiProvider || "claude")
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }
                }

                // Step 6: Shortcuts Summary
                ColumnLayout {
                    anchors.fill: parent
                    spacing: 14
                    visible: wizWin.step === 6

                    ColumnLayout {
                        spacing: 3
                        Text { text: "Good to know"; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 24; font.weight: Font.DemiBold; color: Backend.theme.text || "#f5f5f7" }
                        Text { text: "Quick shortcuts and gestures (all customizable in Settings → Shortcuts)."; font.family: Backend.theme.fontFamily || "Segoe UI"; font.pixelSize: 13; color: Backend.theme.text2 || "#99f5f5f7" }
                    }

                    SettingCard {
                        Repeater {
                            model: [
                                { k: "Ctrl+Alt+I", d: "Open / close the island" },
                                { k: "Alt+Space", d: "Launcher (search apps, calculate, run commands)" },
                                { k: "Ctrl+Alt+C", d: "AI chat" },
                                { k: "Ctrl+Alt+W", d: "Wallpaper picker" },
                                { k: "Ctrl+Alt+S", d: "Settings" },
                                { k: "Hover / Click / Drop", d: "Open pages · Right-click for menu · Drop files onto Shelf" }
                            ]
                            delegate: SettingRow {
                                title: modelData.d
                                Rectangle {
                                    height: 26; width: kLbl.implicitWidth + 18; radius: 8
                                    color: Backend.theme.surface || "#0b0b0d"
                                    border.width: 1; border.color: Backend.theme.hairline || "#20ffffff"
                                    Text {
                                        id: kLbl; anchors.centerIn: parent
                                        text: modelData.k
                                        font.family: Backend.theme.monoFontFamily || "Consolas"; font.pixelSize: 12
                                        color: Backend.theme.accent || "#0a84ff"
                                    }
                                }
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }
                }

                // Step 7: Done
                Column {
                    anchors.centerIn: parent
                    spacing: 14
                    visible: wizWin.step === 7

                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 78; height: 78; radius: 39
                        color: Backend.theme.greenSoft || "#2e30d158"
                        FluentIcon {
                            anchors.centerIn: parent
                            glyph: "\uE73E"; iconSize: 34
                            iconColor: Backend.theme.green || "#30d158"
                        }
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: {
                            var nm = (wizWin.s.UserName || "").trim()
                            return "You're all set" + (nm.length > 0 ? (", " + nm) : "") + "!"
                        }
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 28; font.weight: Font.DemiBold
                        color: Backend.theme.text || "#f5f5f7"
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Click Finish to open " + Backend.appName + "."
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 13
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }
                }
            }

            // Footer Bar
            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                PillButton {
                    visible: wizWin.step < 7
                    pillHeight: 36
                    text: "Skip setup"
                    onClicked: Backend.dispatch("wizard:finish", false)
                }

                Item { Layout.fillWidth: true }

                PillButton {
                    visible: wizWin.step > 0
                    pillHeight: 36
                    hPad: 22
                    text: "Back"
                    onClicked: Backend.dispatch("wizard:setStep", wizWin.step - 1)
                }

                PillButton {
                    pillHeight: 36
                    hPad: 26
                    primary: true
                    text: {
                        if (wizWin.step === 0) return "Get started"
                        if (wizWin.step === 1 && wizWin.doInstall && !(wizWin.wState.runningInstalled || false)) return "Install"
                        if (wizWin.step === 7) return "Finish"
                        return "Next"
                    }
                    onClicked: wizWin.goNext()
                }
            }
        }
    }
}
