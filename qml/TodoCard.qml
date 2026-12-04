import QtQuick
import "components"
import "pages"

// The floating To-do card: an island-surfaced card with a header (drag handle, title, close) and
// the To-do list. Both the real floating window and the hand-off morph render this same item, so
// the moment one takes over from the other is pixel-identical.
Item {
    id: card

    // The content is laid out at layoutWidth × layoutHeight and scaled to the card's current width:
    // the morph can stretch and shrink the surface without the list reflowing mid-flight.
    property real layoutWidth: width
    property real layoutHeight: height

    // per corner: the morph bends this into the island's body or an edge tab
    property real radius: 16
    property real radiusTL: radius
    property real radiusTR: radius
    property real radiusBL: radius
    property real radiusBR: radius
    property real surfaceOpacity: 1.0
    property real headerOpacity: 1.0
    property real bodyOpacity: 1.0
    property bool animateList: true
    property alias listContentY: page.listContentY
    property real initialListY: 0
    // "let go to tuck it here": an accent glow along the side pressed against a screen edge
    property int hintEdge: 1
    property real hintOpacity: 0

    signal closeRequested()
    // the header is the drag handle (the window reads the pointer itself, see TodoFloatWindow)
    signal dragStarted()
    signal dragMoved()
    signal dragEnded()

    // Same fill as the island body (theme gradient + outline colour), so in flight the card reads
    // as a piece of the island rather than a separate panel.
    Rectangle {
        anchors.fill: parent
        opacity: card.surfaceOpacity
        visible: opacity > 0.003
        topLeftRadius: card.radiusTL
        topRightRadius: card.radiusTR
        bottomLeftRadius: card.radiusBL
        bottomRightRadius: card.radiusBR
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: Backend.theme.fillStart || Backend.theme.island || "#08080a" }
            GradientStop { position: 1.0; color: Backend.theme.fillEnd || Backend.theme.island || "#08080a" }
        }
        border.width: 1
        border.color: Backend.theme.hairline || "#22ffffff"
    }

    // Tuck hint: a soft accent wash and bar on the side that is pressed against the screen edge
    Item {
        anchors.fill: parent
        anchors.topMargin: card.radius
        anchors.bottomMargin: card.radius
        opacity: card.hintOpacity * card.surfaceOpacity
        visible: opacity > 0.003

        Rectangle {
            width: 22
            height: parent.height
            x: card.hintEdge === 1 ? parent.width - width : 0
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: card.hintEdge === 1 ? "transparent" : (Backend.theme.accentSoft || "#2e0a84ff") }
                GradientStop { position: 1.0; color: card.hintEdge === 1 ? (Backend.theme.accentSoft || "#2e0a84ff") : "transparent" }
            }
        }
        Rectangle {
            width: 3
            height: Math.max(0, parent.height - 32)
            radius: 1.5
            anchors.verticalCenter: parent.verticalCenter
            x: card.hintEdge === 1 ? parent.width - width - 5 : 5
            color: Backend.theme.accent || "#0a84ff"
        }
    }

    Item {
        anchors.fill: parent
        clip: true

        Item {
            width: card.layoutWidth
            height: card.layoutHeight
            transformOrigin: Item.TopLeft
            scale: card.layoutWidth > 0 ? card.width / card.layoutWidth : 1.0

            // Header: drag handle + title + close
            Item {
                id: header
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: 38
                opacity: card.headerOpacity
                visible: opacity > 0.003

                MouseArea {
                    anchors.fill: parent
                    cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                    onPressed: card.dragStarted()
                    onPositionChanged: if (pressed) card.dragMoved()
                    onReleased: card.dragEnded()
                    onCanceled: card.dragEnded()
                }

                Row {
                    anchors.left: parent.left
                    anchors.leftMargin: 16
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    FluentIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        glyph: "todo"
                        iconSize: 13
                        iconColor: Backend.theme.accent || "#0a84ff"
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: "To-do"
                        font.family: Backend.theme.fontFamily || "Segoe UI"
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        color: Backend.theme.text || "#f5f5f7"
                    }
                }

                IconButton {
                    anchors.right: parent.right
                    anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    size: 24
                    iconSize: 11
                    glyph: "close"
                    hoverBg: Backend.theme.redSoft || "#2eff453a"
                    hoverIconColor: Backend.theme.red || "#ff453a"
                    onClicked: card.closeRequested()
                }
            }

            TodoPage {
                id: page
                floating: true
                animateList: card.animateList
                initialListY: card.initialListY
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: header.bottom
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 10
                opacity: card.bodyOpacity
                visible: opacity > 0.003
            }
        }
    }
}
