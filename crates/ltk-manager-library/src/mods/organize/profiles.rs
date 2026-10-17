use crate::mods::StorageLayout as _;
use chrono::Utc;
use fs_err as fs;
use ltk_manager_base::config::Config;
use ltk_manager_base::error::{AppError, AppResult};
use std::collections::HashMap;
use uuid::Uuid;

use crate::mods::ModLibrary;
use crate::mods::index::{get_active_profile, get_profile_by_id, resolve_profile_dirs};
use crate::mods::types::{
    LeagueFontSettings, MAX_FONT_SIZE_PERCENT, MIN_FONT_SIZE_PERCENT, Profile, ProfileSlug,
    SkinRemap, default_league_font_size_percent,
};

impl ModLibrary {
    /// Create a new profile.
    pub fn create_profile(&self, config: &Config, name: String) -> AppResult<Profile> {
        self.mutate_index(config, |storage_dir, index| {
            let name = name.trim().to_string();
            if name.is_empty() {
                return Err(AppError::Other("Profile name cannot be empty".to_string()));
            }

            if index.profiles.iter().any(|p| p.name == name) {
                return Err(AppError::Other(format!(
                    "Profile '{}' already exists",
                    name
                )));
            }

            let slug = ProfileSlug::from_name(&name).ok_or_else(|| {
                AppError::Other(
                    "Profile name must contain at least one alphanumeric character".to_string(),
                )
            })?;
            if !slug.is_unique_in(index, None) {
                return Err(AppError::Other(format!(
                    "Profile '{}' already exists",
                    name
                )));
            }

            let mod_order: Vec<String> = index.mods.iter().map(|m| m.id.clone()).collect();

            let profile = Profile {
                id: Uuid::new_v4().to_string(),
                name,
                slug,
                enabled_mods: Vec::new(),
                mod_order,
                layer_states: HashMap::new(),
                created_at: Utc::now(),
                last_used: Utc::now(),
                font_settings: LeagueFontSettings::default(),
                skin_remaps: Vec::new(),
            };

            let (overlay_dir, cache_dir) = resolve_profile_dirs(storage_dir, &profile.slug);
            fs::create_dir_all(&overlay_dir)?;
            fs::create_dir_all(&cache_dir)?;

            index.profiles.push(profile.clone());

            tracing::info!("Created profile: {} (id={})", profile.name, profile.id);
            Ok(profile)
        })
    }

    /// Delete a profile by ID.
    pub fn delete_profile(&self, config: &Config, profile_id: String) -> AppResult<()> {
        self.mutate_index(config, |storage_dir, index| {
            let profile = get_profile_by_id(index, &profile_id)?;

            if profile.name == "Default" {
                return Err(AppError::Other("Cannot delete Default profile".to_string()));
            }

            if profile_id == index.active_profile_id {
                return Err(AppError::Other(
                    "Cannot delete active profile. Switch to another profile first.".to_string(),
                ));
            }

            let profile_slug = profile.slug.clone();
            index.profiles.retain(|p| p.id != profile_id);

            let profile_dir = storage_dir.profile_dir(profile_slug.as_str());
            if profile_dir.exists() {
                fs::remove_dir_all(&profile_dir)?;
                tracing::info!("Deleted profile directory: {}", profile_dir.display());
            }

            tracing::info!("Deleted profile: {}", profile_id);
            Ok(())
        })
    }

    /// Switch to a different profile.
    pub fn switch_profile(&self, config: &Config, profile_id: String) -> AppResult<Profile> {
        self.mutate_index(config, |_storage_dir, index| {
            get_profile_by_id(index, &profile_id)?;
            index.active_profile_id = profile_id.clone();

            let profile = index
                .profiles
                .iter_mut()
                .find(|p| p.id == profile_id)
                .ok_or_else(|| AppError::Other("Profile not found after validation".to_string()))?;

            profile.last_used = Utc::now();
            let result = profile.clone();

            tracing::info!("Switched to profile: {} (id={})", result.name, result.id);
            Ok(result)
        })
    }

    /// Get all profiles.
    pub fn get_profiles(&self, config: &Config) -> AppResult<Vec<Profile>> {
        self.with_index(config, |_storage_dir, index| Ok(index.profiles.clone()))
    }

