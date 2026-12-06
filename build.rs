// Build script for Flux Island (Rust + Qt 6 QML):
// 1. Compiles `cpp/*.cpp` (moc on `cpp/qt_bridge.h`) + auto-generated `resources.qrc` (`qml/**` + `FluxIsland.ico`)
//    via Qt 6 `moc`, `rcc`, and MinGW `g++` into `flux_qt_bridge.dll` + `libflux_qt_bridge.dll.a` (cached by content hash).
// 2. Generates pure-Rust PE/COFF `.rsrc` (`FluxIsland.ico`, `VS_VERSION_INFO`, PerMonitorV2 DPI manifest).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The app's name as people see it (windows, tray, installer, file properties, toasts), from
/// `[package.metadata.app] name` in Cargo.toml (the single source; setup/build.rs reads it there
/// too). Rust reads it as `env!("FLUX_APP_NAME")` (`app_info::APP_NAME`), the C++ bridge as the
/// `FLUX_APP_NAME` define, QML as `Backend.appName`. Not the identifiers (the exe, %APPDATA%\FluxIsland,
/// the release files, the IPC window): those are spelled out where they're used.
fn app_name() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
        let toml = fs::read_to_string(manifest_dir.join("Cargo.toml")).expect("read Cargo.toml");
        let mut in_app = false;
        for line in toml.lines().map(str::trim) {
            if line.starts_with('[') {
                in_app = line == "[package.metadata.app]";
            } else if in_app {
                if let Some(rest) = line.strip_prefix("name").map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
                    let name = rest.trim().trim_matches('"').trim();
                    assert!(!name.is_empty() && !name.contains('"'), "[package.metadata.app] name must be plain text");
                    return name.to_string();
                }
            }
        }
        panic!("Cargo.toml needs [package.metadata.app] name = \"…\" (the app's display name)");
    })
}

fn main() {
    println!("cargo:rerun-if-changed=FluxIsland.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=cpp");
    println!("cargo:rerun-if-changed=qml");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    println!("cargo:rustc-env=FLUX_APP_NAME={}", app_name());

    // 1. Build & cache Qt 6 C++ QML bridge (`flux_qt_bridge.dll` + `libflux_qt_bridge.dll.a`)
    build_qt_bridge(&manifest_dir, &out_dir, &version);

    // 2. Build PE/COFF resource object (`resources.o`)
    let mut resources: Vec<(u16, u16, Vec<u8>)> = Vec::new();

    let ico_path = manifest_dir.join("FluxIsland.ico");
    if let Ok(ico) = fs::read(&ico_path) {
        if ico.len() >= 6 && u16::from_le_bytes([ico[2], ico[3]]) == 1 {
            let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
            if ico.len() >= 6 + count * 16 {
                let mut grp = Vec::with_capacity(6 + count * 14);
                grp.extend_from_slice(&ico[0..6]);
                for i in 0..count {
                    let base = 6 + i * 16;
                    let size = u32::from_le_bytes([
                        ico[base + 8],
                        ico[base + 9],
                        ico[base + 10],
                        ico[base + 11],
                    ]) as usize;
                    let off = u32::from_le_bytes([
                        ico[base + 12],
                        ico[base + 13],
                        ico[base + 14],
                        ico[base + 15],
                    ]) as usize;
                    if off + size <= ico.len() {
                        let icon_id = (i + 1) as u16;
                        grp.extend_from_slice(&ico[base..base + 12]);
                        grp.extend_from_slice(&icon_id.to_le_bytes());
                        resources.push((3, icon_id, ico[off..off + size].to_vec()));
                    }
                }
                resources.push((14, 1, grp));
            }
        }
    }

    resources.push((16, 1, build_version_info(&version)));

    let manifest = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
    </asmv3:windowsSettings>
  </asmv3:application>
</assembly>"#;
    resources.push((24, 1, manifest.to_vec()));

    resources.sort_by_key(|r| (r.0, r.1));

    let obj_bytes = build_coff_rsrc(&resources);
    let obj_path = out_dir.join("resources.o");
    fs::write(&obj_path, obj_bytes).expect("write resources.o");
    println!("cargo:rustc-link-arg={}", obj_path.display());
}

