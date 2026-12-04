import QtQuick

QtObject {
    id: appRoot

    property var islandWindow: IslandWindow {}

    // Carries the floating To-do card between the island and its window (parked when idle)
    property var todoMorph: TodoMorphOverlay {
        island: appRoot.islandWindow
    }

    property var settingsLoader: Loader {
        active: (Backend.windows.settingsOpen || false)
        source: "SettingsWindow.qml"
    }

    property var todoFloatLoader: Loader {
        active: (Backend.settings.TodoFloat || false)
        // inline, so the window has the island and the morph surface from its first line of code
        sourceComponent: Component {
            TodoFloatWindow {
                island: appRoot.islandWindow
                morph: appRoot.todoMorph
            }
        }
    }

    property var wizardLoader: Loader {
        active: (Backend.windows.wizardOpen || false)
        source: "WizardWindow.qml"
    }
}
