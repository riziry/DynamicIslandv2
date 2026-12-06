import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import "components"

Item {
    id: toast
    readonly property var ev: Backend.activeEvent || ({})
    readonly property string kind: ev.kind || "system"
    readonly property string evKey: (ev.key || "") + "|" + (ev.title || "")

    // A note coming in is the `notifications` moment: "slide" (the usual) glides and scales its
    // content into place, "fade" leaves it in place and only fades the card in.
    property real enterProg: 1.0
    readonly property bool motionOn: Motion.enabled("notifications")
    readonly property bool slideIn: Motion.style("notifications") !== "fade"
    readonly property real slideP: slideIn ? enterProg : 1.0

    onEvKeyChanged: {
        if (motionOn && visible && (ev.kind || "").length > 0 && kind !== "osd") {
            toastEnterAnim.restart()
        }
    }

    onVisibleChanged: {
        if (visible && motionOn) {
            toastEnterAnim.restart()
        }
    }

    NumberAnimation {
        id: toastEnterAnim
        target: toast
        property: "enterProg"
        from: 0.0
        to: 1.0
        duration: Motion.dur("notifications", 400, 180)
        easing: Motion.curve("notifications", Easing.OutQuint)
    }

    // 1. OSD Slider Card (Volume & Brightness)
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 16 + (1.0 - toast.slideP) * 10.0
        anchors.rightMargin: 16 + (1.0 - toast.slideP) * 10.0
        spacing: 10
        visible: toast.kind === "osd"

        FluentIcon {
            glyph: toast.ev.glyph || "\uE995"
            iconSize: 16
            iconColor: Backend.theme.text || "#f5f5f7"
            Layout.preferredWidth: 22
        }

        SliderBar {
            Layout.fillWidth: true
            Layout.preferredHeight: 22
            from: 0.0
            to: 1.0
            stepSize: 0.01
            value: toast.ev.value !== undefined ? toast.ev.value : 0.5
            trackHeight: 6
            hoverTrackHeight: 8
            alwaysShowKnob: true
            knobSize: 15
            fillColor: Backend.theme.accent || "#0a84ff"
            onMoved: function(nv) {
                Backend.dispatch("osd:drag", { kind: toast.ev.interactiveSlider || "volume", value: nv })
            }
        }

        Text {
            text: toast.ev.valueText || "50"
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 13
            font.weight: Font.DemiBold
            font.features: { "tnum": 1 }
            color: Backend.theme.text || "#f5f5f7"
            horizontalAlignment: Text.AlignRight
            Layout.preferredWidth: 34
        }
    }

    // 2. Charging Card: the battery fills up to the level, a shine runs through the charge,
    //    and the percentage counts up with it.
    RowLayout {
        id: chargeView
        anchors.fill: parent
        anchors.leftMargin: 16 + (1.0 - toast.slideP) * 12.0
        anchors.rightMargin: 16 + (1.0 - toast.slideP) * 12.0
        spacing: 10
        visible: toast.kind === "charging"

        readonly property real level: Math.max(0, Math.min(1, toast.ev.value || 0))
        // the `charging` moment
        readonly property bool motionOn: Motion.enabled("charging")
        property real shown: 0.0
        onVisibleChanged: {
            if (visible && motionOn) {
                fillAnim.stop()
                shown = 0.0
                fillAnim.to = level
                fillAnim.start()
            } else {
                shown = level
            }
        }
        onLevelChanged: {
            fillAnim.stop()
            shown = level
        }
        NumberAnimation {
            id: fillAnim
            target: chargeView
            property: "shown"
            duration: Motion.dur("charging", 900)
            easing: Motion.curve("charging", Easing.OutCubic)
        }

        Item {
            Layout.preferredWidth: 31
            Layout.preferredHeight: 14

            Rectangle {
                id: battBody
                width: 28
                height: 14
                radius: 4
                color: "transparent"
                border.width: 1.5
                border.color: Backend.theme.green || "#30d158"

                Rectangle {
                    id: battFill
                    x: 2
                    y: 2
                    height: 10
                    width: Math.max(2, 24 * chargeView.shown)
                    radius: 2
                    color: Backend.theme.green || "#30d158"
                    clip: true

                    // Shine sweeping through the charge
                    Rectangle {
                        id: shineBand
                        width: 7
                        height: parent.height
                        property real pos: -8
                        x: pos
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0.0; color: "#00ffffff" }
                            GradientStop { position: 0.5; color: "#b0ffffff" }
                            GradientStop { position: 1.0; color: "#00ffffff" }
                        }
                        SequentialAnimation on pos {
                            // a few passes, not forever: nothing on the island loops endlessly
                            running: chargeView.visible && chargeView.motionOn
                            loops: 3
                            NumberAnimation { from: -8; to: 26; duration: Motion.dur("charging", 900); easing: Motion.curve("charging", Easing.InOutSine) }
                            PauseAnimation { duration: Motion.dur("charging", 500) }
                        }
                    }
                }
            }

            // Terminal nub
            Rectangle {
                x: 29
                y: 4.5
                width: 2
                height: 5
                radius: 1
                color: Backend.theme.green || "#30d158"
            }

            // Bolt, punched out of the fill
            FluentIcon {
                anchors.centerIn: battBody
                glyph: ""
                iconSize: 9
                iconColor: Backend.theme.island || "#000000"
                opacity: chargeView.shown > 0.3 ? 0.9 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.ms(200) } }
            }
        }

        Text {
            text: toast.ev.title || "Charging"
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 13
            font.weight: Font.DemiBold
            color: Backend.theme.text || "#f5f5f7"
            Layout.fillWidth: true
        }

        Text {
            text: Math.round(chargeView.shown * 100) + "%"
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 13
            font.weight: Font.Bold
            font.features: { "tnum": 1 }
            color: Backend.theme.green || "#30d158"
        }
    }

    // 3. Track Change Card (`vTrack`)
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 10 + (1.0 - toast.slideP) * 12.0
        anchors.rightMargin: 16 + (1.0 - toast.slideP) * 12.0
        spacing: 11
        visible: toast.kind === "track"

        Rectangle {
            width: Math.max(32, toast.height - 16)
            height: width
            radius: 9
            color: Backend.theme.raised || "#17171b"
            border.width: 1
            border.color: "#1affffff"
            scale: 0.86 + 0.14 * toast.slideP
            clip: true

            RoundedImage {
                anchors.fill: parent
                radius: 9
                source: toast.ev.iconUrl || ""
                fillMode: Image.PreserveAspectCrop
                visible: (toast.ev.iconUrl || "").length > 0
                cache: false
            }

            FluentIcon {
                anchors.centerIn: parent
                visible: (toast.ev.iconUrl || "").length === 0
                glyph: "\uE8D6"
                iconSize: 16
                iconColor: Backend.theme.text2 || "#99f5f5f7"
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1

            Text {
                text: toast.ev.title || ""
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 14
                font.weight: Font.DemiBold
                color: Backend.theme.text || "#f5f5f7"
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            Text {
                visible: (toast.ev.subtitle || "").length > 0
                text: toast.ev.subtitle || ""
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 12
                color: Backend.theme.text2 || "#99f5f5f7"
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
        }
    }

    // 4. App Notification Card (`vNotify`)
    Item {
        anchors.fill: parent
        visible: toast.kind === "notify"

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 10
            anchors.topMargin: 10 + (1.0 - toast.slideP) * 6.0
            anchors.bottomMargin: 12 - (1.0 - toast.slideP) * 6.0
            spacing: 12

            Item {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 44
                Layout.alignment: Qt.AlignTop
                scale: 0.85 + 0.15 * toast.slideP

                Rectangle {
                    anchors.fill: parent
                    radius: 12
                    color: Backend.theme.raised || "#17171b"
                    border.width: 1
                    border.color: "#1cffffff"
                    clip: true

                    RoundedImage {
                        anchors.fill: parent
                        radius: 12
                        source: toast.ev.iconUrl || ""
                        fillMode: Image.PreserveAspectCrop
                        visible: (toast.ev.iconUrl || "").length > 0
                        cache: false
                    }

                    FluentIcon {
                        anchors.centerIn: parent
                        visible: (toast.ev.iconUrl || "").length === 0
                        glyph: "\uEA8F"
                        iconSize: 18
                        iconColor: Backend.theme.text2 || "#99f5f5f7"
                    }
                }

                Rectangle {
                    id: countBadge
                    visible: (toast.ev.count || 1) > 1
                    // bump when another message from the same app stacks onto this card
                    readonly property int cnt: toast.ev.count || 1
                    onCntChanged: if (cnt > 1 && toast.motionOn) badgePop.restart()
                    SequentialAnimation {
                        id: badgePop
                        NumberAnimation { target: countBadge; property: "scale"; to: 1.35; duration: Motion.dur("notifications", 110); easing.type: Motion.enter }
                        NumberAnimation { target: countBadge; property: "scale"; to: 1.0; duration: Motion.dur("notifications", 320); easing.type: Motion.pop }
                    }
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.rightMargin: -5
                    anchors.topMargin: -5
                    width: Math.max(18, countTxt.implicitWidth + 8)
                    height: 18
                    radius: 9
                    color: Backend.theme.red || "#ff453a"
                    border.width: 2
                    border.color: Backend.theme.island || "#000000"

                    Text {
                        id: countTxt
                        anchors.centerIn: parent
                        text: (toast.ev.count || 1) > 9 ? "9+" : (toast.ev.count || 1).toString()
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 10
                        font.weight: Font.Bold
                        color: "#ffffff"
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                RowLayout {
                    spacing: 4
                    Text {
                        text: toast.ev.appName || "App"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        color: Backend.theme.text2 || "#99f5f5f7"
                    }
                    Text {
                        text: "· now"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 11
                        color: Backend.theme.text3 || "#66f5f5f7"
                    }
                }

                Text {
                    text: toast.ev.title || ""
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                Text {
                    visible: (toast.ev.body || "").length > 0
                    text: toast.ev.body || ""
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 12
                    color: Backend.theme.text2 || "#99f5f5f7"
                    wrapMode: Text.WordWrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }

            IconButton {
                Layout.alignment: Qt.AlignTop
                size: 24
                glyph: "\uE711"
                iconSize: 9
                onClicked: Backend.dispatch("event:dismiss")
            }
        }

        // Countdown progress bar along bottom
        Rectangle {
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 6
            anchors.horizontalCenter: parent.horizontalCenter
            width: (parent.width - 80) * Math.max(0, Math.min(1, toast.ev.fracLeft !== undefined ? toast.ev.fracLeft : 1.0))
            height: 2
            radius: 1
            color: "#3df5f5f7"
            Behavior on width { NumberAnimation { duration: Motion.ms(90); easing.type: Easing.Linear } }
        }
    }

    // 5. Welcome Greeting Card (`vWelcome`)
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 15 + (1.0 - toast.slideP) * 10.0
        anchors.rightMargin: 18
        spacing: 13
        visible: toast.kind === "welcome"

        Rectangle {
            width: 44
            height: 44
            radius: 22
            scale: 0.82 + 0.18 * toast.slideP
            color: toast.ev.accent || "#ff9f0a"

            FluentIcon {
                anchors.centerIn: parent
                glyph: toast.ev.glyph || "\uE706"
                iconSize: 20
                iconColor: "#ffffff"
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            Text {
                text: toast.ev.title || ""
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 16
                font.weight: Font.DemiBold
                color: Backend.theme.text || "#f5f5f7"
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            Text {
                text: toast.ev.subtitle || ""
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 12
                color: Backend.theme.text2 || "#99f5f5f7"
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
        }
    }

    // 6. File Drop Prompt (`vDrop`): marching dashed outline + bobbing arrow
    Item {
        id: dropView
        anchors.fill: parent
        visible: toast.kind === "drop"

        property real dash: 0
        property real bob: 0
        // the `drop` moment
        readonly property bool live: visible && Motion.enabled("drop")

        NumberAnimation on dash {
            running: dropView.live
            loops: Animation.Infinite
            from: 7
            to: 0
            duration: Motion.dur("drop", 650)
        }
        SequentialAnimation on bob {
            running: dropView.live
            loops: Animation.Infinite
            NumberAnimation { from: 0; to: -4; duration: Motion.dur("drop", 520); easing.type: Motion.wave }
            NumberAnimation { from: -4; to: 0; duration: Motion.dur("drop", 520); easing.type: Motion.wave }
        }

        Item {
            id: dropFrame
            anchors.fill: parent
            anchors.margins: 10
            scale: 0.94 + 0.06 * toast.slideP

            Rectangle {
                anchors.fill: parent
                radius: 22
                color: Backend.theme.accentSoft || "#2e0a84ff"
            }

            Shape {
                anchors.fill: parent
                layer.enabled: true
                layer.samples: 4

                ShapePath {
                    strokeWidth: 1.6
                    strokeColor: Backend.theme.accent || "#0a84ff"
                    fillColor: "transparent"
                    strokeStyle: ShapePath.DashLine
                    dashPattern: [4, 3]
                    dashOffset: dropView.dash
                    capStyle: ShapePath.RoundCap

                    PathRectangle {
                        x: 0.8
                        y: 0.8
                        width: dropFrame.width - 1.6
                        height: dropFrame.height - 1.6
                        radius: 21
                    }
                }
            }

            Column {
                anchors.centerIn: parent
                spacing: 6

                FluentIcon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    glyph: ""
                    iconSize: 24
                    iconColor: Backend.theme.accent || "#0a84ff"
                    transform: Translate { y: dropView.bob }
                }

                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "Drop to add to Shelf"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 14
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                }
            }
        }
    }

    // 7. Generic System Event Card (`vSystem`)
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 11 + (1.0 - toast.slideP) * 10.0
        anchors.rightMargin: 18
        spacing: 11
        visible: toast.kind === "system"

        Rectangle {
            width: 34
            height: 34
            radius: 17
            scale: 0.84 + 0.16 * toast.slideP
            color: toast.ev.accent || (Backend.theme.accent || "#0a84ff")

            FluentIcon {
                anchors.centerIn: parent
                glyph: toast.ev.glyph || "\uE945"
                iconSize: 15
                iconColor: "#ffffff"
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1

            Text {
                text: toast.ev.title || ""
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 14
                font.weight: Font.DemiBold
                color: Backend.theme.text || "#f5f5f7"
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            Text {
                visible: (toast.ev.subtitle || "").length > 0
                text: toast.ev.subtitle || ""
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 12
                color: Backend.theme.text2 || "#99f5f5f7"
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
        }
    }
}
