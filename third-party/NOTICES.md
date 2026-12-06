# Third-party notices

Flux Island (formerly Dynamic Island for Windows) itself is MIT-licensed (see `LICENSE`). The release package also contains the
components below, each under its own license. The license texts are in this folder (or, for the
fonts, next to them in `fonts/`).

| Component | Files in the release | License |
|---|---|---|
| **Qt 6** (Core, Gui, Qml, Quick, Quick Controls, Quick Shapes, Quick Effects, Svg, Network and their plugins), © The Qt Company Ltd. and other contributors | `Qt6*.dll`, the plugin folders and `qml/` | GNU LGPL v3 (`LGPL-3.0.txt`, which includes the GPL v3 it builds on) |
| **GCC runtime** (MinGW-w64 build) | `libgcc_s_seh-1.dll`, `libstdc++-6.dll` | GNU GPL v3 with the GCC Runtime Library Exception (`GCC-RUNTIME-EXCEPTION.txt`) |
| **winpthreads** (MinGW-w64) | `libwinpthread-1.dll` | MIT-style (`winpthreads-COPYING.txt`) |
| **Inter** by Rasmus Andersson | `fonts/Inter-*.ttf` | SIL Open Font License 1.1 (`fonts/Inter-LICENSE.txt`) |
| **JetBrains Mono** (Nerd Font build) by JetBrains | `fonts/JetBrainsMonoNerdFont-*.ttf` | SIL Open Font License 1.1 (`fonts/JetBrainsMono-LICENSE.txt`) |
| **Rust crates** (serde, serde_json, regex, rand, image, zip, ureq, native-tls, chrono, base64, urlencoding, windows-rs and their dependencies) | compiled into `DynamicIsland.exe` | MIT and/or Apache-2.0 (each crate's license is published with it on crates.io; the exact versions are pinned in `Cargo.lock`) |

## Qt and the LGPL

Qt is used unmodified and linked dynamically: the Qt libraries are the separate `Qt6*.dll` files in
the package, and you may replace them with your own build of the same Qt version. Qt's source code
is available from the Qt Project at <https://download.qt.io/official_releases/qt/> and
<https://code.qt.io>. This application's own source code is available in its GitHub repository.
