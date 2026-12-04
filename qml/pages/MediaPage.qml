import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import "../components"

Item {
    id: mediaPage
    readonly property var m: Backend.media || ({})
    property bool previewDragging: false
    property real previewFrac: 0.0
    CascadeBeats { id: beats; pageKey: "media"; count: 4 }

    function fmtSecs(sec) {
        var s = Math.max(0, Math.floor(sec))
        var mn = Math.floor(s / 60)
        var r = s % 60
        return mn + ":" + (r < 10 ? "0" + r : r)
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 22
        anchors.rightMargin: 22
        anchors.topMargin: 15
        anchors.bottomMargin: 4
        spacing: 11

        // Beat 1: Floating Colored-Shadow Album Art + Track Metadata + Live Waveform Pill
        RowLayout {
            Layout.fillWidth: true
            spacing: 15
            opacity: beats.beat(0)
            transform: Translate { y: beats.lift(0) }

            Item {
                Layout.preferredWidth: 74
                Layout.preferredHeight: 74

                MultiEffect {
                    visible: (mediaPage.m.artUrl || "").length > 0
                    source: artCard
                    x: 0
                    y: 0
                    width: 74
                    height: 74
                    autoPaddingEnabled: true
                    shadowEnabled: true
                    shadowBlur: 0.85
                    shadowVerticalOffset: 4
                    shadowColor: mediaPage.m.artColor || "#800a84ff"
                    opacity: (mediaPage.m.playing || false) ? 0.65 : 0.25
                    Behavior on opacity { NumberAnimation { duration: 320 } }
                }

                Rectangle {
                    id: artCard
                    anchors.fill: parent
                    radius: 16
                    color: Backend.theme.raised || "#17171b"
                    border.width: 1
                    border.color: "#28ffffff"
                    clip: true
                    scale: artMa.pressed ? 0.90 : ((mediaPage.m.playing || false) ? 1.0 : 0.93)

                    Behavior on scale { NumberAnimation { duration: 340; easing.type: Easing.OutBack } }

                    RoundedImage {
                        anchors.fill: parent
                        radius: 16
                        source: mediaPage.m.artUrl || ""
                        fillMode: Image.PreserveAspectCrop
                        visible: (mediaPage.m.artUrl || "").length > 0
                        cache: false
                    }
                    // hairline on top of the artwork so it sits crisply on the dark island
                    Rectangle {
                        anchors.fill: parent
                        radius: 16
                        color: "transparent"
                        border.width: 1
                        border.color: "#1fffffff"
                    }

                    FluentIcon {
                        anchors.centerIn: parent
                        visible: (mediaPage.m.artUrl || "").length === 0
                        glyph: "music"
                        iconSize: 26
                        iconColor: Backend.theme.text2 || "#99f5f5f7"
                    }

                    MouseArea {
                        id: artMa
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Backend.dispatch("media:playPause")
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                // Top Source & Equalizer Pill Row
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Rectangle {
                        implicitHeight: 22
                        implicitWidth: srcRow.implicitWidth + 16
                        radius: 11
                        color: srcMa.containsMouse ? "#28ffffff" : "#14ffffff"
                        border.width: 1
                        border.color: "#1effffff"
                        scale: srcMa.pressed ? 0.95 : 1.0

                        Behavior on color { ColorAnimation { duration: 120 } }
                        Behavior on scale { NumberAnimation { duration: 120; easing.type: Easing.OutBack } }

                        Row {
                            id: srcRow
                            anchors.centerIn: parent
                            spacing: 5

                            FluentIcon {
                                glyph: "music"
                                iconSize: 10
                                iconColor: mediaPage.m.artColor || (Backend.theme.accent || "#0a84ff")
                                anchors.verticalCenter: parent.verticalCenter
                            }

                            Text {
                                text: {
                                    var src = mediaPage.m.sourceName || "Media"
                                    var cnt = mediaPage.m.sessionCount || 0
                                    return cnt > 1 ? (src + "  ·  " + cnt + " players") : src
                                }
                                font.family: Backend.theme.fontFamily || "Segoe UI"
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                                color: Backend.theme.text2 || "#b5f5f5f7"
                                anchors.verticalCenter: parent.verticalCenter
                            }
                        }

                        MouseArea {
                            id: srcMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: (mediaPage.m.sessionCount || 0) > 1 ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: {
                                if ((mediaPage.m.sessionCount || 0) > 1) {
                                    Backend.dispatch("media:nextSession")
                                }
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }

                    EqualizerBars {
                        barCount: 5
                        barWidth: 3
                        maxBarHeight: 18
                        barColor: mediaPage.m.artColor || "#ffffff"
                        playing: mediaPage.m.playing || false
                        mode: mediaPage.m.waveformMode !== undefined ? mediaPage.m.waveformMode : 1
                    }
                }

                Text {
                    text: mediaPage.m.title || "Nothing playing"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 17
                    font.weight: Font.DemiBold
                    color: Backend.theme.text || "#f5f5f7"
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                Text {
                    text: (mediaPage.m.artist || "").length > 0 ? mediaPage.m.artist : "Start playback in Spotify, browser, or any media app"
                    font.family: Backend.theme.fontFamily || "Segoe UI"
                    font.pixelSize: 12
                    color: Backend.theme.text2 || "#99f5f5f7"
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
        }

        // Beat 2: Seek Bar with Live Scrub Preview
        RowLayout {
            id: seekRow
            Layout.fillWidth: true
            spacing: 10
            readonly property bool known: mediaPage.m.timelineKnown || false
            readonly property bool counting: mediaPage.m.timelineEstimated || false
            opacity: (known || counting || (mediaPage.m.playing || false) ? 1.0 : 0.5) * beats.beat(1)
            transform: Translate { y: beats.lift(1) }

            Text {
                text: mediaPage.previewDragging
                    ? mediaPage.fmtSecs(mediaPage.previewFrac * (mediaPage.m.durationSecs || 0))
                    : (mediaPage.m.elapsedText || "--:--")
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 11
                font.weight: Font.DemiBold
                font.features: { "tnum": 1 }
                color: mediaPage.previewDragging ? (Backend.theme.text || "#f5f5f7") : (Backend.theme.text2 || "#99f5f5f7")
                Layout.preferredWidth: 40
            }

            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 18

                SliderBar {
                    id: seekSlider
                    anchors.fill: parent
                    visible: seekRow.known
                    enabled: (mediaPage.m.durationSecs || 0) > 0.5
                    from: 0.0
                    to: 1.0
                    value: mediaPage.previewDragging ? mediaPage.previewFrac : (mediaPage.m.progress || 0)
                    trackHeight: 5
                    hoverTrackHeight: 8
                    knobSize: 13
                    fillColor: mediaPage.m.artColor || (Backend.theme.accent || "#0a84ff")
                    onMoved: function(nv) {
                        mediaPage.previewDragging = true
                        mediaPage.previewFrac = nv
                    }
                    onCommitted: function(fv) {
                        mediaPage.previewDragging = false
                        Backend.dispatch("media:seek", fv)
                    }
                }
    
                // Length not reported (browsers often send no timeline until play / pause / seek):
                // a calm track with light sweeping through it while playing, instead of a dead bar.
                Rectangle {
                    id: unknownTrack
                    visible: !seekRow.known
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width
                    height: 5
                    radius: 2.5
                    color: Backend.theme.hover || "#222228"
                    clip: true
    
                    Rectangle {
                        id: sweep
                        width: Math.max(40, unknownTrack.width * 0.28)
                        height: parent.height
                        radius: parent.radius
                        property real t: 0
                        x: -width + t * (unknownTrack.width + width)
                        opacity: (mediaPage.m.playing || false) ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: 300 } }
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0.0; color: "transparent" }
                            GradientStop { position: 0.5; color: mediaPage.m.artColor || (Backend.theme.accent || "#0a84ff") }
                            GradientStop { position: 1.0; color: "transparent" }
                        }
                        NumberAnimation on t {
                            running: unknownTrack.visible && (mediaPage.m.playing || false) && beats.motionOn
                            loops: Animation.Infinite
                            from: 0
                            to: 1
                            duration: 2200
                            easing.type: Easing.InOutSine
                        }
                    }
                }
            }

            Text {
                text: mediaPage.previewDragging
                    ? ("-" + mediaPage.fmtSecs((1.0 - mediaPage.previewFrac) * (mediaPage.m.durationSecs || 0)))
                    : (mediaPage.m.remainText || "--:--")
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 11
                font.weight: Font.DemiBold
                font.features: { "tnum": 1 }
                color: Backend.theme.text2 || "#99f5f5f7"
                horizontalAlignment: Text.AlignRight
                Layout.preferredWidth: 42
            }
        }

        // Beat 3: Sculpted Glass Transport Bar
        Rectangle {
            Layout.alignment: Qt.AlignHCenter
            height: 44
            width: 196
            radius: 22
            color: "#10ffffff"
            border.width: 1
            border.color: "#1affffff"
            opacity: beats.beat(2)
            transform: Translate { y: beats.lift(2) }

            Row {
                anchors.centerIn: parent
                spacing: 14

                IconButton {
                    size: 36
                    glyph: "prev"
                    iconSize: 15
                    normalBg: "transparent"
                    hoverBg: "#20ffffff"
                    iconColor: Backend.theme.text || "#f5f5f7"
                    anchors.verticalCenter: parent.verticalCenter
                    onClicked: Backend.dispatch("media:prev")
                }

                Rectangle {
                    width: 58
                    height: 36
                    radius: 18
                    readonly property bool playingNow: mediaPage.m.playing || false
                    onPlayingNowChanged: if (beats.animScale > 0.01) playPop.restart()
                    color: playMa.containsMouse ? "#ffffff" : "#ebffffff"
                    scale: playMa.pressed ? 0.91 : (playMa.containsMouse ? 1.04 : 1.0)
                    anchors.verticalCenter: parent.verticalCenter

                    Behavior on scale { NumberAnimation { duration: 130; easing.type: Easing.OutBack } }
                    Behavior on color { ColorAnimation { duration: 120 } }

                    FluentIcon {
                        id: playIcon
                        anchors.centerIn: parent
                        glyph: (mediaPage.m.playing || false) ? "pause" : "play"
                        iconSize: 17
                        iconColor: "#0b0b0e"
                    }

                    SequentialAnimation {
                        id: playPop
                        NumberAnimation { target: playIcon; property: "scale"; to: 0.55; duration: 80; easing.type: Easing.InCubic }
                        NumberAnimation { target: playIcon; property: "scale"; to: 1.0; duration: 300; easing.type: Easing.OutBack }
                    }

                    MouseArea {
                        id: playMa
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Backend.dispatch("media:playPause")
                    }
                }

                IconButton {
                    size: 36
                    glyph: "next"
                    iconSize: 15
                    normalBg: "transparent"
                    hoverBg: "#20ffffff"
                    iconColor: Backend.theme.text || "#f5f5f7"
                    anchors.verticalCenter: parent.verticalCenter
                    onClicked: Backend.dispatch("media:next")
                }
            }
        }

        // Beat 4: Volume (speaker toggles mute; wheel over the slider steps it)
        RowLayout {
            id: volRow
            Layout.fillWidth: true
            Layout.leftMargin: 34
            Layout.rightMargin: 34
            spacing: 9
            visible: mediaPage.m.volumeAvailable !== false
            opacity: beats.beat(3)
            transform: Translate { y: beats.lift(3) }

            readonly property bool muted: mediaPage.m.muted || false
            readonly property real level: mediaPage.m.volume !== undefined ? mediaPage.m.volume : 0.5
            property bool dragging: false
            property real dragLevel: 0
            readonly property real shown: dragging ? dragLevel : (muted ? 0 : level)

            IconButton {
                size: 22
                iconSize: 12
                glyph: volRow.muted || volRow.shown <= 0.001 ? "volume-x" : (volRow.shown < 0.34 ? "volume-1" : "volume-3")
                normalBg: "transparent"
                hoverBg: "#20ffffff"
                iconColor: volRow.muted ? (Backend.theme.red || "#ff453a") : (Backend.theme.text2 || "#99f5f5f7")
                onClicked: Backend.dispatch("media:toggleMute")
            }

            SliderBar {
                Layout.fillWidth: true
                Layout.preferredHeight: 16
                from: 0.0
                to: 1.0
                stepSize: 0.01
                value: volRow.shown
                trackHeight: 4
                hoverTrackHeight: 6
                knobSize: 11
                fillColor: volRow.muted ? (Backend.theme.text3 || "#66f5f5f7") : (mediaPage.m.artColor || (Backend.theme.accent || "#0a84ff"))
                onMoved: function(nv) {
                    volRow.dragging = true
                    volRow.dragLevel = nv
                    Backend.dispatch("media:setVolume", nv)
                }
                onCommitted: function(fv) {
                    volRow.dragging = false
                    Backend.dispatch("media:setVolume", fv)
                }
            }

            Text {
                text: Math.round(volRow.shown * 100)
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 10
                font.weight: Font.DemiBold
                font.features: { "tnum": 1 }
                color: Backend.theme.text3 || "#66f5f5f7"
                horizontalAlignment: Text.AlignRight
                Layout.preferredWidth: 22
            }
        }
    }
}
