#include "qt_bridge.h"

#include <QApplication>
#include <QClipboard>
#include <QCoreApplication>
#include <QCursor>
#include <QDir>
#include <QEvent>
#include <QFile>
#include <QFileInfo>
#include <QFontDatabase>
#include <QIcon>
#include <QJSValue>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonValue>
#include <QMetaObject>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQmlError>
#include <QQuickStyle>
#include <QRegularExpression>
#include <QScreen>
#include <QSGRendererInterface>
#include <QUrl>
#include <cstdio>
#include <cstring>

#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <dwmapi.h>

// Passed in by build.rs from Cargo.toml's `version`
#ifndef DI_APP_VERSION
#define DI_APP_VERSION "0.0.0"
#endif

static QPointer<IslandBridge> g_bridge;
static bool isCoveredFromAbove(HWND self, const RECT& r);
static void CALLBACK diForegroundHook(HWINEVENTHOOK, DWORD, HWND, LONG, LONG, DWORD, DWORD);

static void writeImageCallback(void* ctx, uint32_t w, uint32_t h, const uint8_t* bgra_premul) {
    if (!ctx || w == 0 || h == 0 || !bgra_premul) {
        return;
    }
    auto* out = static_cast<QImage*>(ctx);
    QImage img(static_cast<int>(w), static_cast<int>(h), QImage::Format_ARGB32_Premultiplied);
    const size_t rowBytes = static_cast<size_t>(w) * 4;
    for (uint32_t y = 0; y < h; ++y) {
        std::memcpy(img.scanLine(static_cast<int>(y)), bgra_premul + static_cast<size_t>(y) * rowBytes, rowBytes);
    }
    *out = std::move(img);
}

DiImageProvider::DiImageProvider(const DiRustCallbacks* cb)
    : QQuickImageProvider(QQuickImageProvider::Image), m_cb(*cb) {}

QImage DiImageProvider::requestImage(const QString& id, QSize* size, const QSize& requestedSize) {
    int qIdx = id.indexOf(QLatin1Char('?'));
    QString clean = qIdx >= 0 ? id.left(qIdx) : id;
    QByteArray utf8 = clean.toUtf8();

    QImage result;
    if (m_cb.on_get_image) {
        m_cb.on_get_image(
            m_cb.user_data,
            utf8.constData(),
            static_cast<size_t>(utf8.size()),
            &result,
            &writeImageCallback
        );
    }
    if (result.isNull()) {
        result = QImage(1, 1, QImage::Format_ARGB32_Premultiplied);
        result.fill(Qt::transparent);
    }
    if (size) {
        *size = result.size();
    }
    if (requestedSize.width() > 0 && requestedSize.height() > 0 && result.width() > 1) {
        return result.scaled(requestedSize, Qt::KeepAspectRatio, Qt::SmoothTransformation);
    }
    return result;
}

IslandBridge::IslandBridge(const DiRustCallbacks& cb, QObject* parent)
    : QObject(parent), m_cb(cb) {
    m_interactiveRect = QRectF(0, 0, 260, 48);

    connect(&m_tickTimer, &QTimer::timeout, this, &IslandBridge::onPeriodicTick);
    m_tickTimer.start(50);

    connect(&m_hitTimer, &QTimer::timeout, this, &IslandBridge::onHitTestTick);
    m_hitTimer.start(25);

    // React the moment another window takes the foreground (see onForegroundChanged)
    m_fgHook = SetWinEventHook(
        EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_FOREGROUND,
        nullptr,
        diForegroundHook,
        0,
        0,
        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS
    );
}

IslandBridge::~IslandBridge() {
    if (m_fgHook) {
        UnhookWinEvent(static_cast<HWINEVENTHOOK>(m_fgHook));
        m_fgHook = nullptr;
    }
    delete m_tray;
    delete m_menu;
}

void IslandBridge::notifyReady() {
    if (m_cb.on_ready) {
        m_cb.on_ready(m_cb.user_data);
    }
}

void IslandBridge::handleWake() {
    if (m_cb.on_tick) {
        m_cb.on_tick(m_cb.user_data);
    }
}

void IslandBridge::shutdown() {
    m_tickTimer.stop();
    m_hitTimer.stop();
    if (m_fgHook) {
        UnhookWinEvent(static_cast<HWINEVENTHOOK>(m_fgHook));
        m_fgHook = nullptr;
    }
    if (m_tray) {
        m_tray->hide();
    }
    QCoreApplication::exit(0);
}

