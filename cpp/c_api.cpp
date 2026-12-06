// The extern "C" functions Rust calls: flux_qt_run (creates the app, the engine and the bridge, and
// runs the event loop), slices, signals, ticks, tray state, screenshots, wake and quit.
#include "bridge_internal.h"

QPointer<IslandBridge> g_bridge;

// Registers the bundled fonts in `dirPath`. Each file name once, wherever it's found first (a
// font Qt registers is kept in memory: the same 17 MB loaded from next to the exe, next to the
// bridge and the working folder was 57 MB). Italics are skipped: no text in the app is italic.
static void loadBundledFonts(const QString& dirPath, QSet<QString>& loaded) {
    QDir dir(dirPath);
    if (!dir.exists()) {
        return;
    }
    const QStringList files = dir.entryList(QStringList() << QStringLiteral("*.ttf") << QStringLiteral("*.otf"), QDir::Files);
    for (const QString& f : files) {
        const QString key = f.toLower();
        if (loaded.contains(key) || key.contains(QStringLiteral("italic"))) {
            continue;
        }
        if (QFontDatabase::addApplicationFont(dir.filePath(f)) >= 0) {
            loaded.insert(key);
        }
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
// FLUX_QML_LOG set, also append every Qt message (Loader / binding errors included) to that file.
static void fluxMessageHandler(QtMsgType type, const QMessageLogContext& ctx, const QString& msg) {
    static const QString path = qEnvironmentVariable("FLUX_QML_LOG");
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

const char* flux_qt_build_id() {
    return FLUX_BRIDGE_ID;
}

int flux_qt_run(const FluxRustCallbacks* cb, int32_t renderer_mode) {
    if (!cb) {
        return 1;
    }
    ensureResourcesRegistered();
    if (!qEnvironmentVariableIsEmpty("FLUX_QML_LOG")) {
        qInstallMessageHandler(fluxMessageHandler);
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
    char arg0[] = "FluxIsland";
    char* argv[] = { arg0, nullptr };

    QApplication app(argc, argv);
    // an identifier (Qt keys its cache folder on it: %LOCALAPPDATA%\FluxIsland\cache), not the name
    // people see: that's FLUX_APP_NAME
    app.setApplicationName(QStringLiteral("FluxIsland"));
    app.setApplicationVersion(QStringLiteral(FLUX_APP_VERSION));
    app.setQuitOnLastWindowClosed(false);

    const QString appDir = QCoreApplication::applicationDirPath();
    QSet<QString> loadedFonts;
    loadBundledFonts(appDir + QStringLiteral("/fonts"), loadedFonts);
    if (!bridgeDir.isEmpty()) {
        loadBundledFonts(bridgeDir + QStringLiteral("/fonts"), loadedFonts);
    }
    loadBundledFonts(QDir::currentPath() + QStringLiteral("/fonts"), loadedFonts);

    QIcon appIcon(QStringLiteral(":/FluxIsland.ico"));
    if (appIcon.isNull()) {
        QString diskIco = appDir + QStringLiteral("/FluxIsland.ico");
        if (QFileInfo::exists(diskIco)) {
            appIcon = QIcon(diskIco);
        } else if (QFileInfo::exists(QStringLiteral("FluxIsland.ico"))) {
            appIcon = QIcon(QStringLiteral("FluxIsland.ico"));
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
    const QString qmlLogPath = qEnvironmentVariable("FLUX_QML_LOG");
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
    engine.addImageProvider(QStringLiteral("flux"), new FluxImageProvider(cb));
    engine.rootContext()->setContextProperty(QStringLiteral("Backend"), &bridge);

    const bool devQml = qEnvironmentVariableIntValue("FLUX_DEV_QML") == 1;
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

void flux_qt_post_viz(const float* levels, size_t n, bool live) {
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

void flux_qt_set_slice(int32_t slice_id, const char* json_utf8, size_t json_len) {
    if (!g_bridge || !json_utf8) {
        return;
    }
    QByteArray bytes(json_utf8, static_cast<qsizetype>(json_len));
    g_bridge->updateSlice(slice_id, bytes);
}

void flux_qt_emit_party(int32_t seed) {
    if (g_bridge) {
        emit g_bridge->partyTriggered(seed);
    }
}

void flux_qt_emit_mini_ping(const char* color_utf8, size_t len) {
    if (g_bridge && color_utf8) {
        emit g_bridge->miniPingTriggered(QString::fromUtf8(color_utf8, static_cast<qsizetype>(len)));
    }
}

void flux_qt_emit_shake() {
    if (g_bridge) {
        emit g_bridge->shakeTriggered();
    }
}

void flux_qt_emit_focus(const char* target_utf8, size_t len) {
    if (g_bridge && target_utf8) {
        emit g_bridge->focusInputRequested(QString::fromUtf8(target_utf8, static_cast<qsizetype>(len)));
    }
}

void flux_qt_emit_settings_search(const char* query_utf8, size_t len) {
    if (g_bridge && query_utf8) {
        emit g_bridge->settingsSearchRequested(QString::fromUtf8(query_utf8, static_cast<qsizetype>(len)));
    }
}

// The app's windows by their `objectName` (set in QML). Titles carry the app's display name, so they
// can't double as identifiers.
static QQuickWindow* findWindowByObjectName(const QString& objectName) {
    for (QWindow* w : QGuiApplication::topLevelWindows()) {
        auto* qw = qobject_cast<QQuickWindow*>(w);
        if (qw && qw->objectName() == objectName) {
            return qw;
        }
    }
    return nullptr;
}

// Video frames for docs and promos (`--ipc record <dir> <seconds>`, FLUX_DEBUG only). Grabs the island
// window about every 16 ms, offscreen like flux_qt_snap (alpha kept; nothing behind it, the desktop or
// other apps, can get in) and saves each grab on worker threads as <dir>/frame-00001.png, …: the
// whole window each time, so the frames line up. Grabs come as fast as they can, not exactly every
// 16 ms, so <dir>/frames.txt (written at the end) gives each frame's time, "<file> <ms since the
// start>", for turning them into a video at a steady frame rate.
void flux_qt_record(const char* dir_utf8, size_t dir_len, double seconds) {
    if (!dir_utf8 || !(seconds > 0)) {
        return;
    }
    QQuickWindow* island = findWindowByObjectName(QStringLiteral("islandWindow"));
    if (!island) {
        return;
    }
    struct Recording {
        QString dir;
        qint64 endMs = 0;
        int count = 0;
        QStringList index;
        QElapsedTimer clock;
        QThreadPool savers;
        QPointer<QQuickWindow> win;
    };
    auto rec = std::make_shared<Recording>();
    rec->dir = QString::fromUtf8(dir_utf8, static_cast<qsizetype>(dir_len));
    rec->endMs = static_cast<qint64>(seconds * 1000.0);
    rec->win = island;
    rec->savers.setMaxThreadCount(qMax(2, QThread::idealThreadCount() - 2));
    QDir().mkpath(rec->dir);

    auto* timer = new QTimer(island);
    timer->setTimerType(Qt::PreciseTimer);
    timer->setInterval(16);
    QObject::connect(timer, &QTimer::timeout, island, [rec, timer]() {
        const qint64 t = rec->clock.elapsed();
        if (!rec->win || t >= rec->endMs) {
            timer->stop();
            timer->deleteLater();
            rec->savers.waitForDone();
            QFile f(rec->dir + QStringLiteral("/frames.txt"));
            if (f.open(QIODevice::WriteOnly | QIODevice::Text)) {
                f.write(rec->index.join(QLatin1Char('\n')).toUtf8());
                f.write("\n");
            }
            return;
        }
        const QImage img = rec->win->grabWindow();
        if (img.isNull()) {
            return;
        }
        const QString name = QStringLiteral("frame-%1.png").arg(++rec->count, 5, 10, QLatin1Char('0'));
        rec->index << name + QLatin1Char(' ') + QString::number(t);
        const QString path = rec->dir + QLatin1Char('/') + name;
        // quality 80: light compression, so the savers keep up with the grabs
        rec->savers.start([img, path]() { img.save(path, "PNG", 80); });
    });
    rec->clock.start();
    timer->start();
}

// Screenshots for docs (`--ipc snap <dir> <prefix>`, debug builds of the session only): renders each
// visible window of the app offscreen, so transparency survives and nothing behind the window (the
// desktop, other apps) is captured, then crops to the drawn pixels plus room for the soft shadows.
void flux_qt_snap(const char* dir_utf8, size_t dir_len, const char* prefix_utf8, size_t prefix_len) {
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
        // the file name from the window's objectName: islandWindow → island, todoFloatWindow → todo-float
        const QString id = qw->objectName();
        if (id == QStringLiteral("motionOverlay")) {
            continue; // the hand-off surface: empty between hand-offs
        }
        QString name = id.isEmpty() ? qw->title() : id;
        if (name.endsWith(QStringLiteral("Window")) && name.size() > 6) {
            name.chop(6);
        }
        name.replace(QRegularExpression(QStringLiteral("([a-z0-9])([A-Z])")), QStringLiteral("\\1-\\2"));
        name = name.toLower();
        name.replace(QRegularExpression(QStringLiteral("[^a-z0-9]+")), QStringLiteral("-"));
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

void flux_qt_sync_tray(bool dnd_on, bool caffeine_on) {
    if (g_bridge) {
        g_bridge->syncTray(dnd_on, caffeine_on);
    }
}

void flux_qt_set_fast_tick(bool fast_16ms) {
    if (g_bridge) {
        g_bridge->setFastTick(fast_16ms);
    }
}

void flux_qt_set_tick_ms(int32_t ms) {
    if (g_bridge) {
        g_bridge->setTickMs(ms);
    }
}

void flux_qt_wake() {
    if (g_bridge) {
        QMetaObject::invokeMethod(g_bridge.data(), &IslandBridge::handleWake, Qt::QueuedConnection);
    }
}

void flux_qt_quit() {
    if (g_bridge) {
        QMetaObject::invokeMethod(g_bridge.data(), &IslandBridge::shutdown, Qt::QueuedConnection);
    } else if (qApp) {
        QMetaObject::invokeMethod(qApp, &QCoreApplication::quit, Qt::QueuedConnection);
    }
}

} // extern "C"
