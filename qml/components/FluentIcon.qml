import QtQuick
import QtQuick.Shapes

Item {
    id: iconRoot
    property string glyph: ""
    property int iconSize: 14
    property color iconColor: Backend.theme.text || "#f5f5f7"
    property real strokeWeight: 2.0

    implicitWidth: iconSize
    implicitHeight: iconSize
    width: iconSize
    height: iconSize

    Behavior on iconColor { ColorAnimation { duration: Motion.fast } }

    readonly property var spec: resolveIcon(glyph)

    // Maps every legacy codepoint AND semantic icon name to crisp 24x24 geometric SVG paths.
    // `{ d: "<svg-path>", filled: bool }` — 100% vector, zero font dependencies, zero emojis.
    function resolveIcon(g) {
        switch (g) {
        // Navigation & Core Pages
        case "\uE80F": case "home":
            return { d: "M3 10.5L12 3L21 10.5V20A1.5 1.5 0 0 1 19.5 21.5H14.5V15H9.5V21.5H4.5A1.5 1.5 0 0 1 3 20Z", filled: false }
        case "\uE8D6": case "music": case "media":
            return { d: "M9 18V6L20 4V16M9 18A3 3 0 1 1 3 18A3 3 0 1 1 9 18ZM20 16A3 3 0 1 1 14 16A3 3 0 1 1 20 16Z", filled: false }
        case "\uE8BD": case "ai": case "sparkles":
            return { d: "M12 3L14.2 8.8L20 11L14.2 13.2L12 19L9.8 13.2L4 11L9.8 8.8ZM19 3L19.8 5.2L22 6L19.8 6.8L19 9L18.2 6.8L16 6L18.2 5.2Z", filled: false }
        case "\uE916": case "timer":
            return { d: "M10 2H14M12 14L15 11M20 13A8 8 0 1 1 4 13A8 8 0 1 1 20 13Z", filled: false }
        case "focus": case "target":
            return { d: "M20.5 12A8.5 8.5 0 1 1 3.5 12A8.5 8.5 0 1 1 20.5 12ZM16 12A4 4 0 1 1 8 12A4 4 0 1 1 16 12ZM12.9 12A0.9 0.9 0 1 1 11.1 12A0.9 0.9 0 1 1 12.9 12Z", filled: false }
        case "\uE9D5": case "\uE762": case "todo":
            return { d: "M9 6H20M9 12H20M9 18H20M3.5 6L5 7.5L7.5 4.5M3.5 12L5 13.5L7.5 10.5M4 18H6", filled: false }
        case "\uE8B7": case "shelf": case "folder":
            return { d: "M3 7A2 2 0 0 1 5 5H9.5L11.5 7.5H19A2 2 0 0 1 21 9.5V18A2 2 0 0 1 19 20H5A2 2 0 0 1 3 18Z", filled: false }
        case "\uE9D9": case "system": case "activity":
            return { d: "M2 12H5.5L8.5 4.5L13 19.5L16.5 9.5L18.5 12H22", filled: false }
        case "\uE7FC": case "games":
            return { d: "M6 11H10M8 9V13M15 10.5H15.02M18 12.5H18.02M4.5 7.5H19.5A3 3 0 0 1 22.4 11.2L21.3 16.7A2.5 2.5 0 0 1 16.9 17.8L14.8 15H9.2L7.1 17.8A2.5 2.5 0 0 1 2.7 16.7L1.6 11.2A3 3 0 0 1 4.5 7.5Z", filled: false }

        // Shortcuts, Search, Caffeine (Pure Vector Mug + Steam, ZERO Emoji!)
        case "\uE721": case "search":
            return { d: "M17 11A6 6 0 1 1 5 11A6 6 0 1 1 17 11ZM15.5 15.5L20.5 20.5", filled: false }
        case "\u2615": case "caffeine":
            return { d: "M4 9H16V15A5 5 0 0 1 11 20H9A5 5 0 0 1 4 15ZM16 10H18.5A2.5 2.5 0 0 1 18.5 15H16M7.5 3.5V6M11.5 3.5V6", filled: false }
        case "\uE91B": case "walls": case "wallpaper":
            return { d: "M4 5H20A1.5 1.5 0 0 1 21.5 6.5V17.5A1.5 1.5 0 0 1 20 19H4A1.5 1.5 0 0 1 2.5 17.5V6.5A1.5 1.5 0 0 1 4 5ZM8.5 10A1.5 1.5 0 1 1 8.5 9.99M21 15.5L16 11L6.5 19", filled: false }
        case "\uE713": case "settings":
            return { d: "M4 6H10M14 6H20M11 4V8M4 12H12M16 12H20M15 10V14M4 18H8M12 18H20M9 16V20", filled: false }

        // Media Transport & Actions
        case "\uE768": case "play":
            return { d: "M7 4.8L19.2 12L7 19.2Z", filled: true }
        case "\uE769": case "pause":
            return { d: "M6.5 5H10V19H6.5ZM14 5H17.5V19H14Z", filled: true }
        case "\uE892": case "prev":
            return { d: "M18 5.5L9.5 12L18 18.5ZM6 5.5H8V18.5H6Z", filled: true }
        case "\uE893": case "next":
            return { d: "M6 5.5L14.5 12L6 18.5ZM16 5.5H18V18.5H16Z", filled: true }
        case "\uE71A": case "stop":
            return { d: "M6.5 6.5H17.5V17.5H6.5Z", filled: true }

        // Common UI Controls
        case "\uE710": case "plus":
            return { d: "M12 5V19M5 12H19", filled: false }
        case "\uE738": case "minus":
            return { d: "M5 12H19", filled: false }
        case "\uE711": case "close":
            return { d: "M6 6L18 18M18 6L6 18", filled: false }
        case "\uE73E": case "check":
            return { d: "M4.5 12.5L9.5 17.5L19.5 6.5", filled: false }
        case "\uE73A": case "checkbox-checked":
            return { d: "M5 3.5H19A1.5 1.5 0 0 1 20.5 5V19A1.5 1.5 0 0 1 19 20.5H5A1.5 1.5 0 0 1 3.5 19V5A1.5 1.5 0 0 1 5 3.5ZM8 12.2L10.8 15L16.2 9.2", filled: false }
        case "\uE739": case "checkbox":
            return { d: "M5 3.5H19A1.5 1.5 0 0 1 20.5 5V19A1.5 1.5 0 0 1 19 20.5H5A1.5 1.5 0 0 1 3.5 19V5A1.5 1.5 0 0 1 5 3.5Z", filled: false }
        case "\uE74D": case "trash":
            return { d: "M4 7H20M9 7V4.5A1 1 0 0 1 10 3.5H14A1 1 0 0 1 15 4.5V7M6.5 7L7.5 19.5A1.5 1.5 0 0 0 9 21H15A1.5 1.5 0 0 0 16.5 19.5L17.5 7", filled: false }
        case "\uE718": case "pin":
            return { d: "M12 17V22M8 3.5H16L14.8 10L18 13.5V15.5H6V13.5L9.2 10Z", filled: false }
        case "\uE8C8": case "copy":
            return { d: "M9 9H19A1.5 1.5 0 0 1 20.5 10.5V19A1.5 1.5 0 0 1 19 20.5H9A1.5 1.5 0 0 1 7.5 19V10.5A1.5 1.5 0 0 1 9 9ZM5 15H4.5A1.5 1.5 0 0 1 3 13.5V5A1.5 1.5 0 0 1 4.5 3.5H13.5A1.5 1.5 0 0 1 15 5V5.5", filled: false }
        case "\uE896": case "download": case "drop":
            return { d: "M12 3.5V15.5M7.5 11L12 15.5L16.5 11M4 18.5V19.5A1.5 1.5 0 0 0 5.5 21H18.5A1.5 1.5 0 0 0 20 19.5V18.5", filled: false }
        case "\uE7C2": case "drag":
            return { d: "M9 6H9.02M15 6H15.02M9 12H9.02M15 12H15.02M9 18H9.02M15 18H15.02", filled: false }
        case "\uE8A5": case "file":
            return { d: "M14 3.5H6.5A1.5 1.5 0 0 0 5 5V19A1.5 1.5 0 0 0 6.5 20.5H17.5A1.5 1.5 0 0 0 19 19V8.5ZM14 3.5V8.5H19", filled: false }

        // System OSD & Hardware Events
        case "\uE706": case "sun":
            return { d: "M16 12A4 4 0 1 1 8 12A4 4 0 1 1 16 12ZM12 2.5V5M12 19V21.5M4.9 4.9L6.7 6.7M17.3 17.3L19.1 19.1M2.5 12H5M19 12H21.5M4.9 19.1L6.7 17.3M17.3 6.7L19.1 4.9", filled: false }
        // Passwords in the clipboard history
        case "lock":
            return { d: "M6 10.5H18A1.5 1.5 0 0 1 19.5 12V19.5A1.5 1.5 0 0 1 18 21H6A1.5 1.5 0 0 1 4.5 19.5V12A1.5 1.5 0 0 1 6 10.5ZM8 10.5V7.5A4 4 0 0 1 16 7.5V10.5M12 14.5V17", filled: false }
        case "eye":
            return { d: "M2.5 12C4.5 7.8 8 5.5 12 5.5C16 5.5 19.5 7.8 21.5 12C19.5 16.2 16 18.5 12 18.5C8 18.5 4.5 16.2 2.5 12ZM15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12Z", filled: false }
        case "eye-off":
            return { d: "M3 3L21 21M10.6 5.6A9.6 9.6 0 0 1 12 5.5C16 5.5 19.5 7.8 21.5 12C20.9 13.3 20.1 14.4 19.2 15.4M16.2 17.4C14.9 18.1 13.5 18.5 12 18.5C8 18.5 4.5 16.2 2.5 12C3.4 10.1 4.7 8.5 6.2 7.3M9.9 9.9A3 3 0 0 0 14.1 14.1", filled: false }
        // Weather (Home)
        case "cloud":
            return { d: "M7 18.5H17.5A4 4 0 0 0 17.9 10.5A6 6 0 0 0 6.3 11.6A3.5 3.5 0 0 0 7 18.5Z", filled: false }
        case "cloud-sun":
            return { d: "M8.5 2.5V4M2.5 8.5H4M4.3 4.3L5.3 5.3M12.7 4.3L11.7 5.3M5.4 11.3A3.5 3.5 0 1 1 11.8 7.5M9 20H17.5A3.5 3.5 0 0 0 17.8 13A5 5 0 0 0 8.4 13.8A3.1 3.1 0 0 0 9 20Z", filled: false }
        case "cloud-moon":
            return { d: "M11.6 9.4A4.3 4.3 0 0 1 6.1 3.9A4.3 4.3 0 1 0 6.2 12.1M9 20H17.5A3.5 3.5 0 0 0 17.8 13A5 5 0 0 0 8.4 13.8A3.1 3.1 0 0 0 9 20Z", filled: false }
        case "rain":
            return { d: "M7 15H17.5A3.75 3.75 0 0 0 17.9 7.5A5.75 5.75 0 0 0 6.6 8.6A3.2 3.2 0 0 0 7 15ZM8.5 18L7.5 20.5M12.5 18L11.5 20.5M16.5 18L15.5 20.5", filled: false }
        case "snow":
            return { d: "M7 15H17.5A3.75 3.75 0 0 0 17.9 7.5A5.75 5.75 0 0 0 6.6 8.6A3.2 3.2 0 0 0 7 15ZM8 18.5H8.01M12 18.5H12.01M16 18.5H16.01M10 21H10.01M14 21H14.01", filled: false }
        case "storm":
            return { d: "M7 15H17.5A3.75 3.75 0 0 0 17.9 7.5A5.75 5.75 0 0 0 6.6 8.6A3.2 3.2 0 0 0 7 15ZM12.5 15.5L10.5 18.5H13.5L11.5 21.5", filled: false }
        case "fog":
            return { d: "M3 8H17M6.5 12H21M3 16H17M7 20H18", filled: false }
        case "\uE708": case "moon":
            return { d: "M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5A8.5 8.5 0 1 0 20.5 14.5Z", filled: false }
        case "\uE945": case "bolt":
            return { d: "M13 2.5L4.5 13.5H11.5L10.5 21.5L19.5 10.5H12.5Z", filled: true }
        case "\uE83F": case "\uE850": case "\uE851": case "battery":
            return { d: "M3 7.5H18A1.5 1.5 0 0 1 19.5 9V15A1.5 1.5 0 0 1 18 16.5H3A1.5 1.5 0 0 1 1.5 15V9A1.5 1.5 0 0 1 3 7.5ZM22 10.5V13.5M6 10.5V13.5", filled: false }
        case "\uE74F": case "volume-x":
            return { d: "M11 5.5L6.5 9.5H3V14.5H6.5L11 18.5ZM16 9.5L21 14.5M21 9.5L16 14.5", filled: false }
        case "\uE993": case "volume-1":
            return { d: "M11 5.5L6.5 9.5H3V14.5H6.5L11 18.5ZM15.5 9A4.2 4.2 0 0 1 15.5 15", filled: false }
        case "\uE994": case "\uE995": case "volume-3":
            return { d: "M11 5.5L6.5 9.5H3V14.5H6.5L11 18.5ZM15 8.8A4.5 4.5 0 0 1 15 15.2M18 6A8.5 8.5 0 0 1 18 18", filled: false }
        case "\uE720": case "mic":
            return { d: "M12 3A3 3 0 0 1 15 6V11A3 3 0 0 1 9 11V6A3 3 0 0 1 12 3ZM19 11A7 7 0 0 1 5 11M12 18V21.5M8.5 21.5H15.5", filled: false }
        case "\uE714": case "camera":
            return { d: "M3.5 7.5A2 2 0 0 1 5.5 5.5H14A2 2 0 0 1 16 7.5V16.5A2 2 0 0 1 14 18.5H5.5A2 2 0 0 1 3.5 16.5ZM16 10.5L20.5 7.5V16.5L16 13.5", filled: false }
        case "lyrics":
            // a speech line with a note: words that go with the music
            return { d: "M4 6H14M4 10.5H14M4 15H9.5M16 19V9.5L21 8.5M16 19A2 2 0 1 1 12 19A2 2 0 1 1 16 19Z", filled: false }
        case "\uF781": case "mic-off":
            return { d: "M3 3L21 21M9 9V11A3 3 0 0 0 14.1 13.1M15 9.5V6A3 3 0 0 0 9.4 4.5M19 11A7 7 0 0 1 17.5 15.3M5 11A7 7 0 0 0 15 17.3M12 18V21.5", filled: false }
        case "\uE701": case "wifi":
            return { d: "M2.5 9A15 15 0 0 1 21.5 9M6 12.8A10 10 0 0 1 18 12.8M9.5 16.5A5 5 0 0 1 14.5 16.5M12 20H12.02", filled: false }
        case "\uE839": case "ethernet":
            return { d: "M9 3.5H15V8.5H9ZM3.5 15.5H8.5V20.5H3.5ZM15.5 15.5H20.5V20.5H15.5ZM12 8.5V12M6 15.5V12H18V15.5", filled: false }
        case "\uF384": case "wifi-off":
            return { d: "M3 3L21 21M16.5 7A15 15 0 0 1 21.5 9M2.5 9A15 15 0 0 1 7.5 6.8M6 12.8A10 10 0 0 1 11.5 11M9.5 16.5A5 5 0 0 1 14.5 16.5M12 20H12.02", filled: false }
        case "\uE702": case "bluetooth":
            return { d: "M7 7L17 17L12 22V2L17 7L7 17", filled: false }
        case "\uE7F4": case "monitor":
            return { d: "M3 4.5H21A1.5 1.5 0 0 1 22.5 6V15.5A1.5 1.5 0 0 1 21 17H3A1.5 1.5 0 0 1 1.5 15.5V6A1.5 1.5 0 0 1 3 4.5ZM8 20.5H16M12 17V20.5", filled: false }
        case "\uEA8F": case "\uE7E7": case "bell":
            return { d: "M18 9A6 6 0 0 0 6 9C6 15 3.5 16.8 3.5 16.8H20.5C20.5 16.8 18 15 18 9ZM10 20A2.2 2.2 0 0 0 14 20", filled: false }

        // Chevrons, Arrows & Window Sizing
        case "\uE76B": case "chevron-left":
            return { d: "M15 5.5L8.5 12L15 18.5", filled: false }
        case "\uE76C": case "chevron-right":
            return { d: "M9 5.5L15.5 12L9 18.5", filled: false }
        case "\uE70E": case "chevron-up":
            return { d: "M5.5 15L12 8.5L18.5 15", filled: false }
        case "\uE70D": case "chevron-down":
            return { d: "M5.5 9L12 15.5L18.5 9", filled: false }
        case "\uE72B": case "arrow-left":
            return { d: "M19 12H5M11 6L5 12L11 18", filled: false }
        case "\uE72A": case "arrow-right":
            return { d: "M5 12H19M13 6L19 12L13 18", filled: false }
        case "\uE74B": case "arrow-down":
            return { d: "M12 4.5V19.5M6 13.5L12 19.5L18 13.5", filled: false }
        case "\uE8AB": case "swap":
            return { d: "M16 4L20 8L16 12M20 8H6M8 20L4 16L8 12M4 16H18", filled: false }
        case "\uE740": case "maximize":
            return { d: "M15 3.5H20.5V9M9 20.5H3.5V15M20.5 3.5L14 10M3.5 20.5L10 14", filled: false }
        case "\uE73F": case "minimize":
            return { d: "M4 14H10V20M20 10H14V4M14 10L20.5 3.5M3.5 20.5L10 14", filled: false }
        case "\uE72C": case "refresh":
            return { d: "M20 11A8 8 0 1 0 18.2 16.5M20 5V11H14", filled: false }
        case "\uE8B1": case "shuffle":
            return { d: "M16 3.5H20.5V8M4 19.5L20.5 3.5M20.5 16V20.5H16M15 15L20.5 20.5M4 4.5L9 9.5", filled: false }

        // Settings, AI, Launcher & Games
        case "\uE77B": case "user":
            return { d: "M16 8A4 4 0 1 1 8 8A4 4 0 1 1 16 8ZM4.5 20.5A7.5 7.5 0 0 1 19.5 20.5", filled: false }
        case "\uE790": case "palette":
            return { d: "M12 2.5A9.5 9.5 0 0 0 12 21.5A2.2 2.2 0 0 0 14.2 19.3C14.2 18.7 13.9 18.2 13.9 17.6A2.2 2.2 0 0 1 16.1 15.4H18.5A3.5 3.5 0 0 0 21.5 11.8A9.5 9.5 0 0 0 12 2.5ZM8 10.5H8.02M11 7.5H11.02M15.5 8.5H15.52", filled: false }
        case "\uE8A9": case "layers":
            return { d: "M12 3L21 8L12 13L3 8ZM3 12.5L12 17.5L21 12.5M3 16.8L12 21.8L21 16.8", filled: false }
        case "\uE765": case "keyboard":
            return { d: "M3.5 6.5H20.5A1.5 1.5 0 0 1 22 8V16A1.5 1.5 0 0 1 20.5 17.5H3.5A1.5 1.5 0 0 1 2 16V8A1.5 1.5 0 0 1 3.5 6.5ZM6.5 10.5H6.52M10 10.5H10.02M13.5 10.5H13.52M17 10.5H17.02M8 14H16", filled: false }
        case "\uE946": case "info":
            return { d: "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM12 16V11.5M12 8.2H12.02", filled: false }
        case "\uE737": case "app":
            return { d: "M4 4H10V10H4ZM14 4H20V10H14ZM4 14H10V20H4ZM14 14H20V20H14Z", filled: false }
        case "\uE756": case "terminal":
            return { d: "M4.5 7L10.5 12L4.5 17M12.5 17H19.5", filled: false }
        case "\uE8EF": case "calculator":
            return { d: "M5.5 3H18.5A1.5 1.5 0 0 1 20 4.5V19.5A1.5 1.5 0 0 1 18.5 21H5.5A1.5 1.5 0 0 1 4 19.5V4.5A1.5 1.5 0 0 1 5.5 3ZM7.5 7H16.5M8 12H8.02M12 12H12.02M16 12H16.02M8 16.5H8.02M12 16.5H12.02M16 16.5H16.02", filled: false }
        case "\uE774": case "globe":
            return { d: "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM3.5 12H20.5M12 3A13.5 13.5 0 0 1 15.5 12A13.5 13.5 0 0 1 12 21A13.5 13.5 0 0 1 8.5 12A13.5 13.5 0 0 1 12 3Z", filled: false }
        case "\uE823": case "\uE950": case "clock":
            return { d: "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM12 7V12L15.5 14", filled: false }
        case "\uE964": case "database":
            return { d: "M20 6A8 3 0 1 1 4 6A8 3 0 1 1 20 6ZM4 6V18A8 3 0 0 0 20 18V6M4 12A8 3 0 0 0 20 12", filled: false }
        case "\uE8D7": case "shield":
            return { d: "M12 2.5L19.5 5.5V11.5C19.5 16.5 16.2 20 12 21.5C7.8 20 4.5 16.5 4.5 11.5V5.5Z", filled: false }
        case "\uEC4A": case "gauge":
            return { d: "M12 14L16 9M4.2 18A9 9 0 1 1 19.8 18", filled: false }
        case "\uE932": case "new-chat":
            return { d: "M20 11.5A8 8 0 0 1 8.5 18.7L4 20L5.3 15.5A8 8 0 1 1 14 4M18.5 4V9M16 6.5H21", filled: false }
        case "\uE723": case "attach":
            return { d: "M20.2 11.2L11.5 19.9A5.5 5.5 0 0 1 3.7 12.1L12.8 3A3.7 3.7 0 0 1 18 8.2L9.2 17A1.8 1.8 0 0 1 6.6 14.4L14.8 6.2", filled: false }
        case "\uE724": case "send":
            return { d: "M12 19V5M6 11L12 5L18 11", filled: false }
        case "\uE74C": case "blocks":
            return { d: "M4 13H10V19H4ZM10 13H16V19H10ZM10 7H16V13H10ZM16 13H21V19H16Z", filled: false }
        case "\uE80A": case "sudoku":
            return { d: "M3.5 3.5H20.5V20.5H3.5ZM9.2 3.5V20.5M14.8 3.5V20.5M3.5 9.2H20.5M3.5 14.8H20.5", filled: false }
        case "\uE7C1": case "flag":
            return { d: "M5.5 21V4M5.5 4H18.5L15.5 8.5L18.5 13H5.5", filled: false }
        case "\uE783": case "mine":
            return { d: "M16.5 12A4.5 4.5 0 1 1 7.5 12A4.5 4.5 0 1 1 16.5 12ZM12 3.5V6.5M12 17.5V20.5M3.5 12H6.5M17.5 12H20.5M6 6L8.2 8.2M15.8 15.8L18 18M18 6L15.8 8.2M8.2 15.8L6 18", filled: false }
        case "\uE750": case "eraser":
            return { d: "M19.5 19.5H10M6.5 19.5L2.8 15.8A1.8 1.8 0 0 1 2.8 13.2L13.2 2.8A1.8 1.8 0 0 1 15.8 2.8L20.5 7.5A1.8 1.8 0 0 1 20.5 10.1L11.1 19.5Z", filled: false }
        case "\uE734": case "star":
            return { d: "M12 3L14.8 8.6L21 9.5L16.5 13.9L17.6 20.1L12 17.2L6.4 20.1L7.5 13.9L3 9.5L9.2 8.6Z", filled: true }
        default:
            return { d: "M18 12A6 6 0 1 1 6 12A6 6 0 1 1 18 12Z", filled: false }
        }
    }

    Shape {
        width: 24
        height: 24
        anchors.centerIn: parent
        preferredRendererType: Shape.CurveRenderer
        transform: Scale {
            origin.x: 12
            origin.y: 12
            xScale: iconRoot.iconSize / 24.0
            yScale: iconRoot.iconSize / 24.0
        }

        ShapePath {
            strokeWidth: iconRoot.spec.filled ? -1 : iconRoot.strokeWeight
            strokeColor: iconRoot.spec.filled ? "transparent" : iconRoot.iconColor
            fillColor: iconRoot.spec.filled ? iconRoot.iconColor : "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin

            PathSvg {
                path: iconRoot.spec.d
            }
        }
    }
}