    /// Rename a profile.
    pub fn rename_profile(
        &self,
        config: &Config,
        profile_id: String,
        new_name: String,
    ) -> AppResult<Profile> {
        self.mutate_index(config, |storage_dir, index| {
            let new_name = new_name.trim().to_string();
            if new_name.is_empty() {
                return Err(AppError::Other("Profile name cannot be empty".to_string()));
            }

            let new_slug = ProfileSlug::from_name(&new_name).ok_or_else(|| {
                AppError::Other(
                    "Profile name must contain at least one alphanumeric character".to_string(),
                )
            })?;

            if index
                .profiles
                .iter()
                .any(|p| p.id != profile_id && p.name == new_name)
            {
                return Err(AppError::Other(format!(
                    "Profile '{}' already exists",
                    new_name
                )));
            }

            if !new_slug.is_unique_in(index, Some(&profile_id)) {
                return Err(AppError::Other(format!(
                    "Profile directory name '{}' conflicts with another profile",
                    new_slug
                )));
            }

            let profile = index
                .profiles
                .iter_mut()
                .find(|p| p.id == profile_id)
                .ok_or_else(|| AppError::Other("Profile not found".to_string()))?;

            if profile.name == "Default" {
                return Err(AppError::Other("Cannot rename Default profile".to_string()));
            }

            // Rename directory on disk if slug changed — done before index update
            // so that if rename fails, the closure returns Err and the index is NOT saved.
            if profile.slug != new_slug {
                let old_dir = storage_dir.profile_dir(profile.slug.as_str());
                let new_dir = storage_dir.profile_dir(new_slug.as_str());
                if old_dir.exists() {
                    fs::rename(&old_dir, &new_dir)?;
                    tracing::info!(
                        "Renamed profile dir: {} -> {}",
                        old_dir.display(),
                        new_dir.display()
                    );
                }
            }

            profile.name = new_name;
            profile.slug = new_slug;
            let result = profile.clone();

            tracing::info!("Renamed profile {} to: {}", profile_id, result.name);
            Ok(result)
        })
    }

    /// Get the active profile.
    pub fn get_active_profile_info(&self, config: &Config) -> AppResult<Profile> {
        self.with_index(config, |_storage_dir, index| {
            let profile = get_active_profile(index)?;
            Ok(profile.clone())
        })
    }

    /// Read League font settings for the given profile ID, or active profile if None.
    pub fn get_league_font_settings(
        &self,
        config: &Config,
        profile_id: Option<String>,
    ) -> AppResult<LeagueFontSettings> {
        self.with_index(config, |_storage_dir, index| {
            let profile = match profile_id {
                Some(id) => get_profile_by_id(index, &id)?,
                None => get_active_profile(index)?,
            };

            Ok(profile.font_settings.clone())
        })
    }

    /// Update League font settings for the given profile ID, or active profile if None.
    pub fn set_league_font_settings(
        &self,
        config: &Config,
        profile_id: Option<String>,
        font_settings: LeagueFontSettings,
    ) -> AppResult<Profile> {
        let font_settings = normalize_league_font_settings(font_settings)?;

        self.mutate_index(config, |_storage_dir, index| {
            let target_id = profile_id.unwrap_or_else(|| index.active_profile_id.clone());
            let profile = index
                .profiles
                .iter_mut()
                .find(|p| p.id == target_id)
                .ok_or_else(|| AppError::Other("Profile not found".to_string()))?;

            profile.font_settings = font_settings;
            let result = profile.clone();

            tracing::info!("Updated font settings for profile: {}", result.name);
            Ok(result)
        })
    }

    /// Read skin remaps for the given profile ID, or active profile if None.
    pub fn get_skin_remaps(
        &self,
        config: &Config,
        profile_id: Option<String>,
    ) -> AppResult<Vec<SkinRemap>> {
        self.with_index(config, |_storage_dir, index| {
            let profile = match profile_id {
                Some(id) => get_profile_by_id(index, &id)?,
                None => get_active_profile(index)?,
            };

            Ok(profile.skin_remaps.clone())
        })
    }