fn collect_files_sorted(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_files_sorted(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

fn fnv1a_update(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// "6.12.1" → [6, 12, 1], so 6.12 sorts above 6.9 (a plain string sort gets that backwards).
fn version_key(name: &str) -> Vec<u32> {
    name.split('.')
        .map(|part| {
            part.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .unwrap_or(0)
        })
        .collect()
}

/// Qt 6 (mingw_64) and its MinGW toolchain: QT_DIR / MINGW_BIN win; otherwise the newest Qt 6 under
/// %USERPROFILE%\Qt or C:\Qt (where the Qt online installer puts it), and the MinGW in its Tools.
fn find_qt_and_mingw() -> (PathBuf, PathBuf) {
    let mut qt_candidates = Vec::new();
    if let Ok(q) = env::var("QT_DIR") {
        qt_candidates.push(PathBuf::from(q));
    }
    let mut roots = Vec::new();
    if let Ok(home) = env::var("USERPROFILE") {
        roots.push(PathBuf::from(&home).join("Qt"));
    }
    roots.push(PathBuf::from(r"C:\Qt"));
    for root in &roots {
        if let Ok(rd) = fs::read_dir(root) {
            let mut dirs: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|s| s.starts_with("6."))
                        .unwrap_or(false)
                })
                .collect();
            dirs.sort_by_key(|d| {
                std::cmp::Reverse(version_key(
                    d.file_name().and_then(|n| n.to_str()).unwrap_or(""),
                ))
            });
            for d in dirs {
                qt_candidates.push(d.join("mingw_64"));
            }
        }
    }

    let qt_dir = qt_candidates
        .into_iter()
        .find(|p| p.join("include").is_dir())
        .unwrap_or_else(|| {
            panic!(
                "Qt 6 (mingw_64) not found under %USERPROFILE%\\Qt or C:\\Qt. \
                 Install it with the Qt online installer, or set QT_DIR."
            )
        });

    let mut mingw_candidates = Vec::new();
    if let Ok(m) = env::var("MINGW_BIN") {
        mingw_candidates.push(PathBuf::from(m));
    }
    if let Some(qt_root) = qt_dir.parent().and_then(|p| p.parent()) {
        let tools = qt_root.join("Tools");
        mingw_candidates.push(tools.join("mingw1510_64").join("bin"));
        if let Ok(rd) = fs::read_dir(&tools) {
            let mut mdirs: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|s| s.starts_with("mingw") && s.ends_with("_64"))
                        .unwrap_or(false)
                })
                .collect();
            mdirs.sort();
            mdirs.reverse();
            for d in mdirs {
                mingw_candidates.push(d.join("bin"));
            }
        }
    }

    let mingw_bin = mingw_candidates
        .into_iter()
        .find(|p| p.join("g++.exe").exists() || p.is_dir())
        .unwrap_or_else(|| {
            panic!(
                "MinGW-w64 not found in Qt\\Tools (mingw*_64). \
                 Install it with the Qt online installer, or set MINGW_BIN."
            )
        });

    (qt_dir, mingw_bin)
}

