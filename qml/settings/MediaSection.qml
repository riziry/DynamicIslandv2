import QtQuick
import QtQuick.Layouts
import "../components"

// Settings → Media. `win` is the Settings window (its settings slice `s`, `setField`, …).
ColumnLayout {
    id: sec
    required property var win
    readonly property string sectionKey: "media"
    readonly property var s: win.s
    readonly property bool lyricsOn: s.Lyrics || false
    readonly property real delay: s.LyricsDelay || 0
    readonly property int bars: s.Waveform !== undefined ? s.Waveform : 1
    visible: win.showSec("media", "media music song playing bars waveform visualizer equalizer glow album art artwork cover ambient lyrics lrclib words karaoke timing delay bluetooth title artist name closed pill track bubble timer")
    Layout.fillWidth: true
    spacing: 14

    SettingsHeader {
        title: "Media"
        subtitle: "Music on the island: the moving bars, the album colors and lyrics."
    }

    SettingCard {
        header: "WHILE MUSIC PLAYS"
        SettingRow {
            title: "Sound bars"
            desc: [
                "Move with what you hear, as smoothly as they can.",
                "Move with what you hear, at a lighter pace (uses less power).",
                "Stay still."
            ][bars] || ""
            SegmentedControl {
                model: ["Full", "Light", "Off"]
                segWidth: 66
                currentIndex: bars
                onSelected: function(i) { win.setField("Waveform", i) }
            }
        }
        SettingRow {
            title: "Song on the closed island"
            desc: s.PillTrackInfo !== false
                ? "The song and its artist sit between the artwork and the bars (a lyric line takes their place while one is sung)."
                : "Only the artwork and the bars."
            ToggleSwitch {
                checked: s.PillTrackInfo !== false
                onToggled: function(v) { win.setField("PillTrackInfo", v) }
            }
        }
        SettingRow {
            title: "Glow"
            desc: "The island glows in the colors of the album art."
            ToggleSwitch {
                checked: s.ExtraMotion || false
                onToggled: function(v) { win.setField("ExtraMotion", v) }
            }
        }
        SettingRow {
            title: "Album art behind the Media page"
            desc: "A soft, blurred copy of the artwork fills the page."
            ToggleSwitch {
                checked: s.AmbientMedia !== false
                onToggled: function(v) { win.setField("AmbientMedia", v) }
            }
        }
    }

    SettingCard {
        header: "LYRICS"
        SettingRow {
            title: "Lyrics"
            desc: "Words that scroll with the song on the Media page. They come from LRCLIB (free, no account); only the song's title, artist and length are sent, and nothing while this is off."
            ToggleSwitch {
                checked: lyricsOn
                onToggled: function(v) { win.setField("Lyrics", v) }
            }
        }
        SettingRow {
            level: 1
            available: lyricsOn
            title: "On the closed island too"
            desc: "The line being sung shows on the island while the song plays."
            ToggleSwitch {
                checked: s.LyricsOnPill !== false
                onToggled: function(v) { win.setField("LyricsOnPill", v) }
            }
        }
        SettingRow {
            level: 1
            available: lyricsOn
            title: "Timing"
            desc: "Every song's lyrics earlier (−) or later (+), e.g. for Bluetooth headphones that lag. Click the number to reset. One song off? Use − / + beside the Lyrics button on the Media page."
            IconButton {
                size: 26; glyph: "minus"; iconSize: 10
                onClicked: win.setField("LyricsDelay", Math.round((sec.delay - 0.1) * 20) / 20)
            }
            Text {
                width: 56
                height: 26
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: Text.AlignHCenter
                text: Math.abs(sec.delay) < 0.01 ? "0.0 s"
                    : ((sec.delay > 0 ? "+" : "−") + Math.abs(sec.delay).toFixed(2) + " s")
                font.family: Backend.theme.fontFamily || "Segoe UI"
                font.pixelSize: 12
                font.weight: Font.DemiBold
                font.features: { "tnum": 1 }
                color: Math.abs(sec.delay) < 0.01 ? (Backend.theme.text2 || "#99f5f5f7") : (Backend.theme.accent || "#0a84ff")
                MouseArea {
                    anchors.fill: parent
                    enabled: Math.abs(sec.delay) >= 0.01
                    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: win.setField("LyricsDelay", 0)
                }
            }
            IconButton {
                size: 26; glyph: "plus"; iconSize: 10
                onClicked: win.setField("LyricsDelay", Math.round((sec.delay + 0.1) * 20) / 20)
            }
        }
    }
}