    /// Add or replace a champion skin remap for the given profile ID, or active profile if None.
    pub fn set_skin_remap(
        &self,
        config: &Config,
        profile_id: Option<String>,
        remap: SkinRemap,
    ) -> AppResult<Profile> {
        let remap = normalize_skin_remap(remap)?;

        self.mutate_index(config, |_storage_dir, index| {
            let target_id = profile_id.unwrap_or_else(|| index.active_profile_id.clone());
            let profile = index
                .profiles
                .iter_mut()
                .find(|p| p.id == target_id)
                .ok_or_else(|| AppError::Other("Profile not found".to_string()))?;

            profile
                .skin_remaps
                .retain(|existing| existing.champion_id != remap.champion_id);
            profile.skin_remaps.push(remap);
            profile
                .skin_remaps
                .sort_by(|a, b| a.champion_name.cmp(&b.champion_name));

            let result = profile.clone();
            tracing::info!("Updated skin remaps for profile: {}", result.name);
            Ok(result)
        })
    }

    /// Remove a champion skin remap for the given profile ID, or active profile if None.
    pub fn remove_skin_remap(
        &self,
        config: &Config,
        profile_id: Option<String>,
        champion_id: String,
    ) -> AppResult<Profile> {
        let champion_id = normalize_champion_id(&champion_id)?;

        self.mutate_index(config, |_storage_dir, index| {
            let target_id = profile_id.unwrap_or_else(|| index.active_profile_id.clone());
            let profile = index
                .profiles
                .iter_mut()
                .find(|p| p.id == target_id)
                .ok_or_else(|| AppError::Other("Profile not found".to_string()))?;

            profile
                .skin_remaps
                .retain(|remap| remap.champion_id != champion_id);

            let result = profile.clone();
            tracing::info!(
                "Removed skin remap for champion {} in profile: {}",
                champion_id,
                result.name
            );
            Ok(result)
        })
    }
}

/// Normalizes and validates a skin remap before storing in profile.
pub fn normalize_skin_remap(remap: SkinRemap) -> AppResult<SkinRemap> {
    if remap.target_skin_number == 0 {
        return Err(AppError::Other(
            "Target skin must be a non-default skin slot".to_string(),
        ));
    }

    let champion_id = normalize_champion_id(&remap.champion_id)?;
    let champion_name = remap.champion_name.trim().to_string();
    if champion_name.is_empty() {
        return Err(AppError::Other("Champion name cannot be empty".to_string()));
    }

    let target_skin_name = remap.target_skin_name.and_then(|name| {
        let name = name.trim().to_string();
        (!name.is_empty()).then_some(name)
    });
    let target_chroma_name = remap.target_chroma_name.and_then(|name| {
        let name = name.trim().to_string();
        (!name.is_empty()).then_some(name)
    });

    Ok(SkinRemap {
        champion_id,
        champion_name,
        target_skin_number: remap.target_skin_number,
        target_skin_name,
        target_chroma_id: remap.target_chroma_id,
        target_chroma_name,
    })
}

/// Normalizes a champion ID to lowercase and checks it is non-empty.
pub fn normalize_champion_id(champion_id: &str) -> AppResult<String> {
    let champion_id = champion_id.trim().to_ascii_lowercase();
    if champion_id.is_empty() {
        return Err(AppError::Other("Champion id cannot be empty".to_string()));
    }
    Ok(champion_id)
}

/// Normalizes and validates font settings before storing in profile.
pub fn normalize_league_font_settings(
    mut font_settings: LeagueFontSettings,
) -> AppResult<LeagueFontSettings> {
    if !font_settings.enabled {
        font_settings.single_font = None;
        font_settings.size_percent = default_league_font_size_percent();
    } else if font_settings.single_font.is_none() {
        return Err(AppError::Other(
            "League font customization is enabled but no font is selected".to_string(),
        ));
    } else if !(MIN_FONT_SIZE_PERCENT..=MAX_FONT_SIZE_PERCENT).contains(&font_settings.size_percent)
    {
        return Err(AppError::Other(format!(
            "League font size percentage must be between {MIN_FONT_SIZE_PERCENT}% and {MAX_FONT_SIZE_PERCENT}%"
        )));
    }

    Ok(font_settings)
}

#[cfg(test)]
mod tests;