fn find_qt_tool(qt_dir: &Path, name: &str) -> PathBuf {
    let libexec = qt_dir.join("libexec").join(name);
    if libexec.exists() {
        return libexec;
    }
    let bin = qt_dir.join("bin").join(name);
    if bin.exists() {
        return bin;
    }
    // Fallback to libexec in Qt 6 on Windows when sandbox blocks .exists() check before spawn
    libexec
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn build_qt_bridge(manifest_dir: &Path, out_dir: &Path, version: &str) {
    let qml_root = manifest_dir.join("qml");
    let mut qml_files = Vec::new();
    collect_files_sorted(&qml_root, &mut qml_files);
    for f in &qml_files {
        println!("cargo:rerun-if-changed={}", f.display());
    }

    // every file in cpp/ is part of the bridge (the .cpp files are compiled, the headers included);
    // moc runs on qt_bridge.h, the one header with Q_OBJECT classes
    let cpp_root = manifest_dir.join("cpp");
    let mut cpp_files = Vec::new();
    collect_files_sorted(&cpp_root, &mut cpp_files);
    for f in &cpp_files {
        println!("cargo:rerun-if-changed={}", f.display());
    }
    let cpp_sources: Vec<&PathBuf> = cpp_files
        .iter()
        .filter(|f| f.extension().and_then(|e| e.to_str()) == Some("cpp"))
        .collect();
    let hdr_path = cpp_root.join("qt_bridge.h");
    let ico_path = manifest_dir.join("FluxIsland.ico");

    let mut hash = 0xcbf29ce484222325u64;
    // the version and name are compiled in (FLUX_APP_VERSION, FLUX_APP_NAME): a change must not reuse a cached bridge
    hash = fnv1a_update(hash, version.as_bytes());
    hash = fnv1a_update(hash, app_name().as_bytes());
    for f in &cpp_files {
        let name = f.strip_prefix(&cpp_root).unwrap_or(f).to_string_lossy().replace('\\', "/");
        hash = fnv1a_update(hash, name.as_bytes());
        hash = fnv1a_update(hash, &fs::read(f).expect("read a file in cpp/"));
    }
    if let Ok(ico) = fs::read(&ico_path) {
        hash = fnv1a_update(hash, &ico);
    }
    for f in &qml_files {
        let rel = f
            .strip_prefix(manifest_dir)
            .unwrap_or(f)
            .to_string_lossy()
            .replace('\\', "/");
        hash = fnv1a_update(hash, rel.as_bytes());
        if let Ok(bytes) = fs::read(f) {
            hash = fnv1a_update(hash, &bytes);
        }
    }

    let build_parent = out_dir
        .ancestors()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some("build"))
        .and_then(|b| b.parent());
    let profile_dir = build_parent
        .map(PathBuf::from)
        .unwrap_or_else(|| out_dir.to_path_buf());
    let target_root = profile_dir
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| profile_dir.clone());
    // The exe and the bridge carry the same build id: qt.rs refuses a bridge from another build
    // (an update that replaced only the exe, a stale exe next to a fresh target\release) with a
    // message, where a missing export used to end the app without a word.
    let bridge_id = format!("{:016x}", hash);
    println!("cargo:rustc-env=FLUX_BRIDGE_ID={}", bridge_id);
    let cache_dir = target_root.join("qt_cache").join(&bridge_id);
    let dll_path = cache_dir.join("flux_qt_bridge.dll");
    let implib_path = cache_dir.join("libflux_qt_bridge.dll.a");

    if !dll_path.is_file() || !implib_path.is_file() {
        fs::create_dir_all(&cache_dir).expect("create qt_cache dir");
        let (qt_dir, mingw_bin) = find_qt_and_mingw();
        let moc_exe = find_qt_tool(&qt_dir, "moc.exe");
        let rcc_exe = find_qt_tool(&qt_dir, "rcc.exe");
        let gpp_exe = mingw_bin.join("g++.exe");

        let cur_path = env::var("PATH").unwrap_or_default();
        let tool_path = format!(
            "{};{};{}",
            qt_dir.join("bin").display(),
            mingw_bin.display(),
            cur_path
        );

        // Generate resources.qrc
        let mut qrc = String::from("<RCC>\n  <qresource prefix=\"/\">\n");
        if ico_path.is_file() {
            let p = ico_path.to_string_lossy().replace('\\', "/");
            qrc.push_str(&format!(
                "    <file alias=\"FluxIsland.ico\">{}</file>\n",
                xml_escape(&p)
            ));
        }
        for f in &qml_files {
            let alias = f
                .strip_prefix(manifest_dir)
                .unwrap_or(f)
                .to_string_lossy()
                .replace('\\', "/");
            let full = f.to_string_lossy().replace('\\', "/");
            qrc.push_str(&format!(
                "    <file alias=\"{}\">{}</file>\n",
                xml_escape(&alias),
                xml_escape(&full)
            ));
        }
        qrc.push_str("  </qresource>\n</RCC>\n");
        let qrc_path = cache_dir.join("resources.qrc");
        fs::write(&qrc_path, qrc).expect("write resources.qrc");

        let moc_cpp = cache_dir.join("moc_qt_bridge.cpp");
        let st_moc = Command::new(&moc_exe)
            .env("PATH", &tool_path)
            .arg(&hdr_path)
            .arg("-o")
            .arg(&moc_cpp)
            .status()
            .unwrap_or_else(|e| panic!("failed to run moc ({}): {}", moc_exe.display(), e));
        assert!(st_moc.success(), "Qt moc failed");

        let qrc_cpp = cache_dir.join("qrc_resources.cpp");
        let st_rcc = Command::new(&rcc_exe)
            .env("PATH", &tool_path)
            .arg("-name")
            .arg("resources")
            .arg(&qrc_path)
            .arg("-o")
            .arg(&qrc_cpp)
            .status()
            .unwrap_or_else(|e| panic!("failed to run rcc ({}): {}", rcc_exe.display(), e));
        assert!(st_rcc.success(), "Qt rcc failed");

        let inc = qt_dir.join("include");
        let lib = qt_dir.join("lib");
        let st_gpp = Command::new(&gpp_exe)
            .env("PATH", &tool_path)
            .args(["-shared", "-std=c++20", "-O2"])
            .arg(format!("-DFLUX_APP_VERSION=\"{}\"", version))
            .arg(format!("-DFLUX_APP_NAME=\"{}\"", app_name()))
            .arg(format!("-DFLUX_BRIDGE_ID=\"{}\"", bridge_id))
            .arg(format!("-I{}", manifest_dir.join("cpp").display()))
            .arg(format!("-I{}", inc.display()))
            .arg(format!("-I{}", inc.join("QtCore").display()))
            .arg(format!("-I{}", inc.join("QtGui").display()))
            .arg(format!("-I{}", inc.join("QtWidgets").display()))
            .arg(format!("-I{}", inc.join("QtQml").display()))
            .arg(format!("-I{}", inc.join("QtQuick").display()))
            .arg(format!("-I{}", inc.join("QtQuickControls2").display()))
            .arg(format!("-I{}", inc.join("QtNetwork").display()))
            .args(&cpp_sources)
            .arg(&moc_cpp)
            .arg(&qrc_cpp)
            .arg(format!("-L{}", lib.display()))
            .args([
                "-lQt6QuickControls2",
                "-lQt6Quick",
                "-lQt6Qml",
                "-lQt6Widgets",
                "-lQt6Gui",
                "-lQt6Core",
                "-ldwmapi",
                "-luser32",
                "-lgdi32",
                "-lshell32",
            ])
            .arg("-o")
            .arg(&dll_path)
            .arg(format!("-Wl,--out-implib,{}", implib_path.display()))
            .status()
            .unwrap_or_else(|e| panic!("failed to run g++ ({}): {}", gpp_exe.display(), e));
        assert!(st_gpp.success(), "g++ build of flux_qt_bridge.dll failed");
    }

    let dst_dll = profile_dir.join("flux_qt_bridge.dll");
    let _ = fs::copy(&dll_path, &dst_dll);
}

