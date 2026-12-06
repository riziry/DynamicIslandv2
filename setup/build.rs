// Builds the payload and the Windows resources into the setup exe.
//
// * Payload: the release zip named by DI_SETUP_PAYLOAD (build.ps1 `setup` passes
//   dist\DynamicIsland-v<version>.zip). Without it the setup builds with an empty payload and only
//   says so when run, so a plain `cargo build` here still works.
// * Version and name: the app's, read from ../Cargo.toml (`version`, and `[package.metadata.app] name`
//   for the name people see; DI_SETUP_VERSION overrides the version).
// * Resources (compiled with MinGW's windres): the app icon, a version resource, and a manifest that
//   asks for asInvoker. The install is per-user and never needs admin, and without the manifest
//   Windows' "installer detection" would demand elevation for any exe with "Setup" in its name.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let root = here.parent().expect("setup/ lives in the repository").to_path_buf();
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../Cargo.toml");
    println!("cargo:rerun-if-changed=../DynamicIsland.ico");
    println!("cargo:rerun-if-env-changed=DI_SETUP_PAYLOAD");
    println!("cargo:rerun-if-env-changed=DI_SETUP_VERSION");
    println!("cargo:rerun-if-env-changed=MINGW_BIN");

    // 1. payload
    let payload = out.join("payload.zip");
    match env::var("DI_SETUP_PAYLOAD") {
        Ok(p) if !p.trim().is_empty() => {
            println!("cargo:rerun-if-changed={}", p);
            fs::copy(&p, &payload).unwrap_or_else(|e| panic!("copy payload {}: {}", p, e));
        }
        _ => fs::write(&payload, b"").expect("write empty payload"),
    }

    // 2. version
    let version = env::var("DI_SETUP_VERSION")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| app_version(&root));
    println!("cargo:rustc-env=DI_SETUP_VERSION={}", version);
    let name = app_name(&root);
    println!("cargo:rustc-env=DI_SETUP_NAME={}", name);
    let mut nums: Vec<u32> = version
        .split('.')
        .map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0))
        .collect();
    nums.resize(4, 0);
    let (a, b, c, d) = (nums[0], nums[1], nums[2], nums[3]);

    // 3. resources
    let manifest = out.join("setup.manifest");
    fs::write(
        &manifest,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="DynamicIsland.Setup" version="{a}.{b}.{c}.{d}" processorArchitecture="amd64"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#
        ),
    )
    .expect("write manifest");

    let fwd = |p: &PathBuf| p.to_string_lossy().replace('\\', "/");
    let rc = out.join("setup.rc");
    fs::write(
        &rc,
        format!(
            r#"1 ICON "{ico}"
1 24 "{manifest}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},{d}
PRODUCTVERSION {a},{b},{c},{d}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "{name}"
      VALUE "FileDescription", "{name} Setup"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "DynamicIsland-Setup"
      VALUE "LegalCopyright", "Copyright (c) 2026 riziry. MIT License."
      VALUE "OriginalFilename", "DynamicIsland-Setup.exe"
      VALUE "ProductName", "{name}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
            ico = fwd(&root.join("DynamicIsland.ico")),
            manifest = fwd(&manifest),
        ),
    )
    .expect("write setup.rc");

    // windres runs MinGW's gcc as its preprocessor, so its folder has to be on PATH
    let mingw = env::var("MINGW_BIN").ok().map(PathBuf::from).filter(|p| p.join("windres.exe").is_file());
    let windres = mingw
        .as_ref()
        .map(|b| b.join("windres.exe"))
        .unwrap_or_else(|| PathBuf::from("windres"));
    let mut cmd = Command::new(&windres);
    if let Some(b) = &mingw {
        cmd.env("PATH", format!("{};{}", b.display(), env::var("PATH").unwrap_or_default()));
    }
    let res = out.join("setup_res.o");
    let status = cmd
        .args(["--input-format=rc", "--output-format=coff", "-i"])
        .arg(&rc)
        .arg("-o")
        .arg(&res)
        .status()
        .unwrap_or_else(|e| panic!("run {}: {} (set MINGW_BIN to MinGW's bin folder)", windres.display(), e));
    assert!(status.success(), "windres failed on {}", rc.display());
    println!("cargo:rustc-link-arg-bins={}", res.display());
}

/// `name = "…"` from the `[package.metadata.app]` table of the app's Cargo.toml: the name people see
fn app_name(root: &PathBuf) -> String {
    let toml = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    let mut in_app = false;
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            in_app = line == "[package.metadata.app]";
        } else if in_app {
            if let Some(rest) = line.strip_prefix("name").map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
                return rest.trim().trim_matches('"').trim().to_string();
            }
        }
    }
    panic!("../Cargo.toml needs [package.metadata.app] name = \"…\" (the app's display name)");
}

/// `version = "x.y.z"` from the [package] table of the app's Cargo.toml
fn app_version(root: &PathBuf) -> String {
    let toml = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    toml.lines()
        .map(str::trim)
        .find_map(|l| {
            let rest = l.strip_prefix("version")?.trim_start().strip_prefix('=')?.trim();
            Some(rest.trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "0.0.0".to_string())
}
