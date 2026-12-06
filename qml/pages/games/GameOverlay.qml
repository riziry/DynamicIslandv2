import QtQuick
import QtQuick.Layouts
import "../../components"

// Games page → the pause / game-over card. After a dramatic ending (a mine going off, game over, a win) it waits a beat so the effect on the board is seen, then fades in.
// `page` is the Games page: the games slice (`g`, `blocks`, …) and the shared effects.
Rectangle {
    required property Item page
    id: ovCard
    anchors.fill: parent
    radius: 14
    color: "#e6000000"
    z: 10
    property bool shown: false
    visible: opacity > 0.01
    opacity: shown ? 1.0 : 0.0
    Behavior on opacity { NumberAnimation { duration: Motion.ms(240); easing.type: Easing.OutCubic } }

    readonly property bool wanted: page.ov.active || false
    Component.onCompleted: shown = wanted
    onWantedChanged: {
        if (!wanted) {
            ovDelay.stop()
            shown = false
            return
        }
        // decide once this update has settled (the effect that ended the game arrives with it)
        Qt.callLater(decide)
    }
    function decide() {
        if (!wanted) return
        var k = page.lastFxKind
        var dramatic = page.fxMotion
            && (Date.now() - page.lastFxAt) < 400
            && (k === "boom" || k === "over" || k === "win" || k === "best")
        if (dramatic) {
            ovDelay.interval = (k === "boom") ? 950 : 700
            ovDelay.restart()
        } else {
            shown = true
        }
    }
    Timer {
        id: ovDelay
        onTriggered: ovCard.shown = ovCard.wanted
    }

    Column {
        anchors.centerIn: parent
        spacing: 8
        scale: ovCard.shown ? 1.0 : 0.92
        Behavior on scale { NumberAnimation { duration: Motion.ms(320); easing.type: Motion.pop } }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: page.ov.title || ""
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 18
            font.weight: Font.DemiBold
            color: Backend.theme.text || "#f5f5f7"
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: page.ov.sub || ""
            font.family: Backend.theme.fontFamily || "Segoe UI"
            font.pixelSize: 12
            color: Backend.theme.text2 || "#99f5f5f7"
        }

        PillButton {
            anchors.horizontalCenter: parent.horizontalCenter
            pillHeight: 34
            hPad: 18
            primary: true
            text: page.ov.btn || "Continue"
            onClicked: Backend.dispatch("game:action", { id: "overlay_btn" })
        }
    }
}