void IslandBridge::onPeriodicTick() {
    if (m_cb.on_tick) {
        m_cb.on_tick(m_cb.user_data);
    }
}

void IslandBridge::setFastTick(bool fast) {
    int want = fast ? 16 : 50;
    if (m_tickTimer.interval() != want) {
        m_tickTimer.setInterval(want);
    }
}

void IslandBridge::setTickMs(int ms) {
    const int want = ms < 8 ? 8 : (ms > 1000 ? 1000 : ms);
    if (m_tickTimer.interval() != want) {
        m_tickTimer.setInterval(want);
    }
}

void IslandBridge::dispatch(const QString& action, const QVariant& payload) {
    if (!m_cb.on_action) {
        return;
    }
    QByteArray actUtf8 = action.toUtf8();
    QVariant val = payload;
    if (val.userType() == qMetaTypeId<QJSValue>()) {
        val = val.value<QJSValue>().toVariant();
    }
    QByteArray jsonBytes;
    if (!val.isValid() || val.isNull()) {
        jsonBytes = QByteArrayLiteral("{}");
    } else if (val.typeId() == QMetaType::QVariantMap || val.typeId() == QMetaType::QVariantList) {
        jsonBytes = QJsonDocument::fromVariant(val).toJson(QJsonDocument::Compact);
    } else {
        QJsonObject wrap;
        wrap.insert(QStringLiteral("value"), QJsonValue::fromVariant(val));
        jsonBytes = QJsonDocument(wrap).toJson(QJsonDocument::Compact);
    }
    m_cb.on_action(
        m_cb.user_data,
        actUtf8.constData(),
        static_cast<size_t>(actUtf8.size()),
        jsonBytes.constData(),
        static_cast<size_t>(jsonBytes.size())
    );
}

bool IslandBridge::eventFilter(QObject* watched, QEvent* event) {
    if (watched == m_islandWin && event) {
        if (event->type() == QEvent::MouseButtonPress) {
            const bool expanded = m_island.value(QStringLiteral("expanded")).toBool();
            const QString overlay = m_island.value(QStringLiteral("overlay")).toString();
            if (expanded || !overlay.isEmpty()) {
                if (!m_island.value(QStringLiteral("pinned")).toBool()) {
                    dispatch(QStringLiteral("island:pin"));
                }
                if (!m_focusAllowed) {
                    setKeyboardFocusAllowed(true, true);
                }
            }
        }
    }
    return QObject::eventFilter(watched, event);
}

void IslandBridge::registerIslandWindow(QQuickWindow* win) {
    if (m_islandWin && m_islandWin != win) {
        m_islandWin->removeEventFilter(this);
    }
    m_islandWin = win;
    if (!win) {
        return;
    }
    win->installEventFilter(this);
    win->setColor(Qt::transparent);
    HWND hwnd = reinterpret_cast<HWND>(win->winId());
    if (hwnd) {
        LONG_PTR ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        ex |= WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE;
        ex &= ~WS_EX_APPWINDOW;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        m_isClickThrough = false;
        m_focusAllowed = false;

        int cornerNone = 1; // DWMWCP_DONOTROUND so DWM never clips or borders the transparent canvas
        DwmSetWindowAttribute(hwnd, 33, &cornerNone, sizeof(cornerNone));
        BOOL dark = TRUE;
        DwmSetWindowAttribute(hwnd, 20, &dark, sizeof(dark));

        MARGINS margins = {-1, -1, -1, -1};
        DwmExtendFrameIntoClientArea(hwnd, &margins);

        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED
        );

        if (m_cb.on_island_hwnd) {
            m_cb.on_island_hwnd(m_cb.user_data, reinterpret_cast<void*>(hwnd));
        }
    }
}

void IslandBridge::registerAuxWindow(const QString& kind, QQuickWindow* win) {
    HWND hwnd = win ? reinterpret_cast<HWND>(win->winId()) : nullptr;
    if (hwnd) {
        BOOL dark = TRUE;
        DwmSetWindowAttribute(hwnd, 20, &dark, sizeof(dark));
        int cornerRound = 2; // DWMWCP_ROUND
        DwmSetWindowAttribute(hwnd, 33, &cornerRound, sizeof(cornerRound));
    }
    if (m_cb.on_aux_hwnd) {
        QByteArray k = kind.toUtf8();
        m_cb.on_aux_hwnd(m_cb.user_data, k.constData(), static_cast<size_t>(k.size()), reinterpret_cast<void*>(hwnd));
    }
}

