import QtQuick
import QtQuick.Effects

// An image with truly rounded corners.
// `clip: true` on a rounded Rectangle clips to its square bounds, so album art and thumbnails
// poked out past the curve as sharp corners. This masks the image with a rounded rectangle instead
// (the same mask technique the island body uses).
Item {
    id: ri
    property alias source: img.source
    property real radius: 8
    property alias fillMode: img.fillMode
    property alias cache: img.cache
    property alias sourceSize: img.sourceSize
    property alias asynchronous: img.asynchronous
    readonly property alias status: img.status
    readonly property alias paintedWidth: img.paintedWidth
    readonly property alias paintedHeight: img.paintedHeight

    Image {
        id: img
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        cache: false
        smooth: true
        mipmap: true
        visible: false // drawn through the rounded mask below
    }

    Item {
        id: roundMask
        anchors.fill: parent
        visible: false
        layer.enabled: true

        Rectangle {
            anchors.fill: parent
            radius: Math.min(ri.radius, width * 0.5, height * 0.5)
            color: "#ffffff"
            antialiasing: true
        }
    }

    MultiEffect {
        anchors.fill: parent
        source: img
        visible: img.status === Image.Ready
        maskEnabled: true
        maskSource: roundMask
        maskThresholdMin: 0.5
        maskSpreadAtMin: 1.0
    }
}
