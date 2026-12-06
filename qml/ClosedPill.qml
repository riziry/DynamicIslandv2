import QtQuick
import "components"

Item {
    id: pill
    property string mode: Backend.island.closedMode || "idle"
    property real pillH: Backend.island.pillH || 34
    property bool miniPeek: Backend.island.miniPeek || false
    property color pingColor: "transparent"
    property real pingScaleX: 1.0
    // the countdown's colour: orange, or green during a Focus break
    readonly property color timerTint: (Backend.timer.phase === "break" || Backend.timer.phase === "long")
        ? (Backend.theme.green || "#30d158")
        : (Backend.theme.orange || "#ff9f0a")

    // Privacy dots: the pill is wider by `inset` while an app uses the camera / microphone, and
    // right-hand content steps left by the same amount (eased, in step with the body spring).
    readonly property var privacy: Backend.island.privacy || ({})
    readonly property bool camOn: privacy.cam || false
    readonly property bool micOn: privacy.mic || false
    property real privacyInset: privacy.inset || 0
    Behavior on privacyInset {
        enabled: pill.motionOn
        NumberAnimation { duration: Motion.dur("pill", 360); easing: Motion.curve("pill", Easing.OutCubic) }
    }

    // Centre-outward "ears in" choreography: content glides in from the pill's ends
    property real earsSpread: 1.0
    // the pill's own content motion is the `pill` moment (under `content`)
    readonly property bool motionOn: Motion.enabled("pill")

    onModeChanged: {
        if (motionOn && mode !== "mini" && visible) {
            earsAnim.restart()
        }
    }

    onVisibleChanged: {
        if (visible && motionOn && mode !== "mini") {
            earsAnim.restart()
        }
    }

    // Synced lyrics on the music pill: it widens for the song's lines (once per song) and the
    // line being sung rolls through its middle. Taking or dropping the lyrics width replays the
    // ears-in glide, like a change of activity.
    readonly property var lyric: Backend.island.pillLyric || ({})
    readonly property bool lyricOn: lyric.on || false
    // Without a lyric line, the song and its artist sit between the artwork and the bars
    // (Settings → Media → "Song on the closed island"); the Rust side widened the pill for them.
    readonly property var track: Backend.island.pillTrack || ({})
    readonly property bool trackOn: (track.on || false) && !lyricOn
    onLyricOnChanged: {
        if (motionOn && visible && mode === "media") {
            earsAnim.restart()
        }
    }

    NumberAnimation {
        id: earsAnim
        target: pill
        property: "earsSpread"
        from: 0.0
        to: 1.0
        duration: Motion.dur("pill", 440, 180)
        easing: Motion.curve("pill", Easing.OutQuint)
    }

    // A note over a fullscreen app: the tab stretches in its color instead of opening (the `ping`
    // moment). With the moment off it only lights up in that color for a moment, without moving.
    function triggerMiniPing(colHex) {
        pingColor = colHex
        pingAnim.stop()
        pingStill.stop()
        if (Motion.enabled("ping")) {
            pingAnim.restart()
        } else {
            pingScaleX = 1.0
            pingStill.restart()
        }
    }

    SequentialAnimation {
        id: pingAnim
        NumberAnimation { target: pill; property: "pingScaleX"; from: 1.0; to: 1.0 + 0.9 * Motion.strength("ping"); duration: Motion.dur("ping", 220); easing: Motion.curve("ping", Motion.pop) }
        PauseAnimation { duration: Motion.dur("ping", 680) }
        NumberAnimation { target: pill; property: "pingScaleX"; to: 1.0; duration: Motion.dur("ping", 500); easing: Motion.curve("ping", Easing.OutCubic) }
        ScriptAction { script: pill.pingColor = "transparent" }
    }
    Timer {
        id: pingStill
        interval: 1400
        onTriggered: pill.pingColor = "transparent"
    }

    // One privacy dot: pops in (overshoot) and shrinks away; its slot narrows with it so the other
    // dot slides over instead of jumping. No looping animation: the pill sits over games and video.
    component PrivacyDot: Item {
        id: pd
        property bool on: false
        property color tint: "#30d158"
        property real size: 6
        property real gap: 3
        width: on ? size + gap : 0
        height: size
        Behavior on width {
            enabled: pill.motionOn
            NumberAnimation { duration: Motion.dur("pill", 260); easing: Motion.curve("pill", Easing.OutCubic) }
        }
        // a soft halo so the dot reads on light palettes and over the artwork's glow
        Rectangle {
            x: -2; y: -2
            width: pd.size + 4; height: width; radius: width / 2
            color: pd.tint
            opacity: 0.22 * dot.scale
        }
        Rectangle {
            id: dot
            width: pd.size; height: width; radius: width / 2
            color: pd.tint
            scale: pd.on ? 1.0 : 0.0
            Behavior on scale {
                enabled: pill.motionOn
                NumberAnimation { duration: Motion.dur("pill", 340); easing.type: Motion.pop; easing.overshoot: 2.2 }
            }
        }
    }

    // 0. Privacy dots on the pill (camera, then microphone)
    Row {
        id: pillDots
        visible: pill.mode === "idle" || pill.mode === "media" || pill.mode === "timer"
        readonly property bool alone: pill.privacy.dotsOnly || false
        anchors.verticalCenter: parent.verticalCenter
        anchors.right: alone ? undefined : parent.right
        anchors.rightMargin: 9
        anchors.horizontalCenter: alone ? parent.horizontalCenter : undefined
        anchors.horizontalCenterOffset: 1.5
        layoutDirection: Qt.RightToLeft
        opacity: 0.4 + 0.6 * pill.earsSpread
        PrivacyDot { on: pill.micOn; tint: Backend.theme.orange || "#ff9f0a" }
        PrivacyDot { on: pill.camOn; tint: Backend.theme.green || "#30d158" }
    }

    // 1. Mini Tuck Tab (`vMini`)
    Item {
        anchors.fill: parent
        visible: pill.mode === "mini"

        Rectangle {
            id: handle
            anchors.centerIn: parent
            anchors.verticalCenterOffset: 0.5
            height: pill.miniPeek ? 4 : 3
            radius: height * 0.5
            width: {
                if (Backend.timer.running) return pill.miniPeek ? 52 : 38
                return pill.miniPeek ? 34 : 24
            }
            transform: Scale {
                origin.x: handle.width * 0.5
                origin.y: handle.height * 0.5
                xScale: pill.pingScaleX
            }
            color: {
                // (a color is never === a string, so test the alpha: `!== "transparent"` was always
                // true and left the handle invisible)
                if (pill.pingColor.a > 0) return pill.pingColor
                if (Backend.timer.running) return Backend.theme.hairline || "#28ffffff"
                if (Backend.media.playing) return Backend.media.artColor || "#ffffff"
                return pill.miniPeek ? "#8cf5f5f7" : "#4df5f5f7"
            }

            Behavior on width { NumberAnimation { duration: Motion.ms(220); easing.type: Motion.enter } }

            // privacy dots ride beside the handle (the tab has no room inside)
            Row {
                anchors.left: parent.right
                anchors.leftMargin: 3
                anchors.verticalCenter: parent.verticalCenter
                PrivacyDot { on: pill.camOn; tint: Backend.theme.green || "#30d158"; size: 4; gap: 2 }
                PrivacyDot { on: pill.micOn; tint: Backend.theme.orange || "#ff9f0a"; size: 4; gap: 2 }
            }

            // (No endless "breathing" here: the mini tab shows during fullscreen video and games, where
            // a 60 fps overlay repaint would cost the very frames you are watching. The art-coloured
            // handle already says "music is playing".)

            Rectangle {
                visible: Backend.timer.running || false
                width: parent.width * Math.max(0, Math.min(1, Backend.timer.progress || 0))
                height: parent.height
                radius: parent.radius
                color: pill.timerTint
            }
        }
    }

    // Shared-element collapse: the Home page's big clock shrinks and glides into the pill's clock.
    // `flyFrom` measures both at the moment the island starts closing; `fly` then runs 1 -> 0.
    readonly property string pillClock: Backend.island.pillClock || ""
    readonly property int clockSep: pillClock.indexOf("  ·  ")
    readonly property string clockDate: clockSep >= 0 ? pillClock.substring(0, clockSep + 5)
        : (pillClock.indexOf(":") >= 0 ? "" : pillClock)
    readonly property string clockTime: clockSep >= 0 ? pillClock.substring(clockSep + 5)
        : (pillClock.indexOf(":") >= 0 ? pillClock : "")

    // The flight rides the island's own height spring (set by IslandWindow), so the clock lands on
    // exactly the same beat as the body closing around it, at whatever speed/springiness is set.
    property real springH: 0     // live body height
    property real restH: 0       // closed body height the spring is heading to
    property bool flyActive: false
    property real flyStartH: 0
    readonly property real fly: {
        if (!flyActive) return 0.0
        var span = flyStartH - restH
        if (span <= 1) return 0.0
        return Math.max(0.0, Math.min(1.0, (springH - restH) / span))
    }
    property real flyDX: 0
    property real flyDY: 0
    property real flyS: 1.0

    function endFly() { flyActive = false }

    function flyFrom(hero) {
        // the `fly` moment: off, the pill's clock simply comes in with the rest
        if (!hero || !Motion.enabled("fly") || (Backend.island.closedMode || "idle") !== "idle" || clockTime.length === 0) return
        idleRow.forceLayout()
        clockRow.forceLayout()
        var h0 = hero.mapToItem(pill, 0, 0)
        var h1 = hero.mapToItem(pill, 0, hero.height)
        var t0 = timeText.mapToItem(pill, 0, 0)
        var heroH = h1.y - h0.y
        if (heroH <= 1 || timeText.height <= 1) return
        // the Row's own entrance offset is part of t0; it fades out as the ears settle, close enough
        flyS = heroH / timeText.height
        flyDX = h0.x - t0.x
        flyDY = h0.y - t0.y
        // normalise against where the spring is right now (it may already have moved a frame)
        flyStartH = springH
        flyActive = flyStartH - restH > 1
    }

    // 2. Idle Clock + Date + Shelf Badge (`vIdle`)
    Row {
        id: idleRow
        anchors.centerIn: parent
        anchors.horizontalCenterOffset: -pill.privacyInset * 0.5
        anchors.verticalCenterOffset: (1.0 - pill.earsSpread) * 4.0 * (1.0 - pill.fly)
        spacing: 10
        visible: pill.mode === "idle" && !(pill.privacy.dotsOnly || false)
        opacity: 0.35 + 0.65 * Math.max(pill.earsSpread, pill.fly)

        Row {
            id: clockRow
            visible: pill.pillClock.length > 0
            anchors.verticalCenter: parent.verticalCenter

            RollingText {
                visible: pill.clockDate.length > 0
                text: pill.clockDate
                pixelSize: 13
                weight: Font.DemiBold
                color: Backend.theme.text || "#f5f5f7"
                // the date has no counterpart on Home, so it holds back until the clock has mostly landed
                opacity: 1.0 - pill.fly
                anchors.verticalCenter: parent.verticalCenter
            }

            RollingText {
                id: timeText
                visible: pill.clockTime.length > 0
                text: pill.clockTime
                pixelSize: 13
                weight: Font.DemiBold
                color: Backend.theme.text || "#f5f5f7"
                anchors.verticalCenter: parent.verticalCenter
                transform: [
                    Scale {
                        origin.x: 0
                        origin.y: 0
                        xScale: 1.0 + (pill.flyS - 1.0) * pill.fly
                        yScale: 1.0 + (pill.flyS - 1.0) * pill.fly
                    },
                    Translate {
                        x: pill.flyDX * pill.fly
                        y: pill.flyDY * pill.fly
                    }
                ]
            }
        }

        Row {
            visible: (Backend.island.shelfCount || 0) > 0
            spacing: 4
            anchors.verticalCenter: parent.verticalCenter

            FluentIcon {
                glyph: "\uE8B7"
                iconSize: 12
                iconColor: Backend.theme.accent || "#0a84ff"
                anchors.verticalCenter: parent.verticalCenter
            }

            Text {
                text: (Backend.island.shelfCount || 0).toString()
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 12
                font.weight: Font.Bold
                color: Backend.theme.accent || "#0a84ff"
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }

    // 3. Single Live Activity: Music (`vMusic`)
    Item {
        anchors.fill: parent
        visible: pill.mode === "media"

        Rectangle {
            id: artBox
            x: 7 + (1.0 - pill.earsSpread) * 16.0
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(18, pill.pillH - 12)
            height: width
            radius: 6
            color: Backend.theme.raised || "#17171b"
            border.width: 1
            border.color: "#1affffff"
            clip: true

            RoundedImage {
                anchors.fill: parent
                radius: 6
                source: Backend.media.artUrl || ""
                fillMode: Image.PreserveAspectCrop
                visible: (Backend.media.artUrl || "").length > 0
                cache: false
            }
            // hairline on top of the artwork so it sits crisply on the dark island
            Rectangle {
                anchors.fill: parent
                radius: 6
                color: "transparent"
                border.width: 1
                border.color: "#1fffffff"
            }

            FluentIcon {
                anchors.centerIn: parent
                visible: (Backend.media.artUrl || "").length === 0
                glyph: "\uE8D6"
                iconSize: 11
                iconColor: Backend.theme.text2 || "#99f5f5f7"
            }
        }

        EqualizerBars {
            id: pillBars
            anchors.right: parent.right
            anchors.rightMargin: 13 + (1.0 - pill.earsSpread) * 16.0 + pill.privacyInset
            anchors.verticalCenter: parent.verticalCenter
            barCount: 5
            barWidth: 3
            maxBarHeight: pill.pillH * 0.45
            barColor: Backend.media.artColor || "#ffffff"
            playing: Backend.media.playing || false
            mode: Backend.media.waveformMode !== undefined ? Backend.media.waveformMode : 1
        }

        // the line being sung, between the artwork and the bars (the Rust side sized the pill
        // for it: artwork ph + 5 from the left, bars 48 from the right)
        // the song and the artist (no lyric line): the title in full colour, the artist dimmed after
        // it; the artist is cut short first, then the title. A new song rolls in like a lyric line.
        Item {
            id: trackLine
            visible: pill.trackOn
            x: 7 + artBox.width + 10
            width: Math.max(0, parent.width - x - (13 + pillBars.width + 10) - pill.privacyInset)
            height: pill.pillH - 6
            anchors.verticalCenter: parent.verticalCenter
            clip: true
            opacity: (0.2 + 0.8 * pill.earsSpread) * (1 - roll)

            readonly property string title: pill.track.title || ""
            readonly property string artist: pill.track.artist || ""
            readonly property real gap: artist.length > 0 ? 7 : 0
            readonly property real titleW: Math.min(titleText.implicitWidth, width)
            readonly property real artistRoom: width - titleW - gap
            property real roll: 0
            onTitleChanged: if (visible && Motion.enabled("text")) rollIn.restart()
            NumberAnimation {
                id: rollIn
                target: trackLine; property: "roll"; from: 1; to: 0
                duration: Motion.dur("text", 380)
                easing: Motion.curve("text", Easing.OutCubic)
            }

            Text {
                id: titleText
                width: trackLine.titleW
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: trackLine.roll * 8
                text: trackLine.title
                elide: Text.ElideRight
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 12
                font.weight: Font.DemiBold
                color: Backend.theme.text || "#f5f5f7"
            }
            Text {
                x: trackLine.titleW + trackLine.gap
                width: Math.max(0, trackLine.artistRoom)
                // too little room left for a readable piece of it: leave it out
                visible: trackLine.artistRoom >= 26
                anchors.baseline: titleText.baseline
                text: trackLine.artist
                elide: Text.ElideRight
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 11
                font.weight: Font.Medium
                color: Backend.theme.text2 || "#a6f5f5f7"
            }
        }

        LyricTicker {
            visible: pill.lyricOn
            // resting edges of the artwork and the bars (not anchored to them: they glide during
            // the ears-in move, and the line would shrink and grow with them)
            x: 7 + artBox.width + 10
            width: Math.max(0, parent.width - x - (13 + pillBars.width + 10) - pill.privacyInset)
            anchors.verticalCenter: parent.verticalCenter
            height: pill.pillH - 6
            line: pill.lyric
            opacity: 0.2 + 0.8 * pill.earsSpread
        }
    }

    // 4. Single Live Activity: Timer (`vTimer`)
    Item {
        anchors.fill: parent
        visible: pill.mode === "timer"

        ProgressRing {
            x: 10 + (1.0 - pill.earsSpread) * 14.0
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(16, pill.pillH - 14)
            height: width
            strokeWidth: 2.6
            progress: Backend.timer.progress || 0
            ringColor: pill.timerTint
        }

        RollingText {
            anchors.right: parent.right
            anchors.rightMargin: 14 + (1.0 - pill.earsSpread) * 14.0 + pill.privacyInset
            anchors.verticalCenter: parent.verticalCenter
            text: Backend.timer.remText || "0:00"
            pixelSize: 14
            weight: Font.DemiBold
            direction: -1
            autoDirection: true
            duration: Motion.ms(320)
            color: (Backend.timer.paused || false)
                ? (Backend.theme.text2 || "#99f5f5f7")
                : pill.timerTint
        }
    }
}