void IslandBridge::prepareOverlayWindow(QQuickWindow* win) {
    if (!win) {
        return;
    }
    win->setColor(Qt::transparent);
    HWND hwnd = reinterpret_cast<HWND>(win->winId());
    if (!hwnd) {
        return;
    }
    // Exactly the island's transparency recipe (proven here), plus permanent click-through:
    // the surface only ever draws a card in flight and must never take a click or focus.
    LONG_PTR ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    ex |= WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
    ex &= ~WS_EX_APPWINDOW;
    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
    SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);

    int cornerNone = 1; // DWMWCP_DONOTROUND: never clip the card against the surface's corners
    DwmSetWindowAttribute(hwnd, 33, &cornerNone, sizeof(cornerNone));
    MARGINS margins = {-1, -1, -1, -1};
    DwmExtendFrameIntoClientArea(hwnd, &margins);
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED
    );

    // Registered as an aux window so the fullscreen / overlap check never mistakes it for an app.
    if (m_cb.on_aux_hwnd) {
        static const QByteArray kind("motion");
        m_cb.on_aux_hwnd(m_cb.user_data, kind.constData(), static_cast<size_t>(kind.size()), reinterpret_cast<void*>(hwnd));
    }
}

void IslandBridge::raiseOverlayWindow(QQuickWindow* win) {
    if (!win) {
        return;
    }
    HWND hwnd = reinterpret_cast<HWND>(win->winId());
    if (hwnd) {
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

QPointF IslandBridge::cursorPos() const {
    return QPointF(QCursor::pos());
}

QVariantMap IslandBridge::screenInfoAt(double x, double y) const {
    const QPoint pt(qRound(x), qRound(y));
    QScreen* s = QGuiApplication::screenAt(pt);
    if (!s) {
        s = QGuiApplication::primaryScreen();
    }
    QVariantMap m;
    if (!s) {
        return m;
    }
    const QRect g = s->geometry();
    const QRect a = s->availableGeometry();
    const int probeY = qBound(g.top(), pt.y(), g.bottom());
    auto otherScreenAt = [s](int px, int py) {
        QScreen* n = QGuiApplication::screenAt(QPoint(px, py));
        return n != nullptr && n != s;
    };
    m.insert(QStringLiteral("x"), g.x());
    m.insert(QStringLiteral("y"), g.y());
    m.insert(QStringLiteral("w"), g.width());
    m.insert(QStringLiteral("h"), g.height());
    m.insert(QStringLiteral("ax"), a.x());
    m.insert(QStringLiteral("ay"), a.y());
    m.insert(QStringLiteral("aw"), a.width());
    m.insert(QStringLiteral("ah"), a.height());
    m.insert(QStringLiteral("leftOpen"), !otherScreenAt(g.left() - 2, probeY));
    m.insert(QStringLiteral("rightOpen"), !otherScreenAt(g.right() + 2, probeY));
    return m;
}

void IslandBridge::setIslandInteractiveRect(double x, double y, double w, double h) {
    QRectF next(x, y, w, h);
    const bool expanded = m_island.value(QStringLiteral("expanded")).toBool();
    if (expanded && m_cursorInside && (next.height() + 2.0 < m_interactiveRect.height() || next.width() + 2.0 < m_interactiveRect.width())) {
        m_graceRect = m_hasGraceRect ? m_graceRect.united(m_interactiveRect).united(next) : m_interactiveRect.united(next);
        m_hasGraceRect = true;
    } else if (!expanded) {
        m_hasGraceRect = false;
    }
    m_interactiveRect = next;
    onHitTestTick();
}

void IslandBridge::setIslandBubbleRect(int index, double x, double y, double w, double h) {
    if (index < 0 || index > 1) {
        return;
    }
    const QRectF next = (w > 0.5 && h > 0.5) ? QRectF(x, y, w, h) : QRectF();
    if (next == m_bubbleRects[index]) {
        return;
    }
    m_bubbleRects[index] = next;
    onHitTestTick();
}

void IslandBridge::setKeyboardFocusAllowed(bool allow, bool activateNow) {
    if (!m_islandWin) {
        return;
    }
    HWND hwnd = reinterpret_cast<HWND>(m_islandWin->winId());
    if (!hwnd) {
        return;
    }
    if (m_focusAllowed != allow) {
        m_focusAllowed = allow;
        LONG_PTR ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if (allow) {
            ex &= ~WS_EX_NOACTIVATE;
        } else {
            ex |= WS_EX_NOACTIVATE;
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
    }
    if (allow && activateNow) {
        updateClickThrough(false);
        AllowSetForegroundWindow(GetCurrentProcessId());
        SetForegroundWindow(hwnd);
        m_islandWin->requestActivate();
    }
}

void IslandBridge::updateClickThrough(bool passThrough) {
    if (!m_islandWin) {
        return;
    }
    HWND hwnd = reinterpret_cast<HWND>(m_islandWin->winId());
    if (!hwnd) {
        return;
    }
    const LONG_PTR cur = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    LONG_PTR ex = cur | WS_EX_LAYERED;
    if (passThrough) {
        ex |= WS_EX_TRANSPARENT;
    } else {
        ex &= ~WS_EX_TRANSPARENT;
    }
    m_isClickThrough = passThrough;
    if (ex == cur) {
        return;
    }
    const bool relayer = (cur & WS_EX_LAYERED) == 0;
    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
    if (relayer) {
        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
    }
}

void IslandBridge::onHitTestTick() {
    if (!m_islandWin || !m_islandWin->isVisible()) {
        if (m_cursorInside) {
            m_cursorInside = false;
            emit cursorInsideChanged();
        }
        if (m_cursorBubble != -1) {
            m_cursorBubble = -1;
            emit cursorBubbleChanged();
        }
        return;
    }
    if (m_menu && m_menu->isVisible()) {
        updateClickThrough(false);
        return;
    }
    HWND hwnd = reinterpret_cast<HWND>(m_islandWin->winId());
    if (!hwnd) {
        return;
    }
    POINT pt;
    RECT wr;
    if (!GetCursorPos(&pt) || !GetWindowRect(hwnd, &wr)) {
        return;
    }
    double dpr = m_islandWin->effectiveDevicePixelRatio();
    if (dpr <= 0.0) {
        dpr = 1.0;
    }

    auto pointInLogical = [&](const QRectF& r, double padX, double padTop, double padBot) -> bool {
        const double rx = wr.left + (r.x() - padX) * dpr;
        const double ry = wr.top + (r.y() - padTop) * dpr;
        const double rw = (r.width() + padX * 2.0) * dpr;
        const double rh = (r.height() + padTop + padBot) * dpr;
        return pt.x >= rx && pt.x <= rx + rw && pt.y >= ry && pt.y <= ry + rh;
    };

    // The bubbles beside the pill (clock, timer) are hover zones of their own: hovering one stretches
    // it, it never opens the island. Where the island's hover padding reaches over one, the bubble wins.
    int hitBubble = -1;
    for (int i = 0; i < 2; ++i) {
        if (!m_bubbleRects[i].isEmpty() && pointInLogical(m_bubbleRects[i], 3.0, 3.0, 3.0)) {
            hitBubble = i;
            break;
        }
    }
    const bool insideBubble = hitBubble >= 0;
    bool inside = !insideBubble && pointInLogical(m_interactiveRect, 6.0, 10.0, 8.0);
    // Poll fast only while the cursor is on or near the island; far away a slower poll is plenty
    // (the near band switches back to 25 ms long before the pointer can reach the island).
    const bool nearIsland = pointInLogical(m_interactiveRect, 140.0, 40.0, 160.0);
    if (m_hasGraceRect) {
        if (pointInLogical(m_graceRect, 8.0, 10.0, 10.0)) {
            inside = true;
        } else {
            m_hasGraceRect = false;
        }
    }

    if (inside != m_cursorInside) {
        m_cursorInside = inside;
        emit cursorInsideChanged();
    }
    if (hitBubble != m_cursorBubble) {
        m_cursorBubble = hitBubble;
        emit cursorBubbleChanged();
    }

    const bool mouseHeld = ((GetAsyncKeyState(VK_LBUTTON) & 0x8000) != 0)
        || ((GetAsyncKeyState(VK_RBUTTON) & 0x8000) != 0)
        || ((GetAsyncKeyState(VK_MBUTTON) & 0x8000) != 0);
    const bool keepSolid = inside || insideBubble || (mouseHeld && !m_isClickThrough);
    updateClickThrough(!keepSolid);

    // (the far poll also bounds how long anything can sit on top of the island unnoticed)
    const int wantInterval = (inside || insideBubble || nearIsland || mouseHeld || m_hasGraceRect) ? 25 : 50;
    if (m_hitTimer.interval() != wantInterval) {
        m_hitTimer.setInterval(wantInterval);
    }

    // Stay above the taskbar & co. A visible window above us that overlaps the island means
    // z-order churn put something on top (typically the taskbar raising itself when focus returns
    // to it after a click on the island): re-assert at once. Walking the z-order is a few cheap
    // lookups; calling SetWindowPos itself on every poll is what used to cost CPU, so that only
    // happens when needed, plus a slow once-a-second safety net.
    RECT islandRect;
    islandRect.left = wr.left + static_cast<LONG>(m_interactiveRect.x() * dpr);
    islandRect.top = wr.top + static_cast<LONG>(m_interactiveRect.y() * dpr);
    islandRect.right = islandRect.left + static_cast<LONG>(m_interactiveRect.width() * dpr);
    islandRect.bottom = islandRect.top + static_cast<LONG>(m_interactiveRect.height() * dpr);
    if (isCoveredFromAbove(hwnd, islandRect) || GetTickCount64() - m_lastTopmostMs >= 1000) {
        assertTopmost();
    }
}

// True when a visible window of another process sits above `self` in the z-order and overlaps `r`.
// Click-through overlays (WS_EX_TRANSPARENT) and cloaked windows don't block anything, so they
// don't count (and fighting them for the top spot would only cause flicker).
static bool isCoveredFromAbove(HWND self, const RECT& r) {
    const DWORD ownPid = GetCurrentProcessId();
    int guard = 0;
    for (HWND h = GetWindow(self, GW_HWNDPREV); h && guard < 256; h = GetWindow(h, GW_HWNDPREV), ++guard) {
        if (!IsWindowVisible(h)) {
            continue;
        }
        DWORD pid = 0;
        GetWindowThreadProcessId(h, &pid);
        if (pid == ownPid) {
            continue;
        }
        if ((GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TRANSPARENT) != 0) {
            continue;
        }
        RECT wr2;
        RECT overlap;
        if (!GetWindowRect(h, &wr2) || !IntersectRect(&overlap, &wr2, &r)) {
            continue;
        }
        BOOL cloaked = FALSE;
        if (SUCCEEDED(DwmGetWindowAttribute(h, 14 /* DWMWA_CLOAKED */, &cloaked, sizeof(cloaked))) && cloaked) {
            continue;
        }
        return true;
    }
    return false;
}

void IslandBridge::assertTopmost() {
    if (!m_islandWin) {
        return;
    }
    HWND hwnd = reinterpret_cast<HWND>(m_islandWin->winId());
    if (!hwnd) {
        return;
    }
    m_lastTopmostMs = GetTickCount64();
    SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
}

// Foreground moved to another app (e.g. back to the taskbar after a click on the island): the
// shell may raise that window above us, so climb back right away, and once more a moment later
// for windows that raise themselves a beat after activation.
void IslandBridge::onForegroundChanged() {
    assertTopmost();
    QPointer<IslandBridge> self(this);
    QTimer::singleShot(90, this, [self]() {
        if (self) {
            self->assertTopmost();
        }
    });
}

static void CALLBACK diForegroundHook(HWINEVENTHOOK, DWORD, HWND, LONG, LONG, DWORD, DWORD) {
    if (g_bridge) {
        g_bridge->onForegroundChanged();
    }
}

void IslandBridge::setViz(const QVariantList& levels, bool live) {
    m_vizLevels = levels;
    m_vizLive = live;
    emit vizChanged();
}

void IslandBridge::startWindowDrag(QQuickWindow* win) {
    if (win) {
        win->startSystemMove();
    }
}

void IslandBridge::copyText(const QString& text) {
    dispatch(QStringLiteral("clipboard:suppressSelf"));
    if (auto* cb = QGuiApplication::clipboard()) {
        cb->setText(text);
    }
}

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

void IslandBridge::updateSlice(int32_t sliceId, const QByteArray& jsonUtf8) {
    QJsonParseError err;
    QJsonDocument doc = QJsonDocument::fromJson(jsonUtf8, &err);
    if (err.error != QJsonParseError::NoError || !doc.isObject()) {
        return;
    }
    QVariantMap map = doc.object().toVariantMap();
    switch (sliceId) {
        case SLICE_THEME:
            m_theme = std::move(map);
            emit themeChanged();
            break;
        case SLICE_SETTINGS:
            m_settings = std::move(map);
            emit settingsChanged();
            break;
        case SLICE_ISLAND:
            m_island = std::move(map);
            emit islandChanged();
            break;
        case SLICE_ACTIVE_EVENT:
            m_activeEvent = std::move(map);
            emit activeEventChanged();
            break;
        case SLICE_MEDIA:
            m_media = std::move(map);
            emit mediaChanged();
            break;
        case SLICE_TIMER:
            m_timer = std::move(map);
            emit timerChanged();
            break;
        case SLICE_TODOS:
            m_todos = std::move(map);
            emit todosChanged();
            break;
        case SLICE_SHELF:
            m_shelf = std::move(map);
            emit shelfChanged();
            break;
        case SLICE_STATS:
            m_stats = std::move(map);
            emit statsChanged();
            break;
        case SLICE_AI:
            m_ai = std::move(map);
            emit aiChanged();
            break;
        case SLICE_GAMES:
            m_games = std::move(map);
            emit gamesChanged();
            break;
        case SLICE_LAUNCHER:
            m_launcher = std::move(map);
            emit launcherChanged();
            break;
        case SLICE_WALLPAPERS:
            m_wallpapers = std::move(map);
            emit wallpapersChanged();
            break;
        case SLICE_WINDOWS:
            m_windows = std::move(map);
            emit windowsChanged();
            break;
        case SLICE_LYRICS:
            m_lyrics = std::move(map);
            emit lyricsChanged();
            break;
        default:
            break;
    }
}

static void loadBundledFonts(const QString& dirPath) {
    QDir dir(dirPath);
    if (!dir.exists()) {
        return;
    }
    const QStringList files = dir.entryList(QStringList() << QStringLiteral("*.ttf") << QStringLiteral("*.otf"), QDir::Files);
    for (const QString& f : files) {
        QFontDatabase::addApplicationFont(dir.filePath(f));
    }
}

static QString bridgeModuleDir() {
    HMODULE hSelf = nullptr;
    if (GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            reinterpret_cast<LPCWSTR>(&bridgeModuleDir),
            &hSelf) && hSelf) {
        wchar_t buf[2048] = {};
        DWORD len = GetModuleFileNameW(hSelf, buf, 2047);
        if (len > 0) {
            return QFileInfo(QString::fromWCharArray(buf, static_cast<int>(len))).absolutePath();
        }
    }
    return QString();
}

static void ensureResourcesRegistered() {
    Q_INIT_RESOURCE(resources);
}

// A GUI-subsystem app sends qWarning() to OutputDebugString, where nobody sees it. With
// DI_QML_LOG set, also append every Qt message (Loader / binding errors included) to that file.
static void diMessageHandler(QtMsgType type, const QMessageLogContext& ctx, const QString& msg) {
    static const QString path = qEnvironmentVariable("DI_QML_LOG");
    const QString line = qFormatLogMessage(type, ctx, msg) + QLatin1Char('\n');
    OutputDebugStringW(reinterpret_cast<const wchar_t*>(line.utf16()));
    if (!path.isEmpty()) {
        QFile f(path);
        if (f.open(QIODevice::WriteOnly | QIODevice::Append | QIODevice::Text)) {
            f.write(line.toUtf8());
        }
    }
}

extern "C" {

int di_qt_run(const DiRustCallbacks* cb, int32_t renderer_mode) {
    if (!cb) {
        return 1;
    }
    ensureResourcesRegistered();
    if (!qEnvironmentVariableIsEmpty("DI_QML_LOG")) {
        qInstallMessageHandler(diMessageHandler);
    }

    QGuiApplication::setHighDpiScaleFactorRoundingPolicy(
        Qt::HighDpiScaleFactorRoundingPolicy::PassThrough
    );
    QQuickWindow::setDefaultAlphaBuffer(true);
    if (renderer_mode == 1) {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
    }
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    const QString bridgeDir = bridgeModuleDir();
    if (!bridgeDir.isEmpty()) {
        QCoreApplication::addLibraryPath(bridgeDir);
    }

    int argc = 1;
    char arg0[] = "DynamicIsland";
    char* argv[] = { arg0, nullptr };

    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("Dynamic Island"));
    app.setApplicationVersion(QStringLiteral(DI_APP_VERSION));
    app.setQuitOnLastWindowClosed(false);

    const QString appDir = QCoreApplication::applicationDirPath();
    loadBundledFonts(appDir + QStringLiteral("/fonts"));
    if (!bridgeDir.isEmpty() && bridgeDir != appDir) {
        loadBundledFonts(bridgeDir + QStringLiteral("/fonts"));
    }
    loadBundledFonts(QDir::currentPath() + QStringLiteral("/fonts"));

    QIcon appIcon(QStringLiteral(":/DynamicIsland.ico"));
    if (appIcon.isNull()) {
        QString diskIco = appDir + QStringLiteral("/DynamicIsland.ico");
        if (QFileInfo::exists(diskIco)) {
            appIcon = QIcon(diskIco);
        } else if (QFileInfo::exists(QStringLiteral("DynamicIsland.ico"))) {
            appIcon = QIcon(QStringLiteral("DynamicIsland.ico"));
        }
    }
    if (!appIcon.isNull()) {
        app.setWindowIcon(appIcon);
    }

    IslandBridge bridge(*cb);
    g_bridge = &bridge;
    bridge.setupTray(appIcon);
    bridge.notifyReady();

    QQmlApplicationEngine engine;
    if (!bridgeDir.isEmpty() && QDir(bridgeDir + QStringLiteral("/qml")).exists()) {
        engine.addImportPath(bridgeDir + QStringLiteral("/qml"));
    }
    const QString qmlLogPath = qEnvironmentVariable("DI_QML_LOG");
    QObject::connect(&engine, &QQmlApplicationEngine::warnings, [&qmlLogPath](const QList<QQmlError>& warnings) {
        for (const QQmlError& err : warnings) {
            const QByteArray line = err.toString().toUtf8() + '\n';
            std::fwrite(line.constData(), 1, static_cast<size_t>(line.size()), stderr);
            std::fflush(stderr);
            if (!qmlLogPath.isEmpty()) {
                QFile f(qmlLogPath);
                if (f.open(QIODevice::WriteOnly | QIODevice::Append | QIODevice::Text)) {
                    f.write(line);
                }
            }
        }
    });
    engine.addImageProvider(QStringLiteral("di"), new DiImageProvider(cb));
    engine.rootContext()->setContextProperty(QStringLiteral("Backend"), &bridge);

    const bool devQml = qEnvironmentVariableIntValue("DI_DEV_QML") == 1;
    QUrl mainUrl(QStringLiteral("qrc:/qml/Main.qml"));
    if (devQml && QFileInfo::exists(QStringLiteral("qml/Main.qml"))) {
        mainUrl = QUrl::fromLocalFile(QFileInfo(QStringLiteral("qml/Main.qml")).absoluteFilePath());
    }
    engine.load(mainUrl);
    if (engine.rootObjects().isEmpty()) {
        g_bridge = nullptr;
        return 2;
    }

    int code = app.exec();
    g_bridge = nullptr;
    return code;
}

void di_qt_post_viz(const float* levels, size_t n, bool live) {
    if (!g_bridge) {
        return;
    }
    QVariantList list;
    list.reserve(static_cast<qsizetype>(n));
    for (size_t i = 0; i < n; ++i) {
        list.append(static_cast<double>(levels[i]));
    }
    QPointer<IslandBridge> bridge = g_bridge.data();
    QMetaObject::invokeMethod(
        g_bridge.data(),
        [bridge, list, live]() {
            if (bridge) {
                bridge->setViz(list, live);
            }
        },
        Qt::QueuedConnection
    );
}

void di_qt_set_slice(int32_t slice_id, const char* json_utf8, size_t json_len) {
    if (!g_bridge || !json_utf8) {
        return;
    }
    QByteArray bytes(json_utf8, static_cast<qsizetype>(json_len));
    g_bridge->updateSlice(slice_id, bytes);
}

void di_qt_emit_party(int32_t seed) {
    if (g_bridge) {
        emit g_bridge->partyTriggered(seed);
    }
}

void di_qt_emit_mini_ping(const char* color_utf8, size_t len) {
    if (g_bridge && color_utf8) {
        emit g_bridge->miniPingTriggered(QString::fromUtf8(color_utf8, static_cast<qsizetype>(len)));
    }
}

void di_qt_emit_shake() {
    if (g_bridge) {
        emit g_bridge->shakeTriggered();
    }
}

void di_qt_emit_focus(const char* target_utf8, size_t len) {
    if (g_bridge && target_utf8) {
        emit g_bridge->focusInputRequested(QString::fromUtf8(target_utf8, static_cast<qsizetype>(len)));
    }
}

void di_qt_emit_settings_search(const char* query_utf8, size_t len) {
    if (g_bridge && query_utf8) {
        emit g_bridge->settingsSearchRequested(QString::fromUtf8(query_utf8, static_cast<qsizetype>(len)));
    }
}

// Screenshots for docs (`--ipc snap <dir> <prefix>`, debug builds of the session only): renders each
// visible window of the app offscreen, so transparency survives and nothing behind the window (the
// desktop, other apps) is captured, then crops to the drawn pixels plus room for the soft shadows.
void di_qt_snap(const char* dir_utf8, size_t dir_len, const char* prefix_utf8, size_t prefix_len) {
    if (!dir_utf8) {
        return;
    }
    const QString dir = QString::fromUtf8(dir_utf8, static_cast<qsizetype>(dir_len));
    const QString prefix = prefix_utf8 ? QString::fromUtf8(prefix_utf8, static_cast<qsizetype>(prefix_len)) : QString();
    QDir().mkpath(dir);
    for (QWindow* w : QGuiApplication::topLevelWindows()) {
        auto* qw = qobject_cast<QQuickWindow*>(w);
        if (!qw || !qw->isVisible() || qw->width() < 4 || qw->height() < 4) {
            continue;
        }
        const QString title = qw->title();
        QString name;
        if (title == QStringLiteral("Dynamic Island Overlay")) {
            name = QStringLiteral("island");
        } else if (title == QStringLiteral("Dynamic Island Settings")) {
            name = QStringLiteral("settings");
        } else if (title == QStringLiteral("Dynamic Island Motion")) {
            continue; // the hand-off surface: empty between hand-offs
        } else {
            name = title.toLower();
            name.replace(QRegularExpression(QStringLiteral("[^a-z0-9]+")), QStringLiteral("-"));
        }
        QImage img = qw->grabWindow().convertToFormat(QImage::Format_ARGB32);
        if (img.isNull()) {
            continue;
        }
        int left = img.width(), top = img.height(), right = -1, bottom = -1;
        for (int y = 0; y < img.height(); ++y) {
            const QRgb* row = reinterpret_cast<const QRgb*>(img.constScanLine(y));
            for (int x = 0; x < img.width(); ++x) {
                if (qAlpha(row[x]) > 6) {
                    left = qMin(left, x);
                    right = qMax(right, x);
                    top = qMin(top, y);
                    bottom = qMax(bottom, y);
                }
            }
        }
        if (right < left || bottom < top) {
            continue;
        }
        const int pad = qRound(12 * img.devicePixelRatio());
        const QRect box = QRect(QPoint(left, top), QPoint(right, bottom)).adjusted(-pad, -pad, pad, pad) & img.rect();
        const QString file = dir + QStringLiteral("/") + (prefix.isEmpty() ? name : prefix + QStringLiteral("-") + name) + QStringLiteral(".png");
        img.copy(box).save(file, "PNG");
    }
}

void di_qt_sync_tray(bool dnd_on, bool caffeine_on) {
    if (g_bridge) {
        g_bridge->syncTray(dnd_on, caffeine_on);
    }
}

void di_qt_set_fast_tick(bool fast_16ms) {
    if (g_bridge) {
        g_bridge->setFastTick(fast_16ms);
    }
}

void di_qt_set_tick_ms(int32_t ms) {
    if (g_bridge) {
        g_bridge->setTickMs(ms);
    }
}

void di_qt_wake() {
    if (g_bridge) {
        QMetaObject::invokeMethod(g_bridge.data(), &IslandBridge::handleWake, Qt::QueuedConnection);
    }
}

void di_qt_quit() {
    if (g_bridge) {
        QMetaObject::invokeMethod(g_bridge.data(), &IslandBridge::shutdown, Qt::QueuedConnection);
    } else if (qApp) {
        QMetaObject::invokeMethod(qApp, &QCoreApplication::quit, Qt::QueuedConnection);
    }
}

} // extern "C"
