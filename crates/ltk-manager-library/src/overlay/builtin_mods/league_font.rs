//! In-game League font override built-in mod.

use super::{BuiltinMod, Context, Overrides};
use crate::mods::{DEFAULT_FONT_SIZE_PERCENT, FontSelection, LeagueFontSettings};
use fs_err as fs;
use ltk_manager_base::error::{AppError, AppResult};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

const SLUG: &str = "league-font";
const DISPLAY_NAME: &str = "League In-Game Font";

pub const FONT_WAD_NAMES: &[&str] = &["Bootstrap.windows.wad.client", "Bootstrap.wad.client"];

pub const FONT_HASH_SLOTS: &[&str] = &[
    "065d75937b643df6",
    "08c6a8c39375fc4f",
    "09d762cfed5714e6",
    "0cecb136ac3567a7",
    "0d24cf15f815cad5",
    "0e73af395498f65c",
    "1542fffe3fc16a27",
    "1cc0ca466c4c4e49",
    "3a6b43f848e3cd4f",
    "3f1d77cbeb531cb3",
    "413b6c1febaf3e44",
    "4f640ba0cd1f5719",
    "50051dc7856a99f6",
    "5821c10be01e1887",
    "5accaf033d0bae00",
    "6020520e05ccac5f",
    "64a3153c058bbaad",
    "715dd36ce6f16bb0",
    "7230d6bacb8c417e",
    "c2fa98cd6e8b86fd",
    "cc4f33959823a195",
    "dcc90acf26cf01fa",
    "e7b1d404020f720d",
    "e98fc2fbdf5cfc27",
];

pub(super) struct LeagueFontMod {
    selection: FontSelection,
    size_percent: u16,
}

impl LeagueFontMod {
    pub(super) fn of(settings: &LeagueFontSettings) -> Option<Self> {
        if !settings.enabled {
            return None;
        }

        let selection = settings.single_font.clone()?;
        Some(Self {
            selection,
            size_percent: settings.size_percent,
        })
    }
}

impl BuiltinMod for LeagueFontMod {
    fn slug(&self) -> &'static str {
        SLUG
    }

    fn display_name(&self) -> &'static str {
        DISPLAY_NAME
    }

    fn generate(&self, cx: &mut Context<'_>) -> AppResult<Overrides> {
        let font_bytes = if self.size_percent == DEFAULT_FONT_SIZE_PERCENT {
            fs::read(&self.selection.path)?
        } else {
            scale_font(&self.selection, self.size_percent, cx.cache_dir)?
        };

        let mut overrides = Overrides::default();
        for wad_name in FONT_WAD_NAMES {
            for slot in FONT_HASH_SLOTS {
                overrides.insert(wad_name, &format!("{slot}.bin"), font_bytes.clone());
            }
        }

        Ok(overrides)
    }
}

fn scale_font(
    selection: &FontSelection,
    size_percent: u16,
    cache_dir: &Path,
) -> AppResult<Vec<u8>> {
    fs::create_dir_all(cache_dir)?;

    let meta = fs::metadata(&selection.path)?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut hasher = Sha256::new();
    hasher.update(selection.path.to_string_lossy().as_bytes());
    hasher.update(selection.face_index.unwrap_or(0).to_le_bytes());
    hasher.update(size_percent.to_le_bytes());
    hasher.update(meta.len().to_le_bytes());
    hasher.update(mtime.to_le_bytes());
    let hash = format!("{:x}", hasher.finalize());

    let cache_file = cache_dir.join(format!("scaled_{hash}.bin"));
    if cache_file.exists()
        && let Ok(cached) = fs::read(&cache_file)
        && !cached.is_empty()
    {
        return Ok(cached);
    }

    let scaler = resolve_font_scaler_binary()?;
    let mut cmd = Command::new(&scaler);
    cmd.arg("--input")
        .arg(&selection.path)
        .arg("--output")
        .arg(&cache_file)
        .arg("--size-percent")
        .arg(size_percent.to_string());

    if let Some(face_index) = selection.face_index {
        cmd.arg("--face-index").arg(face_index.to_string());
    }

    let output = cmd.output().map_err(|e| {
        AppError::Other(format!(
            "Failed to execute font scaler '{}': {}",
            scaler.display(),
            e
        ))
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(AppError::Other(format!(
            "Font scaler failed for '{}' at {}%: {}",
            selection.full_name,
            size_percent,
            if detail.is_empty() {
                "process exited without an error message".to_string()
            } else {
                detail
            }
        )));
    }

    fs::read(&cache_file).map_err(|e| {
        AppError::Other(format!(
            "Font scaler did not produce readable output '{}': {}",
            cache_file.display(),
            e
        ))
    })
}

fn resolve_font_scaler_binary() -> AppResult<PathBuf> {
    let mut candidates = Vec::new();

    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("ltk-font-scaler"));
        candidates.push(dir.join("ltk-font-scaler.exe"));
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let binaries_dir = manifest_dir.join("../../src-tauri/binaries");
    if binaries_dir.is_dir()
        && let Ok(entries) = fs::read_dir(&binaries_dir)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str())
                && name.starts_with("ltk-font-scaler")
            {
                candidates.push(path);
            }
        }
    }

    candidates.push(
        manifest_dir
            .join("../../tools/font-scaler/dist")
            .join("ltk-font-scaler"),
    );
    candidates.push(
        manifest_dir
            .join("../../tools/font-scaler/dist")
            .join("ltk-font-scaler.exe"),
    );

    for candidate in &candidates {
        if candidate.is_file() {
            return Ok(candidate.clone());
        }
    }

    Err(AppError::Other(format!(
        "Font scaler binary not found. Run `python3 tools/font-scaler/build.py`. Checked:\n - {}",
        candidates
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n - ")
    )))
}
