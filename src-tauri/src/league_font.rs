//! League font discovery and validation.

use fs_err as fs;
use ltk_manager_library::mods::{
    FontSelection, FontValidation, FontValidationIssue, FontValidationSeverity, SystemFont,
};
use std::collections::HashSet;
use std::path::Path;

/// Maximum font file size accepted for validation (30 MB).
const MAX_FONT_FILE_SIZE: u64 = 30 * 1024 * 1024;

/// Discovers system fonts installed on the host operating system.
pub fn discover_system_fonts() -> Vec<SystemFont> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();

    let mut result = Vec::new();
    let mut seen = HashSet::new();

    for face in db.faces() {
        if let fontdb::Source::File(path) = &face.source {
            let raw_family = face
                .families
                .first()
                .map(|(name, _)| name.clone())
                .unwrap_or_else(|| "Unknown".to_string());

            let mut family = raw_family.trim().to_string();
            let mut extra_style_parts = Vec::new();

            let suffixes = [
                "Semi Bold Italic",
                "SemiBoldItalic",
                "Extra Bold Italic",
                "ExtraBoldItalic",
                "Light Italic",
                "LightItalic",
                "Bold Italic",
                "BoldItalic",
                "Extra Light",
                "ExtraLight",
                "Extra Bold",
                "ExtraBold",
                "Semi Bold",
                "SemiBold",
                "Ultra Light",
                "UltraLight",
                "Ultra Bold",
                "UltraBold",
                "Demi Bold",
                "DemiBold",
                "Italic",
                "Italics",
                "Oblique",
                "Light",
                "Bold",
                "Medium",
                "Regular",
                "Thin",
                "Black",
                "Heavy",
                "Book",
            ];

            let mut changed = true;
            while changed {
                changed = false;
                let lower = family.to_lowercase();
                for suffix in &suffixes {
                    let suffix_lower = suffix.to_lowercase();
                    let pattern = format!(" {suffix_lower}");
                    if lower.ends_with(&pattern) {
                        family.truncate(family.len() - (suffix.len() + 1));
                        family = family.trim().to_string();
                        extra_style_parts.push(*suffix);
                        changed = true;
                        break;
                    }
                }
            }

            let mut style = format!("{:?}", face.style);
            for part in extra_style_parts.iter().rev() {
                if !style.to_lowercase().contains(&part.to_lowercase()) {
                    if style == "Normal" || style == "Regular" {
                        style = (*part).to_string();
                    } else {
                        style = format!("{style} {part}");
                    }
                }
            }

            let weight = face.weight.0;
            let face_index = face.index;

            let key = (family.clone(), style.clone(), weight, path.clone());
            if seen.contains(&key) {
                continue;
            }
            seen.insert(key);

            let full_name = if face.post_script_name.is_empty() {
                format!("{family} {style}")
            } else {
                face.post_script_name.clone()
            };

            let validation = validate_font_file(path, Some(face_index));

            result.push(SystemFont {
                family,
                full_name,
                style,
                weight,
                path: path.clone(),
                face_index: Some(face_index),
                is_valid: validation.is_valid,
                issues: validation.issues,
            });
        }
    }

    result.sort_by(|a, b| {
        b.is_valid
            .cmp(&a.is_valid)
            .then_with(|| a.family.cmp(&b.family))
            .then_with(|| a.style.cmp(&b.style))
    });

    result
}

/// Validates a font selection.
pub fn validate_league_font(selection: FontSelection) -> FontValidation {
    validate_font_file(&selection.path, selection.face_index)
}