fn parse_ver_quad(v: &str) -> [u16; 4] {
    let mut out = [0u16; 4];
    for (i, part) in v.split('.').take(4).enumerate() {
        out[i] = part
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse()
            .unwrap_or(0);
    }
    out
}

fn align4(buf: &mut Vec<u8>) {
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

fn push_utf16z(buf: &mut Vec<u8>, s: &str) {
    for u in s.encode_utf16() {
        buf.extend_from_slice(&u.to_le_bytes());
    }
    buf.extend_from_slice(&0u16.to_le_bytes());
}

fn ver_node(key: &str, value: &[u8], is_text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    let w_val_len = if is_text {
        (value.len() / 2) as u16
    } else {
        value.len() as u16
    };
    out.extend_from_slice(&w_val_len.to_le_bytes());
    out.extend_from_slice(&(if is_text { 1u16 } else { 0u16 }).to_le_bytes());
    push_utf16z(&mut out, key);
    align4(&mut out);
    if !value.is_empty() {
        out.extend_from_slice(value);
        align4(&mut out);
    }
    for ch in children {
        align4(&mut out);
        out.extend_from_slice(ch);
    }
    let len = out.len() as u16;
    out[0..2].copy_from_slice(&len.to_le_bytes());
    out
}

fn ver_string(k: &str, v: &str) -> Vec<u8> {
    let mut val = Vec::new();
    push_utf16z(&mut val, v);
    ver_node(k, &val, true, &[])
}

fn build_version_info(ver: &str) -> Vec<u8> {
    let q = parse_ver_quad(ver);
    let ms = ((q[0] as u32) << 16) | (q[1] as u32);
    let ls = ((q[2] as u32) << 16) | (q[3] as u32);

    let mut ffi = Vec::with_capacity(52);
    ffi.extend_from_slice(&0xFEEF04BDu32.to_le_bytes());
    ffi.extend_from_slice(&0x00010000u32.to_le_bytes());
    ffi.extend_from_slice(&ms.to_le_bytes());
    ffi.extend_from_slice(&ls.to_le_bytes());
    ffi.extend_from_slice(&ms.to_le_bytes());
    ffi.extend_from_slice(&ls.to_le_bytes());
    ffi.extend_from_slice(&0x3Fu32.to_le_bytes());
    ffi.extend_from_slice(&0u32.to_le_bytes());
    ffi.extend_from_slice(&0x00040004u32.to_le_bytes());
    ffi.extend_from_slice(&0x00000001u32.to_le_bytes());
    ffi.extend_from_slice(&0u32.to_le_bytes());
    ffi.extend_from_slice(&0u32.to_le_bytes());
    ffi.extend_from_slice(&0u32.to_le_bytes());

    let file_ver_quad = format!("{}.{}.{}.{}", q[0], q[1], q[2], q[3]);
    let strings = vec![
        ver_string("CompanyName", app_name()),
        ver_string("FileDescription", app_name()),
        ver_string("FileVersion", &file_ver_quad),
        ver_string("InternalName", "FluxIsland.exe"),
        ver_string("OriginalFilename", "FluxIsland.exe"),
        ver_string("ProductName", app_name()),
        ver_string("ProductVersion", ver),
    ];
    let str_table = ver_node("040904B0", &[], true, &strings);
    let str_file_info = ver_node("StringFileInfo", &[], true, &[str_table]);

    let trans = [0x09u8, 0x04, 0xB0, 0x04];
    let var_entry = ver_node("Translation", &trans, false, &[]);
    let var_file_info = ver_node("VarFileInfo", &[], true, &[var_entry]);

    ver_node("VS_VERSION_INFO", &ffi, false, &[str_file_info, var_file_info])
}

fn push_dir_header(buf: &mut Vec<u8>, id_entries: u16) {
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&id_entries.to_le_bytes());
}

