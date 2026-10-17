//! Read-only utilities for resolving and inspecting a League game directory.

use crate::config::Config;
use crate::error::{AppError, AppResult};
use fs_err as fs;
use std::path::{Path, PathBuf};

/// A resolved League game directory that contains `DATA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameDir(PathBuf);

impl GameDir {
    /// Resolves the game directory from the configured League path.
    /// Fails if the path is missing or does not contain a game directory.
    pub fn resolve(config: &Config) -> AppResult<Self> {
        let league_path = config.league_path.as_deref().ok_or_else(|| {
            AppError::ValidationFailed("League path is not configured".to_string())
        })?;

        Self::resolve_path(league_path)
    }

    /// Resolves an install root, a macOS app bundle or a `Game` directory.
    /// Fails if the path does not contain a game directory.
    pub fn resolve_path(league_path: &Path) -> AppResult<Self> {
        for game_dir in [
            league_path.join("Game"),
            league_path.join("Contents").join("LoL").join("Game"),
        ] {
            if game_dir.is_dir() {
                return Ok(Self(game_dir));
            }
        }

        if league_path.join("DATA").is_dir() {
            return Ok(Self(league_path.to_path_buf()));
        }

        Err(AppError::ValidationFailed(format!(
            "League path does not contain a Game directory or DATA directory: {}",
            league_path.display()
        )))
    }

    /// Returns whether the directory contains a Windows executable or a macOS game bundle.
    pub fn has_executable(&self) -> bool {
        self.0.join("League of Legends.exe").is_file()
            || self.0.join("LeagueofLegends.app").is_dir()
            || self.0.join("League of Legends.app").is_dir()
    }

    /// Treat an already-resolved path as a game directory.
    pub fn from_path(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// The directory itself.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Take ownership of the underlying path.
    pub fn into_path(self) -> PathBuf {
        self.0
    }

    /// The League client's `Plugins` directory, a sibling of this one in the install root.
    ///
    /// Not checked for existence. A game directory with no parent answers `Plugins` under itself.
    pub fn lcu_plugins_dir(&self) -> PathBuf {
        self.0.parent().unwrap_or(&self.0).join("Plugins")
    }

    /// Enumerate every `.wad` / `.wad.client` filename under `DATA`.
    ///
    /// Returns lowercased, deduplicated filenames (not paths) sorted alphabetically.
    /// The WAD filename space is effectively flat from the overlay's perspective —
    /// `OverlayBuilder::with_blocked_wads` matches by filename only — so we discard
    /// the directory part.
    pub fn wads(&self) -> AppResult<Vec<String>> {
        let data_dir = self.0.join("DATA");
        if !data_dir.exists() {
            return Err(AppError::ValidationFailed(format!(
                "Game DATA directory does not exist: {}",
                data_dir.display()
            )));
        }

        let mut out: Vec<String> = Vec::new();
        let mut stack: Vec<PathBuf> = vec![data_dir];
        while let Some(dir) = stack.pop() {
            let read = match fs::read_dir(&dir) {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!("Failed to read {}: {}", dir.display(), e);
                    continue;
                }
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let lower = name.to_ascii_lowercase();
                if lower.ends_with(".wad") || lower.ends_with(".wad.client") {
                    out.push(lower);
                }
            }
        }

        out.sort();
        out.dedup();
        Ok(out)
    }

    /// Read champion internal names (WAD stems, e.g. `"Aatrox"`, `"MonkeyKing"`)
    /// from `DATA/FINAL/Champions`. Returns an empty list (logged at debug) when
    /// the directory can't be read — the resulting roster then matches no
    /// champion and the coarse WAD footprint still applies.
    pub fn champion_names(&self) -> Vec<String> {
        let champ_dir = self.0.join("DATA").join("FINAL").join("Champions");
        let entries = match fs::read_dir(&champ_dir) {
            Ok(entries) => entries,
            Err(e) => {
                tracing::debug!(
                    "Champion roster unavailable at {}: {}",
                    champ_dir.display(),
                    e
                );
                return Vec::new();
            }
        };
        entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.to_ascii_lowercase()
                    .ends_with(".wad.client")
                    .then(|| name.split('.').next().unwrap_or(name.as_str()).to_string())
            })
            .collect()
    }

    /// Each archive in `DATA/FINAL/Maps/Shipping`, by file name, and none where it is absent.
    ///
    /// # Errors
    ///
    /// Fails when the directory exists and cannot be listed.
    pub fn map_archives(&self) -> AppResult<Vec<(String, PathBuf)>> {
        archives_in(
            &self
                .0
                .join("DATA")
                .join("FINAL")
                .join("Maps")
                .join("Shipping"),
        )
    }

    /// Each unlocalized archive in `DATA/FINAL/Champions`, by file name, and none where it is absent.
    ///
    /// `Ahri.wad.client` is one, and `Ahri.en_US.wad.client` is not.
    ///
    /// # Errors
    ///
    /// Fails when the directory exists and cannot be listed.
    pub fn champion_archives(&self) -> AppResult<Vec<(String, PathBuf)>> {
        let mut archives = archives_in(&self.0.join("DATA").join("FINAL").join("Champions"))?;
        archives.retain(|(name, _)| !archive_stem(name).contains('.'));
        Ok(archives)
    }

    /// The League client's configured locale, e.g. `"en_us"`.
    pub fn locale(&self) -> Option<String> {
        super::locale::detect_league_locale(self)
    }

    /// Locales with a `Global.{locale}.wad.client`, lowercased and sorted.
    pub fn installed_locales(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.localized_dir()) else {
            return Vec::new();
        };

        let mut locales: Vec<String> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_str()?.to_ascii_lowercase();
                let locale = name
                    .strip_prefix("global.")?
                    .strip_suffix(".wad.client")?
                    .to_string();
                if locale.is_empty() || locale.contains('.') {
                    return None;
                }
                Some(locale)
            })
            .collect();
        locales.sort();
        locales.dedup();
        locales
    }

    /// `Global.{locale}.wad.client`, matched case-insensitively.
    pub fn localized_global_wad(&self, locale: &str) -> Option<PathBuf> {
        let wanted = format!("global.{}.wad.client", locale.to_lowercase());
        fs::read_dir(self.localized_dir()).ok()?.find_map(|entry| {
            let entry = entry.ok()?;
            if entry.file_name().to_str()?.eq_ignore_ascii_case(&wanted) {
                Some(entry.path())
            } else {
                None
            }
        })
    }

    /// The directory holding the game's localized WADs.
    fn localized_dir(&self) -> PathBuf {
        self.0.join("DATA").join("FINAL").join("Localized")
    }
}

const ARCHIVE_SUFFIX: &str = ".wad.client";

/// Each archive directly in `dir`, by file name and sorted, and none where `dir` is absent.
fn archives_in(dir: &Path) -> AppResult<Vec<(String, PathBuf)>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };

    let mut archives = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.to_ascii_lowercase().ends_with(ARCHIVE_SUFFIX) && path.is_file() {
            archives.push((name.to_owned(), path));
        }
    }
    archives.sort();
    Ok(archives)
}

/// `name` without its archive suffix, in any case, and `name` whole where it has none.
pub fn archive_stem(name: &str) -> &str {
    let split = name.len().saturating_sub(ARCHIVE_SUFFIX.len());
    match name.get(split..) {
        Some(suffix) if suffix.eq_ignore_ascii_case(ARCHIVE_SUFFIX) => &name[..split],
        _ => name,
    }
}

#[cfg(test)]
mod tests;
