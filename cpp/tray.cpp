// The tray icon and its menu (also the island's right-click menu).
#include "bridge_internal.h"

void IslandBridge::setupTray(const QIcon& icon) {
    m_menu = new QMenu();
    m_menu->setStyleSheet(QStringLiteral(
        "QMenu {"
        "  background-color: #1c1c1f;"
        "  color: #ebebf0;"
        "  border: 1px solid #303036;"
        "  border-radius: 10px;"
        "  padding: 5px;"
        "  font-size: 12px;"
        "}"
        "QMenu::item {"
        "  padding: 6px 22px 6px 12px;"
        "  border-radius: 6px;"
        "}"
        "QMenu::item:selected {"
        "  background-color: #34343a;"
        "}"
        "QMenu::separator {"
        "  height: 1px;"
        "  background: #303036;"
        "  margin: 4px 8px;"
        "}"
        "QMenu::indicator {"
        "  width: 14px;"
        "  height: 14px;"
        "  margin-left: 6px;"
        "}"
    ));

    connect(m_menu->addAction(QStringLiteral("Open island")), &QAction::triggered, this, [this]() {
        dispatch(QStringLiteral("tray:open"));
    });
    connect(m_menu->addAction(QStringLiteral("Launcher")), &QAction::triggered, this, [this]() {
        dispatch(QStringLiteral("tray:launcher"));
    });
    connect(m_menu->addAction(QStringLiteral("Wallpapers")), &QAction::triggered, this, [this]() {
        dispatch(QStringLiteral("tray:wallpapers"));
    });
    connect(m_menu->addAction(QStringLiteral("Settings")), &QAction::triggered, this, [this]() {
        dispatch(QStringLiteral("tray:settings"));
    });
    connect(m_menu->addAction(QStringLiteral("Setup wizard...")), &QAction::triggered, this, [this]() {
        dispatch(QStringLiteral("tray:wizard"));
    });

    m_dndAction = m_menu->addAction(QStringLiteral("Do not disturb"));
    m_dndAction->setCheckable(true);
    connect(m_dndAction, &QAction::triggered, this, [this](bool checked) {
        dispatch(QStringLiteral("tray:dnd"), checked);
    });

    m_caffeineAction = m_menu->addAction(QStringLiteral("Caffeine (keep awake)"));
    m_caffeineAction->setCheckable(true);
    connect(m_caffeineAction, &QAction::triggered, this, [this](bool checked) {
        dispatch(QStringLiteral("tray:caffeine"), checked);
    });

    m_menu->addSeparator();
    connect(m_menu->addAction(QStringLiteral("Quit")), &QAction::triggered, this, [this]() {
        dispatch(QStringLiteral("tray:quit"));
    });

    m_tray = new QSystemTrayIcon(icon, this);
    m_tray->setToolTip(QStringLiteral("Dynamic Island"));
    m_tray->setContextMenu(m_menu);
    connect(m_tray, &QSystemTrayIcon::activated, this, [this](QSystemTrayIcon::ActivationReason reason) {
        if (reason == QSystemTrayIcon::Trigger) {
            dispatch(QStringLiteral("tray:open"));
        } else if (reason == QSystemTrayIcon::DoubleClick) {
            dispatch(QStringLiteral("tray:settings"));
        }
    });
    m_tray->show();
}

void IslandBridge::openContextMenu() {
    if (m_menu) {
        m_menu->popup(QCursor::pos());
    }
}

void IslandBridge::syncTray(bool dndOn, bool caffeineOn) {
    if (m_dndAction) {
        QSignalBlocker b(m_dndAction);
        m_dndAction->setChecked(dndOn);
    }
    if (m_caffeineAction) {
        QSignalBlocker b(m_caffeineAction);
        m_caffeineAction->setChecked(caffeineOn);
    }
}
