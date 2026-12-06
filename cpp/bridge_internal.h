// Shared by the bridge's .cpp files (not by Rust): the includes they all use, the one live bridge,
// and the Win32 foreground hook the bridge installs.
//
//   bridge.cpp         IslandBridge core: image provider, ticks, dispatch, slices, viz, clipboard
//   island_window.cpp  how the island window behaves on Windows: registration, click-through and
//                      hit testing, keyboard focus, staying topmost, overlay windows, screen info
//   tray.cpp           the tray icon and its menu
//   c_api.cpp          the extern "C" functions Rust calls (flux_qt_run, flux_qt_set_slice, …)
#pragma once

#include "qt_bridge.h"

#include <QApplication>
#include <QClipboard>
#include <QCoreApplication>
#include <QCursor>
#include <QDir>
#include <QElapsedTimer>
#include <QEvent>
#include <QFile>
#include <QFileInfo>
#include <QFontDatabase>
#include <QSet>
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
#include <QThread>
#include <QThreadPool>
#include <QUrl>
#include <cstdio>
#include <cstring>
#include <memory>

#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <dwmapi.h>

// Passed in by build.rs from Cargo.toml's `version`
#ifndef FLUX_APP_VERSION
#define FLUX_APP_VERSION "0.0.0"
#endif
// Passed in by build.rs: the hash the bridge was built from, shared with the exe (env FLUX_BRIDGE_ID)
#ifndef FLUX_BRIDGE_ID
#define FLUX_BRIDGE_ID ""
#endif

// The bridge while flux_qt_run runs (null before and after); the C API and the Win32 hooks use it.
extern QPointer<IslandBridge> g_bridge;

// Foreground moved to another app: tells the bridge (installed by IslandBridge's constructor).
void CALLBACK fluxForegroundHook(HWINEVENTHOOK, DWORD, HWND, LONG, LONG, DWORD, DWORD);
