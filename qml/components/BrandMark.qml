import QtQuick

// The Flux Island mark, the same as in the README banner, the video and FluxIsland.ico
// (tools/make-icon.ps1): a black pill with a violet → pink → cyan rim, a pink square on the left and a
// cyan dot on the right. Set the height; the width follows (2.5 : 1). `fill` tints the pill.
Item {
    id: mark
    property color fill: "#000000"
    property real rim: Math.max(1.5, height * 0.06)
    implicitHeight: 12
    implicitWidth: height * 2.5

    Rectangle {
        anchors.fill: parent
        radius: height / 2
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: "#a78bfa" }
            GradientStop { position: 0.5; color: "#f472b6" }
            GradientStop { position: 1.0; color: "#22d3ee" }
        }
    }
    Rectangle {
        anchors.fill: parent
        anchors.margins: mark.rim
        radius: height / 2
        color: mark.fill
    }
    Rectangle {
        x: mark.height * 0.38
        y: mark.height * 0.3
        width: mark.height * 0.4
        height: width
        radius: mark.height * 0.1
        color: "#f472b6"
    }
    Rectangle {
        width: mark.height * 0.32
        height: width
        radius: width / 2
        x: mark.width - mark.height * 0.5 - width / 2
        y: (mark.height - height) / 2
        color: "#22d3ee"
    }
}
