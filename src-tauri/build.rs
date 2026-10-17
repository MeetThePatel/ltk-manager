use fs_err as fs;
use sha2::{Digest, Sha256};
use tauri_build::{Attributes, DefaultPermissionRule, InlinedPlugin};

/// Each service of `src/services/table.rs` as its plugin name and command names.
macro_rules! services {
    ($($module:ident($name:literal) {
        $($command:ident),* $(,)?
        $(; debug: $($debug:ident),* $(,)?)?
    })*) => {
        [$((
            $name,
            &[$(stringify!($command),)* $($(stringify!($debug),)*)?] as &'static [&'static str],
        )),*]
    };
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(ltk_macos_process_patcher_bundled)");
    println!("cargo:rerun-if-changed=../tools/macos-process-patcher/ltk_macos_process_patcher.cpp");

    // Ensure the frontendDist path exists so tauri::generate_context!() doesn't
    // panic during `cargo package --verify` (which builds from an extracted tarball
    // where ../dist doesn't exist).
    let dist = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist");
    if !dist.exists() {
        fs::create_dir_all(&dist).unwrap();
        fs::write(dist.join("index.html"), "").unwrap();
    }

    build_macos_process_patcher();
    bake_patcher_checksums();

    /* A debug-only command is allowed in every build, because one the build does not
    register answers as unknown either way. */
    let mut attributes = Attributes::new();
    for (name, commands) in include!("src/services/table.rs") {
        attributes = attributes.plugin(
            name,
            InlinedPlugin::new()
                .commands(commands)
                .default_permission(DefaultPermissionRule::AllowAllCommands),
        );
    }
    tauri_build::try_build(attributes).expect("the Tauri build to succeed");
}

fn bake_patcher_checksums() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("ltk_patcher_host.exe");
    println!("cargo:rerun-if-changed={}", path.display());

    if let Ok(bytes) = fs::read(&path) {
        let digest = Sha256::digest(&bytes);
        let hash: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
        println!("cargo:rustc-env=LTK_BUNDLED_HOST_HASH={hash}");
    }
}

/// Compiles the bundled Mach-O process patcher daemon on macOS Apple Silicon.
fn build_macos_process_patcher() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }

    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("aarch64") {
        return;
    }

    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let source = manifest_dir.join("../tools/macos-process-patcher/ltk_macos_process_patcher.cpp");
    if !source.exists() {
        panic!(
            "macOS process patcher source not found at {}",
            source.display()
        );
    }

    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap())
        .join("ltk_macos_process_patcher");

    let mut cmd = std::process::Command::new("clang++");
    cmd.arg("-std=c++20")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-O2")
        .arg("-arch")
        .arg("arm64")
        .arg("-mmacosx-version-min=11.0")
        .arg("-o")
        .arg(&out)
        .arg(&source);

    match cmd.status() {
        Ok(status) if status.success() => {
            println!("cargo:rustc-cfg=ltk_macos_process_patcher_bundled");
        }
        Ok(status) => {
            panic!("Failed to build bundled macOS process patcher: clang++ exited with {status}");
        }
        Err(e) => {
            panic!("Failed to build bundled macOS process patcher: {e}");
        }
    }
}