/// Validates a font file path, parsing tables and glyph coverage.
pub fn validate_font_file(path: &Path, face_index: Option<u32>) -> FontValidation {
    let mut issues = Vec::new();

    if !path.exists() {
        issues.push(FontValidationIssue {
            severity: FontValidationSeverity::Error,
            message: "Font file path does not exist".to_string(),
        });
        return FontValidation {
            is_valid: false,
            issues,
        };
    }

    if !path.is_file() {
        issues.push(FontValidationIssue {
            severity: FontValidationSeverity::Error,
            message: "Font path is not a file".to_string(),
        });
        return FontValidation {
            is_valid: false,
            issues,
        };
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase());

    let is_collection = match ext.as_deref() {
        Some("ttf") | Some("otf") => false,
        Some("ttc") | Some("otc") => true,
        _ => {
            issues.push(FontValidationIssue {
                severity: FontValidationSeverity::Error,
                message: "Unsupported font file extension. Must be .ttf or .otf".to_string(),
            });
            return FontValidation {
                is_valid: false,
                issues,
            };
        }
    };

    if is_collection {
        issues.push(FontValidationIssue {
            severity: FontValidationSeverity::Error,
            message: "TTC/OTC font collections are not supported in this version".to_string(),
        });
        return FontValidation {
            is_valid: false,
            issues,
        };
    }

    let metadata = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            issues.push(FontValidationIssue {
                severity: FontValidationSeverity::Error,
                message: format!("Failed to read font file metadata: {e}"),
            });
            return FontValidation {
                is_valid: false,
                issues,
            };
        }
    };

    if metadata.len() > MAX_FONT_FILE_SIZE {
        issues.push(FontValidationIssue {
            severity: FontValidationSeverity::Error,
            message: "Font file size exceeds 30MB limit".to_string(),
        });
        return FontValidation {
            is_valid: false,
            issues,
        };
    }

    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            issues.push(FontValidationIssue {
                severity: FontValidationSeverity::Error,
                message: format!("Failed to read font file bytes: {e}"),
            });
            return FontValidation {
                is_valid: false,
                issues,
            };
        }
    };

    let idx = face_index.unwrap_or(0);
    let face = match ttf_parser::Face::parse(&bytes, idx) {
        Ok(f) => f,
        Err(e) => {
            issues.push(FontValidationIssue {
                severity: FontValidationSeverity::Error,
                message: format!("Failed to parse font file: {e}"),
            });
            return FontValidation {
                is_valid: false,
                issues,
            };
        }
    };

    let mut missing_latin = Vec::new();
    let latin_chars = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";
    for ch in latin_chars.chars() {
        if face.glyph_index(ch).is_none() {
            missing_latin.push(ch);
        }
    }

    if !missing_latin.is_empty() {
        let sample: String = missing_latin.iter().take(5).collect();
        issues.push(FontValidationIssue {
            severity: FontValidationSeverity::Error,
            message: format!(
                "Font is missing glyphs for required basic Latin characters (e.g. '{sample}')"
            ),
        });
    }

    let mut missing_korean = 0;
    let mut checked_korean = 0;
    let step = 11172 / 100;
    for i in 0..100 {
        let ch_val = 0xAC00 + i * step;
        if let Some(ch) = char::from_u32(ch_val) {
            checked_korean += 1;
            if face.glyph_index(ch).is_none() {
                missing_korean += 1;
            }
        }
    }

    let korean_missing_pct = if checked_korean > 0 {
        (missing_korean as f32 / checked_korean as f32) * 100.0
    } else {
        0.0
    };

    if korean_missing_pct > 20.0 {
        issues.push(FontValidationIssue {
            severity: FontValidationSeverity::Warning,
            message: "This font is missing Korean Hangul glyphs. In-game Korean text may render as blocks.".to_string(),
        });
    }

    let is_valid = !issues
        .iter()
        .any(|i| matches!(i.severity, FontValidationSeverity::Error));

    FontValidation { is_valid, issues }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ltk_manager_library::mods::Profile;

    #[test]
    fn validate_font_file_rejects_nonexistent_path() {
        let validation = validate_font_file(Path::new("/tmp/nonexistent-font.ttf"), None);
        assert!(!validation.is_valid);
        assert!(validation
            .issues
            .iter()
            .any(|i| i.message.contains("does not exist")));
    }

    #[test]
    fn validate_font_file_rejects_invalid_extension() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let validation = validate_font_file(tmp.path(), None);
        assert!(!validation.is_valid);
        assert!(validation
            .issues
            .iter()
            .any(|i| i.message.contains("Unsupported font file extension")));
    }

    #[test]
    fn profile_deserializes_with_default_font_settings() {
        let json = r#"{
            "id": "p1",
            "name": "Default",
            "slug": "default",
            "enabledMods": [],
            "modOrder": [],
            "layerStates": {},
            "createdAt": "2025-01-01T00:00:00Z",
            "lastUsed": "2025-01-01T00:00:00Z"
        }"#;

        let profile: Profile = serde_json::from_str(json).unwrap();
        assert!(!profile.font_settings.enabled);
        assert!(profile.font_settings.single_font.is_none());
        assert_eq!(profile.font_settings.size_percent, 100);
    }
}