fn push_dir_entry(buf: &mut Vec<u8>, id: u16, offset: u32, is_subdir: bool) {
    buf.extend_from_slice(&(id as u32).to_le_bytes());
    let off = if is_subdir { offset | 0x8000_0000 } else { offset };
    buf.extend_from_slice(&off.to_le_bytes());
}

fn build_coff_rsrc(items: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut types: Vec<(u16, Vec<(u16, &[u8])>)> = Vec::new();
    for (ty, id, data) in items {
        if let Some(last) = types.last_mut().filter(|x| x.0 == *ty) {
            last.1.push((*id, data.as_slice()));
        } else {
            types.push((*ty, vec![(*id, data.as_slice())]));
        }
    }

    let num_types = types.len();
    let num_items = items.len();

    let l1_off = 0u32;
    let l2_start = 16 + (num_types as u32) * 8;
    let mut l2_offs = Vec::with_capacity(num_types);
    let mut cur = l2_start;
    for (_, list) in &types {
        l2_offs.push(cur);
        cur += 16 + (list.len() as u32) * 8;
    }
    let l3_start = cur;
    let data_entries_start = l3_start + (num_items as u32) * 24;
    let payloads_start = (data_entries_start + (num_items as u32) * 16 + 7) & !7;

    let mut rsrc = Vec::new();
    debug_assert_eq!(rsrc.len() as u32, l1_off);
    push_dir_header(&mut rsrc, num_types as u16);
    for (i, (ty, _)) in types.iter().enumerate() {
        push_dir_entry(&mut rsrc, *ty, l2_offs[i], true);
    }

    let mut item_idx = 0u32;
    for (_, list) in &types {
        push_dir_header(&mut rsrc, list.len() as u16);
        for (id, _) in list {
            let l3_off = l3_start + item_idx * 24;
            push_dir_entry(&mut rsrc, *id, l3_off, true);
            item_idx += 1;
        }
    }

    for idx in 0..(num_items as u32) {
        push_dir_header(&mut rsrc, 1);
        let de_off = data_entries_start + idx * 16;
        push_dir_entry(&mut rsrc, 0x0409, de_off, false);
    }

    let mut payload_offs = Vec::with_capacity(num_items);
    let mut p_cur = payloads_start;
    for (_, _, data) in items {
        payload_offs.push(p_cur);
        p_cur = (p_cur + data.len() as u32 + 7) & !7;
    }

    let mut reloc_offsets = Vec::with_capacity(num_items);
    for (idx, (_, _, data)) in items.iter().enumerate() {
        reloc_offsets.push(rsrc.len() as u32);
        rsrc.extend_from_slice(&payload_offs[idx].to_le_bytes());
        rsrc.extend_from_slice(&(data.len() as u32).to_le_bytes());
        rsrc.extend_from_slice(&0u32.to_le_bytes());
        rsrc.extend_from_slice(&0u32.to_le_bytes());
    }

    while (rsrc.len() as u32) < payloads_start {
        rsrc.push(0);
    }
    for (idx, (_, _, data)) in items.iter().enumerate() {
        debug_assert_eq!(rsrc.len() as u32, payload_offs[idx]);
        rsrc.extend_from_slice(data);
        while rsrc.len() % 8 != 0 {
            rsrc.push(0);
        }
    }

    let raw_ptr = 60u32;
    let raw_size = rsrc.len() as u32;
    let reloc_ptr = raw_ptr + raw_size;
    let num_relocs = reloc_offsets.len() as u16;
    let sym_ptr = reloc_ptr + (num_relocs as u32) * 10;

    let mut obj = Vec::with_capacity(sym_ptr as usize + 22);
    obj.extend_from_slice(&0x8664u16.to_le_bytes());
    obj.extend_from_slice(&1u16.to_le_bytes());
    obj.extend_from_slice(&0u32.to_le_bytes());
    obj.extend_from_slice(&sym_ptr.to_le_bytes());
    obj.extend_from_slice(&1u32.to_le_bytes());
    obj.extend_from_slice(&0u16.to_le_bytes());
    obj.extend_from_slice(&0u16.to_le_bytes());

    obj.extend_from_slice(b".rsrc\0\0\0");
    obj.extend_from_slice(&0u32.to_le_bytes());
    obj.extend_from_slice(&0u32.to_le_bytes());
    obj.extend_from_slice(&raw_size.to_le_bytes());
    obj.extend_from_slice(&raw_ptr.to_le_bytes());
    obj.extend_from_slice(&reloc_ptr.to_le_bytes());
    obj.extend_from_slice(&0u32.to_le_bytes());
    obj.extend_from_slice(&num_relocs.to_le_bytes());
    obj.extend_from_slice(&0u16.to_le_bytes());
    obj.extend_from_slice(&0x4000_0040u32.to_le_bytes());

    obj.extend_from_slice(&rsrc);

    for off in reloc_offsets {
        obj.extend_from_slice(&off.to_le_bytes());
        obj.extend_from_slice(&0u32.to_le_bytes());
        obj.extend_from_slice(&3u16.to_le_bytes());
    }

    obj.extend_from_slice(b".rsrc\0\0\0");
    obj.extend_from_slice(&0u32.to_le_bytes());
    obj.extend_from_slice(&1i16.to_le_bytes());
    obj.extend_from_slice(&0u16.to_le_bytes());
    obj.push(3);
    obj.push(0);

    obj.extend_from_slice(&4u32.to_le_bytes());
    obj
}
