import QtQuick
import QtQuick.Window
import QtQuick.Effects
import "components"
import "pages"
import "overlays"

Window {
    id: islandWin
    readonly property var isl: Backend.island || ({})
    readonly property real uiScale: isl.scale !== undefined ? isl.scale : 1.0
    readonly property bool isExpanded: isl.expanded || false
    readonly property string overlayMode: isl.overlay || ""
    readonly property string closedMode: isl.closedMode || "idle"
    readonly property string currentPage: isl.currentPage || "home"
    readonly property var pagesList: isl.pages || []
    readonly property bool cursorInIsland: Backend.cursorInside || false

    readonly property real animScale: Backend.theme.animScale !== undefined ? Backend.theme.animScale : 1.0
    readonly property bool springy: (Backend.theme.springy !== false) && animScale > 0.01

    width: 860
    height: 680
    x: Math.round((Screen.width - width) * 0.5 + (isl.offsetX || 0))
    y: Screen.virtualY !== undefined ? Screen.virtualY : 0
    visible: isl.visible !== false
    color: "transparent"
    title: "Dynamic Island Overlay"
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool

    // ========================================================================
    // Target Metrics & VSync 2nd-Order Harmonic Springs
    // ========================================================================
    readonly property real targetW: isl.targetW || 128
    readonly property real targetH: isl.targetH || 34
    readonly property real targetR: isl.cornerR !== undefined ? isl.cornerR : 17
    readonly property real targetEar: isl.earS || 0
    readonly property real targetGap: isl.topGap !== undefined ? isl.topGap : 6

    readonly property bool canLift: !isExpanded && overlayMode === "" && closedMode !== "mini"
    readonly property real targetScale: (closedTapArea.pressed && canLift)
        ? 0.972
        : ((cursorInIsland && canLift) ? 1.032 : 1.0)

    property real bodyW: targetW
    property real bodyH: targetH
    property real cornerR: targetR
    property real earS: targetEar
    property real topGap: targetGap
    property real interactScale: 1.0
    // 0 floating pill … 1 notch on the screen edge. Animated, so switching style (or dropping to
    // the mini tab) morphs the silhouette: corners square off as it rises, then shoulders grow.
    readonly property bool attachedTarget: isl.attached || false
    property real att: attachedTarget ? 1.0 : 0.0
    Behavior on att {
        enabled: islandWin.animScale > 0.01
        NumberAnimation { duration: Math.round(520 * Math.max(0.3, islandWin.animScale)); easing.type: Easing.InOutCubic }
    }

    property real wVel: 0
    property real hVel: 0
    property real rVel: 0
    property real earVel: 0
    property real gapVel: 0
    property real scaleVel: 0

    // Page Carousel Spring State
    property real pgVal: 0
    property real pgVel: 0
    property real pgTarget: 0
    property string lastSyncedPage: ""
    property string jumpFromKey: ""
    property string jumpToKey: ""
    property real jumpStart: 0
    property real jumpTarget: 0
    property bool pageDragging: false
    property real dragStartPg: 0

    // Non-squashing Expanded / Overlay Stage Dimensions
    property real expStageW: 420
    property real expStageH: 232
    property real shakeX: 0
    property bool dragFilesHover: false
    property bool springsRunning: false

    function modPos(a, n) {
        if (n <= 0) return 0
        return ((a % n) + n) % n
    }

    function pageIndexForKey(key) {
        var list = pagesList
        for (var i = 0; i < list.length; ++i) {
            if (list[i].key === key) return i
        }
        return 0
    }

    function syncCarouselTarget(animate) {
        var n = pagesList.length
        if (n <= 0) return
        var wantIdx = pageIndexForKey(currentPage)
        var loop = Backend.settings.LoopPages !== false

        // Snap (don't slide) while the pages stage isn't on screen yet: when the island opens straight
        // onto a page (hotkey, file drop), the page change and the expand arrive together, and sliding
        // would briefly show the previously open page first.
        if (!animate || animScale <= 0.01 || lastSyncedPage === "" || expandedStage.opacity < 0.05) {
            pgVal = wantIdx
            pgTarget = wantIdx
            pgVel = 0
            jumpFromKey = ""
            jumpToKey = ""
            lastSyncedPage = currentPage
            return
        }

        if (currentPage === lastSyncedPage) {
            // Page list may have changed order/visibility; snap index cleanly
            pgVal = wantIdx
            pgTarget = wantIdx
            pgVel = 0
            jumpFromKey = ""
            return
        }

        var oldKey = lastSyncedPage
        lastSyncedPage = currentPage

        var target = wantIdx
        if (loop && n > 2) {
            var best = wantIdx
            var bestDist = 1e9
            for (var k = -2; k <= 2; ++k) {
                var cand = wantIdx + k * n
                var d = Math.abs(cand - pgVal)
                if (d < bestDist) {
                    bestDist = d
                    best = cand
                }
            }
            target = best
        }

        if (Math.abs(target - pgVal) > 1.05) {
            jumpFromKey = oldKey
            jumpToKey = currentPage
            jumpStart = pgVal
            jumpTarget = target
        } else {
            jumpFromKey = ""
            jumpToKey = ""
        }

        pgTarget = target
        kickSprings()
    }

    function kickSprings() {
        if (animScale <= 0.01) {
            bodyW = targetW; wVel = 0
            bodyH = targetH; hVel = 0
            cornerR = targetR; rVel = 0
            earS = targetEar; earVel = 0
            topGap = targetGap; gapVel = 0
            interactScale = targetScale; scaleVel = 0
            pgVal = pgTarget; pgVel = 0
            jumpFromKey = ""
            springsRunning = false
            syncInteractiveRect()
            return
        }
        springsRunning = true
    }

    function bumpIsland(impulse) {
        if (animScale <= 0.01) return
        scaleVel += (impulse !== undefined ? impulse : 0.55)
        springsRunning = true
    }

    onTargetWChanged: {
        if (isExpanded && overlayMode === "") expStageW = targetW
        syncInteractiveRect()
        kickSprings()
    }
    onTargetHChanged: {
        if (isExpanded && overlayMode === "") expStageH = targetH
        syncInteractiveRect()
        kickSprings()
    }
    onTargetRChanged: kickSprings()
    onTargetEarChanged: kickSprings()
    onTargetGapChanged: kickSprings()
    onTargetScaleChanged: kickSprings()

    onCurrentPageChanged: {
        if (isExpanded && overlayMode === "") {
            expStageW = targetW
            expStageH = targetH
        }
        syncCarouselTarget(isExpanded && overlayMode === "")
    }

    onPagesListChanged: {
        syncCarouselTarget(false)
    }

    // Where the island's body is on screen (global logical px), for the floating To-do hand-off:
    // the card leaves from this exact shape and is swallowed back into it.
    function bodyGlobalRect() {
        var a = bodyClip.mapToGlobal(0, 0)
        var b = bodyClip.mapToGlobal(bodyClip.width, bodyClip.height)
        var w = b.x - a.x
        var h = b.y - a.y
        var s = w / Math.max(1, bodyClip.width)
        return {
            x: a.x, y: a.y, w: w, h: h,
            r: Math.max(0, Math.min(cornerR * s, w * 0.5, h * 0.5)),
            attached: isl.attached || false,
            ok: islandWin.visible && w > 4 && h > 4
        }
    }

    function screenRect() {
        return { x: Screen.virtualX, y: Screen.virtualY, w: Screen.width, h: Screen.height }
    }

    onIsExpandedChanged: {
        if (isExpanded) {
            closedPill.endFly()
            expStageW = targetW
            expStageH = targetH
            syncCarouselTarget(false)
            outlineTop.triggerShine()
        } else {
            leaveCollapseTimer.stop()
            // closing from Home: the hero clock shrinks into the pill's clock
            // (measured on callLater so the pill's size/text bindings have caught up with the new slice)
            if (overlayMode === "" && (isl.closedMode || "idle") === "idle"
                    && Math.abs(pageRelativeOffset("home")) < 0.5 && expandedStage.opacity > 0.5) {
                Qt.callLater(function() { closedPill.flyFrom(homePageItem.heroClock) })
            }
        }
        syncInteractiveRect()
        kickSprings()
    }

    onOverlayModeChanged: {
        if (overlayMode !== "") {
            outlineTop.triggerShine()
        }
        syncInteractiveRect()
        kickSprings()
    }

    FrameAnimation {
        id: springDriver
        running: islandWin.springsRunning
        onTriggered: {
            var dt = Math.min(0.05, Math.max(0.001, frameTime))
            var steps = Math.max(1, Math.ceil(dt / 0.004))
            var h = dt / steps

            var sc = Math.max(0.3, islandWin.animScale)
            var calm = islandWin.closedMode === "mini" && !islandWin.isExpanded && islandWin.overlayMode === ""
            var kBase = (calm ? 340.0 : 255.0) / (sc * sc)
            var zW = (islandWin.springy && !calm) ? 0.75 : 1.0
            var zH = Math.min(1.0, zW + 0.06)
            var kH = kBase * 1.18
            var kR = kBase * 1.22
            var zR = Math.min(1.0, zW + 0.14)
            var kY = kBase
            var zY = 0.95
            var kS = 430.0 / (sc * sc)
            var zS = islandWin.springy ? 0.82 : 1.0
            var kPg = 295.0 / (sc * sc)
            var zPg = islandWin.springy ? 0.86 : 0.96

            var cW = 2.0 * zW * Math.sqrt(kBase)
            var cH = 2.0 * zH * Math.sqrt(kH)
            var cR = 2.0 * zR * Math.sqrt(kR)
            var cY = 2.0 * zY * Math.sqrt(kY)
            var cS = 2.0 * zS * Math.sqrt(kS)
            var cPg = 2.0 * zPg * Math.sqrt(kPg)

            var bw = islandWin.bodyW, wv = islandWin.wVel
            var bh = islandWin.bodyH, hv = islandWin.hVel
            var br = islandWin.cornerR, rv = islandWin.rVel
            var be = islandWin.earS, ev = islandWin.earVel
            var bg = islandWin.topGap, gv = islandWin.gapVel
            var bs = islandWin.interactScale, sv = islandWin.scaleVel
            var bp = islandWin.pgVal, pv = islandWin.pgVel

            for (var i = 0; i < steps; ++i) {
                wv += (-kBase * (bw - islandWin.targetW) - cW * wv) * h
                bw += wv * h

                hv += (-kH * (bh - islandWin.targetH) - cH * hv) * h
                bh += hv * h

                rv += (-kR * (br - islandWin.targetR) - cR * rv) * h
                br += rv * h

                ev += (-kR * (be - islandWin.targetEar) - cR * ev) * h
                be += ev * h

                gv += (-kY * (bg - islandWin.targetGap) - cY * gv) * h
                bg += gv * h

                sv += (-kS * (bs - islandWin.targetScale) - cS * sv) * h
                bs += sv * h

                if (!islandWin.pageDragging) {
                    pv += (-kPg * (bp - islandWin.pgTarget) - cPg * pv) * h
                    bp += pv * h
                }
            }

            islandWin.bodyW = Math.max(12, bw); islandWin.wVel = wv
            islandWin.bodyH = Math.max(6, bh); islandWin.hVel = hv
            islandWin.cornerR = Math.max(0, br); islandWin.rVel = rv
            islandWin.earS = Math.max(0, be); islandWin.earVel = ev
            islandWin.topGap = Math.max(0, bg); islandWin.gapVel = gv
            islandWin.interactScale = Math.max(0.85, Math.min(1.15, bs)); islandWin.scaleVel = sv
            if (!islandWin.pageDragging) {
                islandWin.pgVal = bp
                islandWin.pgVel = pv
            }

            var settled = Math.abs(bw - islandWin.targetW) < 0.12 && Math.abs(wv) < 0.6
                && Math.abs(bh - islandWin.targetH) < 0.12 && Math.abs(hv) < 0.6
                && Math.abs(br - islandWin.targetR) < 0.08 && Math.abs(rv) < 0.4
                && Math.abs(be - islandWin.targetEar) < 0.05 && Math.abs(ev) < 0.3
                && Math.abs(bg - islandWin.targetGap) < 0.08 && Math.abs(gv) < 0.4
                && Math.abs(bs - islandWin.targetScale) < 0.002 && Math.abs(sv) < 0.01
                && (islandWin.pageDragging || (Math.abs(bp - islandWin.pgTarget) < 0.004 && Math.abs(pv) < 0.02))

            if (settled) {
                islandWin.bodyW = islandWin.targetW; islandWin.wVel = 0
                islandWin.bodyH = islandWin.targetH; islandWin.hVel = 0
                islandWin.cornerR = islandWin.targetR; islandWin.rVel = 0
                islandWin.earS = islandWin.targetEar; islandWin.earVel = 0
                islandWin.topGap = islandWin.targetGap; islandWin.gapVel = 0
                islandWin.interactScale = islandWin.targetScale; islandWin.scaleVel = 0
                if (!islandWin.pageDragging) {
                    var n = islandWin.pagesList.length
                    if (n > 0) {
                        var wrapped = islandWin.modPos(Math.round(islandWin.pgTarget), n)
                        islandWin.pgVal = wrapped
                        islandWin.pgTarget = wrapped
                    } else {
                        islandWin.pgVal = islandWin.pgTarget
                    }
                    islandWin.pgVel = 0
                    islandWin.jumpFromKey = ""
                    islandWin.jumpToKey = ""
                }
                if (!islandWin.pageDragging) {
                    islandWin.springsRunning = false
                }
                closedPill.endFly()
            }
            islandWin.syncInteractiveRect()
        }
    }

    Component.onCompleted: {
        expStageW = targetW
        expStageH = targetH
        syncCarouselTarget(false)
        Backend.registerIslandWindow(islandWin)
        syncInteractiveRect()
    }

    // Union of live animated rect and target rect so clicks during open/resize never miss!
    function syncInteractiveRect() {
        var curW = (bodyW + earS * 2) * uiScale * interactScale
        var curH = bodyH * uiScale * interactScale
        var tgtW = (targetW + targetEar * 2) * uiScale
        var tgtH = targetH * uiScale

        var effW = (isExpanded || overlayMode !== "") ? Math.max(curW, tgtW) : curW
        var effH = (isExpanded || overlayMode !== "") ? Math.max(curH, tgtH) : curH
        var sx = (width - effW) * 0.5
        var sy = Math.min(topGap, targetGap)

        Backend.setIslandInteractiveRect(sx, sy, effW, effH)
        Backend.dispatch("island:rect", { x: sx, y: sy, w: effW, h: effH })
        // the bubbles ride on the body's ends, so they move whenever the body does
        syncBubbleRects()
    }

    onUiScaleChanged: syncInteractiveRect()
    onWidthChanged: syncInteractiveRect()

    readonly property bool wantsFocus: isl.wantsFocus || false
    onWantsFocusChanged: {
        Backend.setKeyboardFocusAllowed(wantsFocus, wantsFocus)
    }

    // ---- Bubbles beside the pill -----------------------------------------------------------------
    // While an activity holds the pill, what it displaced moves to a bubble that splits off it like a
    // drop of liquid (components/LiquidBubble.qml): the clock on the right (music or a timer holds the
    // pill), the timer on the left (it runs while music holds the pill). Hovering a bubble only
    // stretches it to show more; clicking opens its page.
    readonly property bool clockBubbleWanted: (isl.clockBubble || false) && !isExpanded
        && overlayMode === "" && (closedMode === "media" || closedMode === "timer")
    readonly property bool timerBubbleWanted: (isl.timerBubble || false) && !isExpanded
        && overlayMode === "" && closedMode === "media"
    // which bubble the cursor is on (bridge hit-test): 0 clock, 1 timer, -1 none
    readonly property int cursorBubble: Backend.cursorBubble !== undefined ? Backend.cursorBubble : -1

    // Each bubble is a hover zone of its own (the bridge keeps the window solid over it), armed once
    // the drop is out; it follows the bubble's body as the hover capsule widens it.
    function syncBubbleRects() {
        syncBubbleRect(0, clockBubble, clockBubbleWanted)
        syncBubbleRect(1, timerBubble, timerBubbleWanted)
    }
    function syncBubbleRect(index, bubble, wanted) {
        if (wanted && bubble.out > 0.85) {
            var body = bubble.body
            var a = body.mapToItem(null, 0, 0)
            var b = body.mapToItem(null, body.width, body.height)
            Backend.setIslandBubbleRect(index, a.x, a.y, b.x - a.x, b.y - a.y)
        } else {
            Backend.setIslandBubbleRect(index, 0, 0, 0, 0)
        }
    }
    onClockBubbleWantedChanged: syncBubbleRects()
    onTimerBubbleWantedChanged: syncBubbleRects()

    // Ground-Truth Win32 Hover -> Open & Leave -> Collapse
    onCursorInIslandChanged: {
        Backend.dispatch("island:hover", cursorInIsland)
        if (cursorInIsland) {
            leaveCollapseTimer.stop()
            if (!isExpanded && overlayMode === "") {
                hoverOpenTimer.restart()
            }
        } else {
            hoverOpenTimer.stop()
            if (isExpanded && !(isl.pinned || false) && overlayMode === "") {
                leaveCollapseTimer.restart()
            }
        }
    }

    Connections {
        target: Backend
        function onPartyTriggered(seed) {
            confetti.burst()
            outlineTop.triggerShine()
            islandWin.bumpIsland(0.8)
        }
        function onMiniPingTriggered(colHex) {
            closedPill.triggerMiniPing(colHex)
        }
        function onShakeTriggered() {
            shakeAnim.restart()
        }
        function onActiveEventChanged() {
            if ((Backend.activeEvent.kind || "").length > 0 && !islandWin.isExpanded) {
                islandWin.bumpIsland(0.45)
            }
        }
    }

    SequentialAnimation {
        id: shakeAnim
        loops: 2
        NumberAnimation { target: islandWin; property: "shakeX"; to: -10; duration: 45 }
        NumberAnimation { target: islandWin; property: "shakeX"; to: 10; duration: 60 }
        NumberAnimation { target: islandWin; property: "shakeX"; to: -7; duration: 55 }
        NumberAnimation { target: islandWin; property: "shakeX"; to: 7; duration: 55 }
        NumberAnimation { target: islandWin; property: "shakeX"; to: -3; duration: 50 }
        NumberAnimation { target: islandWin; property: "shakeX"; to: 0; duration: 45 }
    }

    Timer {
        id: hoverOpenTimer
        interval: Math.max(70, Backend.settings.HoverDelay || 240)
        onTriggered: {
            if (islandWin.cursorInIsland && !islandWin.isExpanded && islandWin.overlayMode === "") {
                Backend.dispatch("island:hoverOpen")
            }
        }
    }

    Timer {
        id: leaveCollapseTimer
        interval: 460
        onTriggered: {
            if (!islandWin.cursorInIsland && islandWin.isExpanded && !(islandWin.isl.pinned || false) && islandWin.overlayMode === "") {
                Backend.dispatch("island:leaveCollapse")
            }
        }
    }

    // Helper: compute normalized horizontal slot [-N/2 .. +N/2] for page `key`
    function pageRelativeOffset(key) {
        var list = pagesList
        var n = list.length
        if (n <= 0) return key === currentPage ? 0.0 : 9.0
        var idx = -1
        for (var i = 0; i < n; ++i) {
            if (list[i].key === key) { idx = i; break }
        }
        if (idx < 0) {
            return key === currentPage ? 0.0 : 9.0
        }

        if (jumpFromKey !== "" && jumpToKey !== "" && !pageDragging && Math.abs(jumpTarget - jumpStart) > 0.01) {
            var dir = jumpTarget > jumpStart ? 1.0 : -1.0
            var jf = (pgVal - jumpStart) / (jumpTarget - jumpStart)
            if (key === jumpFromKey) return -dir * jf
            if (key === jumpToKey) return dir * (1.0 - jf)
            return 9.0
        }

        var pos = idx - pgVal
        if ((Backend.settings.LoopPages !== false) && n > 2) {
            pos = modPos(pos + n * 0.5, n) - n * 0.5
        }
        return pos
    }

    // ========================================================================
    // Root Keyboard & Visual Scene
    // ========================================================================
    Item {
        id: keyRoot
        anchors.fill: parent
        focus: true

        Keys.onPressed: function(event) {
            if (event.key === Qt.Key_Escape) {
                Backend.dispatch("island:escape")
                event.accepted = true
                return
            }
            if (!islandWin.isExpanded || islandWin.overlayMode !== "") return

            var af = islandWin.activeFocusItem
            if (af && (af.toString().indexOf("TextInput") >= 0 || af.toString().indexOf("TextArea") >= 0)) {
                return
            }
            if (islandWin.currentPage === "games" && (Backend.games.activeGame || "") !== "") {
                return
            }

            if (event.key === Qt.Key_Left) {
                Backend.dispatch("page:step", { value: -1, swipe: false })
                event.accepted = true
            } else if (event.key === Qt.Key_Right) {
                Backend.dispatch("page:step", { value: 1, swipe: false })
                event.accepted = true
            } else if (event.key >= Qt.Key_1 && event.key <= Qt.Key_8) {
                Backend.dispatch("page:index", event.key - Qt.Key_1)
                event.accepted = true
            } else if (event.key === Qt.Key_Space) {
                Backend.dispatch("island:spaceKey")
                event.accepted = true
            }
        }

        readonly property bool playingGlow: (Backend.theme.extraMotion || false)
            && (Backend.media.playing || false)
            && !islandWin.isExpanded
            && islandWin.overlayMode === ""
            && islandWin.closedMode === "media"
        readonly property bool partyGlow: islandWin.isl.partyActive || false
        readonly property bool showShadow: partyGlow || playingGlow
            || ((Backend.theme.shadows !== false) && (islandWin.isExpanded || islandWin.overlayMode !== "" || islandWin.closedMode === "event"))

        // Main Scaled & Spring-Animated Island Container
        Item {
            id: islandContainer
            width: islandWin.bodyW + islandWin.earS * 2
            height: islandWin.bodyH
            x: (parent.width - width) * 0.5 + islandWin.shakeX
            y: islandWin.topGap

            transform: Scale {
                origin.x: islandContainer.width * 0.5
                origin.y: 0
                xScale: islandWin.uiScale * islandWin.interactScale
                yScale: islandWin.uiScale * islandWin.interactScale
            }

            // Soft drop shadow / playing aura / party halo.
            // An analytic rounded-rect shadow (one quad, one shader). It replaces a MultiEffect blur that
            // re-ran its whole blur chain on every frame the bars moved: ~8% of a CPU core while music
            // played, for the same look.
            RectangularShadow {
                readonly property bool glow: keyRoot.partyGlow || keyRoot.playingGlow
                readonly property real topSq: Math.max(0, Math.min(1, islandWin.att * 2))
                visible: opacity > 0.01
                x: islandWin.earS
                y: 0
                width: islandWin.bodyW
                height: islandWin.bodyH
                radius: Math.min(islandWin.cornerR, width * 0.5, height * 0.5)
                topLeftRadius: radius * (1 - topSq)
                topRightRadius: radius * (1 - topSq)
                bottomLeftRadius: radius
                bottomRightRadius: radius
                blur: glow ? 22 : 26
                spread: glow ? 2.5 : 0
                offset: Qt.vector2d(0, glow ? 2 : 8)
                color: {
                    if (keyRoot.partyGlow) return "#d9a78bfa"
                    if (keyRoot.playingGlow) return Backend.media.artColor || "#800a84ff"
                    return "#96000000"
                }
                opacity: keyRoot.showShadow ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
                Behavior on color { ColorAnimation { duration: 400 } }
            }

            // Bubbles beside the pill (components/LiquidBubble.qml). Declared before the body so they
            // sit *under* it: each separates from its end of the pill like a drop of liquid and
            // merges back the same way.
            // The clock, on the right, while music or a timer holds the pill
            ClockBubble {
                id: clockBubble
                wanted: islandWin.clockBubbleWanted
                hovered: islandWin.cursorBubble === 0
                animScale: islandWin.animScale
                springy: islandWin.springy
                h: islandWin.isl.pillH || 34
                capR: Math.min(islandWin.bodyH * 0.5, islandWin.cornerR)
                capCx: islandWin.earS + islandWin.bodyW - capR
                capCy: islandWin.bodyH * 0.5
                capsule: islandWin.cornerR >= islandWin.bodyH * 0.45
                notch: islandWin.att > 0.5 && islandWin.earS > 0.05
                earS: islandWin.earS
                cornerRadius: Math.max(6, islandWin.cornerR)
                hour: islandWin.isl.bubbleHour || ""
                minute: islandWin.isl.bubbleMinute || ""
                weekday: islandWin.isl.bubbleWeekday || ""
                day: islandWin.isl.bubbleDay || ""
                weather: (islandWin.isl.home || ({})).weather || ({})
                onClicked: Backend.dispatch("island:openPage", "home")
                onOutChanged: islandWin.syncBubbleRects()
                onPeekChanged: islandWin.syncBubbleRects()
            }
            // The timer, on the left, while it runs under music
            TimerBubble {
                id: timerBubble
                wanted: islandWin.timerBubbleWanted
                hovered: islandWin.cursorBubble === 1
                animScale: islandWin.animScale
                springy: islandWin.springy
                h: islandWin.isl.pillH || 34
                capR: Math.min(islandWin.bodyH * 0.5, islandWin.cornerR)
                capCx: islandWin.earS + capR
                capCy: islandWin.bodyH * 0.5
                capsule: islandWin.cornerR >= islandWin.bodyH * 0.45
                notch: islandWin.att > 0.5 && islandWin.earS > 0.05
                earS: islandWin.earS
                cornerRadius: Math.max(6, islandWin.cornerR)
                onClicked: Backend.dispatch("island:openPage", "timer")
                onOutChanged: islandWin.syncBubbleRects()
                onPeekChanged: islandWin.syncBubbleRects()
            }

            // Right-Click Context Menu & Middle-Click Play/Pause Anywhere on Island
            TapHandler {
                acceptedButtons: Qt.RightButton
                onTapped: Backend.openContextMenu()
            }

            TapHandler {
                acceptedButtons: Qt.MiddleButton
                onTapped: Backend.dispatch("island:middleClick")
            }

            // Precision Touchpad Horizontal Swipe, Shift+Wheel Page Flip, & Closed Vertical Scroll Volume
            WheelHandler {
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                property real hAcc: 0
                property double lastSwipeMs: 0
                property double lastEventMs: 0
                onWheel: function(event) {
                    var nowMs = Date.now()
                    if (nowMs - lastEventMs > 180) {
                        hAcc = 0
                    }
                    lastEventMs = nowMs

                    var dx = event.pixelDelta.x !== 0 ? event.pixelDelta.x * 1.4 : event.angleDelta.x
                    var dy = event.pixelDelta.y !== 0 ? event.pixelDelta.y * 1.4 : event.angleDelta.y

                    // Shift + vertical mouse wheel flips pages when expanded
                    if (islandWin.isExpanded && islandWin.overlayMode === "" && (event.modifiers & Qt.ShiftModifier) && Math.abs(dy) > 0) {
                        if (nowMs - lastSwipeMs > 220) {
                            lastSwipeMs = nowMs
                            Backend.dispatch("page:step", { value: dy > 0 ? -1 : 1, swipe: false })
                        }
                        event.accepted = true
                        return
                    }

                    // Horizontal two-finger touchpad swipe or tilt wheel
                    if (Math.abs(dx) > Math.abs(dy) * 1.15 && Math.abs(dx) > 0) {
                        if ((hAcc > 0 && dx < 0) || (hAcc < 0 && dx > 0)) {
                            hAcc = 0
                        }
                        hAcc += dx
                        if (Math.abs(hAcc) >= 52 && nowMs - lastSwipeMs > 260) {
                            lastSwipeMs = nowMs
                            var step = hAcc > 0 ? -1 : 1
                            hAcc = 0
                            Backend.dispatch("page:step", { value: step, swipe: true })
                        }
                        event.accepted = true
                        return
                    }

                    // Closed pill vertical wheel adjusts system volume
                    if (!islandWin.isExpanded && islandWin.overlayMode === "" && event.angleDelta.y !== 0) {
                        Backend.dispatch("island:wheelVolume", event.angleDelta.y > 0 ? 1 : -1)
                        event.accepted = true
                    }
                }
            }

            // 1. Vector Notch / Pill Background Fill
            IslandShape {
                id: silhouetteFill
                bodyW: islandWin.bodyW
                bodyH: islandWin.bodyH
                cornerR: islandWin.cornerR
                earS: islandWin.earS
                att: islandWin.att
                showFill: true
                showOutline: false
            }

            // Rounded Mask Source for `bodyClip` so album art & sliding pages never bleed square corners
            Item {
                id: bodyMaskSource
                width: Math.max(1, Math.round(islandWin.bodyW))
                height: Math.max(1, Math.round(islandWin.bodyH))
                layer.enabled: true
                visible: false

                Rectangle {
                    anchors.fill: parent
                    radius: Math.min(islandWin.cornerR, width * 0.5, height * 0.5)
                    color: "#ffffff"
                }
                // Keep top corners square when attached to top screen edge so notch shoulders stay flush
                Rectangle {
                    visible: islandWin.att > 0.5
                    width: parent.width
                    height: Math.min(parent.height, islandWin.cornerR)
                    anchors.top: parent.top
                    color: "#ffffff"
                }
            }

            // 2. Inner Rounded-Clipped Content Body
            Item {
                id: bodyClip
                x: islandWin.earS
                y: 0
                width: islandWin.bodyW
                height: islandWin.bodyH
                clip: true

                // The rounded mask renders the whole body into a texture every frame. The settled closed
                // pill keeps its content inside its own rounded ends, so it only needs the cheap rectangular
                // clip; the mask comes back for anything that can overflow a corner (open pages, overlays,
                // and the morph in between).
                layer.enabled: islandWin.isExpanded || islandWin.overlayMode !== "" || islandWin.springsRunning
                layer.effect: MultiEffect {
                    maskEnabled: true
                    maskSource: bodyMaskSource
                    maskThresholdMin: 0.5
                    maskSpreadAtMin: 1.0
                }

                // Ambient Blurred Album Art (smoothly weighted on Media + subtle aurora on Home!)
                Image {
                    readonly property real mediaProx: {
                        if (!islandWin.isExpanded || islandWin.overlayMode !== "") return 0.0
                        var dMedia = Math.abs(islandWin.pageRelativeOffset("media"))
                        var dHome = Math.abs(islandWin.pageRelativeOffset("home"))
                        var mWeight = Math.max(0.0, 1.0 - dMedia)
                        var hWeight = (Backend.media.playing || false) ? Math.max(0.0, 1.0 - dHome) * 0.42 : 0.0
                        return Math.max(mWeight, hWeight)
                    }
                    visible: (Backend.theme.ambientMedia !== false)
                        && mediaProx > 0.01
                        && (Backend.media.ambientUrl || "").length > 0
                    anchors.fill: parent
                    anchors.margins: -32
                    source: Backend.media.ambientUrl || ""
                    fillMode: Image.PreserveAspectCrop
                    opacity: 0.42 * mediaProx * expandedStage.opacity
                    cache: false
                }

                // Subtle Top Ambient Aurora Sheen Inside Expanded Island
                // Only while open: a tall closed toast (welcome is 76 px) settles onto the cheap square
                // clip, and this sheen's square corners then showed as a pale haze past the rounded body.
                Rectangle {
                    visible: islandWin.bodyH > 60 && (islandWin.isExpanded || islandWin.overlayMode !== "")
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: 64
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: "#0effffff" }
                        GradientStop { position: 1.0; color: "transparent" }
                    }
                }

                // Subtle Top Glass Specular Rim when floating
                Rectangle {
                    visible: opacity > 0.01 && islandWin.bodyH > 20
                    opacity: Math.max(0, 1 - islandWin.att * 2)
                    anchors.top: parent.top
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.max(0, parent.width - islandWin.cornerR * 1.4)
                    height: 1
                    color: "#1cffffff"
                    z: 15
                }

                // ============================================================
                // Stage A: Closed Base Pill (`idle`, `media`, `timer`, `dual`, `mini`)
                // ============================================================
                ClosedPill {
                    id: closedPill
                    readonly property bool active: !islandWin.isExpanded && islandWin.overlayMode === "" && islandWin.closedMode !== "event"
                    // Pinned to the top at its closed size: while the body springs shut around it, the
                    // content already sits where it will land instead of riding up from the middle.
                    width: islandWin.targetW
                    height: islandWin.targetH
                    springH: islandWin.bodyH
                    restH: islandWin.targetH
                    anchors.top: parent.top
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: opacity > 0.01
                    opacity: active ? 1.0 : 0.0
                    scale: active ? 1.0 : 0.92
                    // leave fast (so it never ghosts over the opening stage), arrive a touch slower
                    // arrival is short enough to cross-fade with the Home clock it takes over from
                    Behavior on opacity { NumberAnimation { duration: closedPill.active ? 150 : 75; easing.type: Easing.OutCubic } }
                    Behavior on scale { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                }

                // ============================================================
                // Stage B: Closed Event Toast (`osd`, `charging`, `track`, `notify`, `welcome`, `drop`, `system`)
                // ============================================================
                EventToast {
                    id: eventToast
                    readonly property bool active: !islandWin.isExpanded && islandWin.overlayMode === "" && islandWin.closedMode === "event"
                    width: active ? islandWin.targetW : Math.max(260, islandWin.bodyW)
                    height: active ? islandWin.targetH : Math.max(44, islandWin.bodyH)
                    anchors.centerIn: parent
                    visible: opacity > 0.01
                    opacity: active ? 1.0 : 0.0
                    scale: active ? 1.0 : 0.94
                    Behavior on opacity { NumberAnimation { duration: eventToast.active ? 190 : 85; easing.type: Easing.OutCubic } }
                    Behavior on scale { NumberAnimation { duration: 220; easing.type: Easing.OutQuint } }
                }

                // Closed Island Click Target
                MouseArea {
                    id: closedTapArea
                    anchors.fill: parent
                    visible: !islandWin.isExpanded && islandWin.overlayMode === ""
                    z: -1
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Backend.dispatch("island:click")
                }

                TapHandler {
                    enabled: !islandWin.isExpanded && islandWin.overlayMode === ""
                        && (islandWin.closedMode !== "event" || (Backend.activeEvent.kind || "") !== "osd")
                    acceptedButtons: Qt.LeftButton
                    onTapped: Backend.dispatch("island:click")
                }

                // ============================================================
                // Stage C: Expanded Pages Carousel + Interactive Drag + PageDock
                // Fixed `expStageW x expStageH` anchored at top-center so layouts
                // NEVER squash or reflow while the island morphs open/closed!
                // ============================================================
                Item {
                    id: expandedStage
                    readonly property bool active: islandWin.isExpanded && islandWin.overlayMode === ""
                    width: islandWin.expStageW
                    height: islandWin.expStageH
                    anchors.top: parent.top
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: opacity > 0.01
                    opacity: active ? 1.0 : 0.0
                    // follows the body spring both ways (a hard snap to 0.95 on close made the page jump)
                    scale: Math.max(0.9, Math.min(1.0, islandWin.bodyW / Math.max(1.0, width)))

                    Behavior on opacity {
                        NumberAnimation {
                            duration: expandedStage.active ? 220 : 115
                            easing.type: Easing.OutCubic
                        }
                    }

                    // Interactive Horizontal Drag-to-Slide Across Pages
                    DragHandler {
                        id: carouselDrag
                        enabled: expandedStage.active
                            && islandWin.pagesList.length > 1
                            && !(islandWin.currentPage === "games" && (Backend.games.activeGame || "") !== "")
                        xAxis.enabled: true
                        yAxis.enabled: false
                        dragThreshold: 12
                        grabPermissions: PointerHandler.TakeOverForbidden
                        target: null

                        property real prevX: 0
                        property double prevMs: 0
                        property real dragVelPx: 0

                        onActiveChanged: {
                            if (active) {
                                islandWin.pageDragging = true
                                islandWin.jumpFromKey = ""
                                islandWin.jumpToKey = ""
                                islandWin.dragStartPg = islandWin.pgVal
                                prevX = centroid.position.x
                                prevMs = Date.now()
                                dragVelPx = 0
                                Backend.dispatch("island:pin")
                            } else if (islandWin.pageDragging) {
                                islandWin.pageDragging = false
                                var w = Math.max(180, expandedStage.width)
                                var projected = islandWin.pgVal - (dragVelPx / w) * 0.16
                                var targetIdx = Math.round(projected)
                                if (Math.abs(targetIdx - Math.round(islandWin.dragStartPg)) > 1) {
                                    targetIdx = Math.round(islandWin.dragStartPg) + (targetIdx > islandWin.dragStartPg ? 1 : -1)
                                }
                                var n = islandWin.pagesList.length
                                var stepDelta = targetIdx - Math.round(islandWin.dragStartPg)
                                if (stepDelta !== 0 && n > 1) {
                                    Backend.dispatch("page:step", { value: stepDelta > 0 ? 1 : -1, swipe: false })
                                }
                                islandWin.kickSprings()
                            }
                        }

                        onCentroidChanged: {
                            if (!active) return
                            var nowMs = Date.now()
                            var dt = Math.max(0.004, (nowMs - prevMs) * 0.001)
                            var curX = centroid.position.x
                            dragVelPx = 0.65 * ((curX - prevX) / dt) + 0.35 * dragVelPx
                            prevX = curX
                            prevMs = nowMs

                            var dx = centroid.position.x - centroid.pressPosition.x
                            var rawPg = islandWin.dragStartPg - dx / Math.max(180, expandedStage.width)
                            var n = islandWin.pagesList.length
                            if (Backend.settings.LoopPages === false && n > 0) {
                                if (rawPg < 0) rawPg = rawPg * 0.28
                                if (rawPg > n - 1) rawPg = (n - 1) + (rawPg - (n - 1)) * 0.28
                            }
                            islandWin.pgVal = rawPg
                            islandWin.pgVel = 0
                        }
                    }

                    // Sliding Pages Viewport
                    Item {
                        id: pageStage
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.bottom: pageDock.top
                        clip: true

                        // Helper wrapper macro via inline Items so each page glides, scales, & fades smoothly
                        Item {
                            readonly property real rel: islandWin.pageRelativeOffset("home")
                            visible: Math.abs(rel) < 0.999
                            x: Math.round(rel * pageStage.width)
                            width: pageStage.width; height: pageStage.height
                            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
                            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
                            HomePage { id: homePageItem; anchors.fill: parent }
                        }

                        Item {
                            readonly property real rel: islandWin.pageRelativeOffset("media")
                            visible: Math.abs(rel) < 0.999
                            x: Math.round(rel * pageStage.width)
                            width: pageStage.width; height: pageStage.height
                            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
                            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
                            MediaPage { anchors.fill: parent }
                        }

                        Item {
                            readonly property real rel: islandWin.pageRelativeOffset("ai")
                            visible: Math.abs(rel) < 0.999
                            x: Math.round(rel * pageStage.width)
                            width: pageStage.width; height: pageStage.height
                            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
                            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
                            AiPage { anchors.fill: parent }
                        }

                        Item {
                            readonly property real rel: islandWin.pageRelativeOffset("timer")
                            visible: Math.abs(rel) < 0.999
                            x: Math.round(rel * pageStage.width)
                            width: pageStage.width; height: pageStage.height
                            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
                            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
                            TimerPage { anchors.fill: parent }
                        }

                        Item {
                            readonly property real rel: islandWin.pageRelativeOffset("todo")
                            visible: Math.abs(rel) < 0.999
                            x: Math.round(rel * pageStage.width)
                            width: pageStage.width; height: pageStage.height
                            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
                            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
                            TodoPage { anchors.fill: parent }
                        }

                        Item {
                            readonly property real rel: islandWin.pageRelativeOffset("shelf")
                            visible: Math.abs(rel) < 0.999
                            x: Math.round(rel * pageStage.width)
                            width: pageStage.width; height: pageStage.height
                            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
                            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
                            ShelfPage { anchors.fill: parent }
                        }

                        Item {
                            readonly property real rel: islandWin.pageRelativeOffset("system")
                            visible: Math.abs(rel) < 0.999
                            x: Math.round(rel * pageStage.width)
                            width: pageStage.width; height: pageStage.height
                            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
                            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
                            SystemPage { anchors.fill: parent }
                        }

                        Item {
                            readonly property real rel: islandWin.pageRelativeOffset("games")
                            visible: Math.abs(rel) < 0.999
                            x: Math.round(rel * pageStage.width)
                            width: pageStage.width; height: pageStage.height
                            scale: 1.0 - 0.055 * Math.min(1.0, Math.abs(rel))
                            opacity: Math.max(0.0, 1.0 - 0.58 * Math.min(1.0, Math.abs(rel)))
                            GamesPage { anchors.fill: parent }
                        }

                        // Subtle Left / Right Hover Edge Chevrons for 1-Click Mouse Page Navigation
                        Item {
                            id: leftEdgeZone
                            visible: islandWin.pagesList.length > 1
                                && !(islandWin.currentPage === "games" && (Backend.games.activeGame || "") !== "")
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            width: 24
                            height: 64
                            z: 10

                            HoverHandler { id: leftEdgeHover }

                            Rectangle {
                                anchors.left: parent.left
                                anchors.leftMargin: 3
                                anchors.verticalCenter: parent.verticalCenter
                                width: 18
                                height: 36
                                radius: 9
                                opacity: leftEdgeHover.hovered ? 0.95 : 0.0
                                scale: leftEdgeMa.pressed ? 0.90 : (leftEdgeHover.hovered ? 1.0 : 0.85)
                                // bare chevron: the rectangle only keeps the hit area, no button chrome
                                color: "transparent"

                                Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                                Behavior on scale { NumberAnimation { duration: 150; easing.type: Easing.OutBack } }

                                FluentIcon {
                                    anchors.centerIn: parent
                                    glyph: "\uE76B"
                                    iconSize: 13
                                    iconColor: Backend.theme.text || "#f5f5f7"
                                }

                                MouseArea {
                                    id: leftEdgeMa
                                    anchors.fill: parent
                                    enabled: leftEdgeHover.hovered
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Backend.dispatch("page:step", { value: -1, swipe: false })
                                }
                            }
                        }

                        Item {
                            id: rightEdgeZone
                            visible: islandWin.pagesList.length > 1
                                && !(islandWin.currentPage === "games" && (Backend.games.activeGame || "") !== "")
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            width: 24
                            height: 64
                            z: 10

                            HoverHandler { id: rightEdgeHover }

                            Rectangle {
                                anchors.right: parent.right
                                anchors.rightMargin: 3
                                anchors.verticalCenter: parent.verticalCenter
                                width: 18
                                height: 36
                                radius: 9
                                opacity: rightEdgeHover.hovered ? 0.95 : 0.0
                                scale: rightEdgeMa.pressed ? 0.90 : (rightEdgeHover.hovered ? 1.0 : 0.85)
                                // bare chevron: the rectangle only keeps the hit area, no button chrome
                                color: "transparent"

                                Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                                Behavior on scale { NumberAnimation { duration: 150; easing.type: Easing.OutBack } }

                                FluentIcon {
                                    anchors.centerIn: parent
                                    glyph: "\uE76C"
                                    iconSize: 13
                                    iconColor: Backend.theme.text || "#f5f5f7"
                                }

                                MouseArea {
                                    id: rightEdgeMa
                                    anchors.fill: parent
                                    enabled: rightEdgeHover.hovered
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Backend.dispatch("page:step", { value: 1, swipe: false })
                                }
                            }
                        }
                    }

                    PageDock {
                        id: pageDock
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        carouselPos: islandWin.pgVal
                    }
                }

                // ============================================================
                // Stage D: Overlays (`Launcher` & `Wallpaper Picker`)
                // ============================================================
                LauncherOverlay {
                    readonly property bool active: islandWin.overlayMode === "launcher"
                    width: 568
                    height: active ? islandWin.targetH : 452
                    anchors.top: parent.top
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: opacity > 0.01
                    opacity: active ? 1.0 : 0.0
                    scale: active ? Math.min(1.0, islandWin.bodyW / 568.0) : 0.95
                    Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                }

                WallpaperOverlay {
                    readonly property bool active: islandWin.overlayMode === "wallpaper"
                    width: 668
                    height: 480
                    anchors.top: parent.top
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: opacity > 0.01
                    opacity: active ? 1.0 : 0.0
                    scale: active ? Math.min(1.0, islandWin.bodyW / 668.0) : 0.95
                    Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                }

                // Incoming File Drag-and-Drop Overlay Ring & DropArea
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 6
                    radius: Math.max(10, islandWin.cornerR - 6)
                    visible: islandWin.dragFilesHover && islandWin.isExpanded
                    color: Backend.theme.accentSoft || "#330a84ff"
                    border.width: 2
                    border.color: Backend.theme.accent || "#0a84ff"
                    z: 30

                    Text {
                        anchors.centerIn: parent
                        text: (islandWin.isExpanded && islandWin.currentPage === "ai")
                            ? "Drop image to attach to AI chat"
                            : "Drop files to add to Shelf"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        color: Backend.theme.text || "#f5f5f7"
                    }
                }

                // The island reshapes when a drag starts (collapses to the "Drop to add to Shelf" hint),
                // which can fire a spurious exit: only report a leave that lasts.
                Timer {
                    id: dragLeaveTimer
                    interval: 250
                    onTriggered: Backend.dispatch("island:dragLeave")
                }

                DropArea {
                    anchors.fill: parent
                    onEntered: function(drag) {
                        if (drag.hasUrls) {
                            islandWin.dragFilesHover = true
                            drag.accept(Qt.CopyAction)
                            if (dragLeaveTimer.running) {
                                dragLeaveTimer.stop()
                                return
                            }
                            var images = drag.urls.length > 0
                            for (var i = 0; i < drag.urls.length; ++i) {
                                if (!/\.(png|jpe?g|gif|webp|bmp)$/i.test(drag.urls[i].toString())) { images = false; break }
                            }
                            Backend.dispatch("island:dragEnter", images)
                        }
                    }
                    onExited: {
                        islandWin.dragFilesHover = false
                        dragLeaveTimer.restart()
                    }
                    onDropped: function(drop) {
                        islandWin.dragFilesHover = false
                        dragLeaveTimer.stop()
                        if (drop.hasUrls) {
                            var list = []
                            for (var i = 0; i < drop.urls.length; ++i) {
                                list.push(drop.urls[i].toString())
                            }
                            Backend.dispatch("island:dropFiles", { paths: list })
                            drop.accept(Qt.CopyAction)
                        }
                    }
                }
            }

            // 3. Crisp Outline & Shine Sweep Rendered ABOVE Content
            IslandShape {
                id: outlineTop
                bodyW: islandWin.bodyW
                bodyH: islandWin.bodyH
                cornerR: islandWin.cornerR
                earS: islandWin.earS
                att: islandWin.att
                showFill: false
                showOutline: true
                z: 20
            }
        }

        // Easter Egg Confetti Layer
        ConfettiOverlay {
            id: confetti
            anchors.fill: parent
            originX: parent.width * 0.5
            originY: islandContainer.y + islandContainer.height * islandWin.uiScale
            z: 50
        }
    }
}
