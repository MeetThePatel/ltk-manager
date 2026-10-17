//! Generates regular skin slot overrides for champions and companions.

use super::{BuiltinMod, Context, Overrides};
use crate::mods::SkinRemap;
use camino::{Utf8Path, Utf8PathBuf};
use fs_err as fs;
use ltk_hash::{BinHash, Hash as _};
use ltk_manager_base::error::{AppError, AppResult};
use ltk_meta::property::ValueMut;
use ltk_meta::{Bin, PropertyValueEnum};
use ltk_wad::WadHash;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const SLUG: &str = "skin-remaps";
const DISPLAY_NAME: &str = "Skin Remaps";

pub(super) struct SkinRemapMod {
    remaps: Vec<SkinRemap>,
}

impl SkinRemapMod {
    pub(super) fn of(remaps: &[SkinRemap]) -> Option<Self> {
        let active: Vec<SkinRemap> = remaps
            .iter()
            .filter(|r| {
                let target = r
                    .target_chroma_id
                    .map(|id| id % 1000)
                    .unwrap_or(r.target_skin_number);
                !r.champion_id.trim().is_empty() && target != 0
            })
            .cloned()
            .collect();

        if active.is_empty() {
            None
        } else {
            Some(Self { remaps: active })
        }
    }
}

impl BuiltinMod for SkinRemapMod {
    fn slug(&self) -> &'static str {
        SLUG
    }

    fn display_name(&self) -> &'static str {
        DISPLAY_NAME
    }

    fn generate(&self, cx: &mut Context<'_>) -> AppResult<Overrides> {
        let mut overrides = Overrides::default();

        for remap in &self.remaps {
            let champion = remap.champion_id.trim();
            if find_champion_wad_path(cx.game_dir.path(), champion).is_none() {
                tracing::warn!(
                    champion_id = champion,
                    "Skipping skin remap without an installed champion archive"
                );
                continue;
            }

            let target_skin = remap
                .target_chroma_id
                .map(|id| id % 1000)
                .unwrap_or(remap.target_skin_number);

            build_base_skin_overrides(cx.game_dir.path(), champion, target_skin, &mut overrides)?;
        }

        Ok(overrides)
    }
}

fn find_champion_wad_path(game_dir: &Path, champion_id: &str) -> Option<PathBuf> {
    let champions_dir = game_dir.join("DATA").join("FINAL").join("Champions");
    let target = format!("{}.wad.client", champion_id.to_ascii_lowercase());

    if let Ok(entries) = fs::read_dir(&champions_dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str()
                && name.to_ascii_lowercase() == target
            {
                return Some(entry.path());
            }
        }
    }

    let direct = champions_dir.join(format!("{champion_id}.wad.client"));
    direct.is_file().then_some(direct)
}

fn champion_wad_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("DATA").join("FINAL").join("Champions")
}

fn champion_locale_wad_paths(game_dir: &Path, champion_id: &str) -> AppResult<Vec<PathBuf>> {
    let dir = champion_wad_dir(game_dir);
    let prefix = format!("{}.", champion_id.to_ascii_lowercase());
    let primary = format!("{}.wad.client", champion_id.to_ascii_lowercase());
    let mut paths = Vec::new();

    let Ok(entries) = fs::read_dir(&dir) else {
        return Ok(paths);
    };

    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };

        let lower = file_name.to_ascii_lowercase();
        if lower.starts_with(&prefix) && lower.ends_with(".wad.client") && lower != primary {
            paths.push(path);
        }
    }

    paths.sort();
    Ok(paths)
}

fn wad_file_name(path: &Path) -> AppResult<String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.to_ascii_lowercase())
        .ok_or_else(|| AppError::Other(format!("Invalid WAD path: {}", path.display())))
}

fn skin_bin_path(champion_id: &str, skin_number: u32) -> Utf8PathBuf {
    Utf8PathBuf::from(format!(
        "data/characters/{}/skins/skin{skin_number}.bin",
        champion_id.to_ascii_lowercase()
    ))
}

pub(super) fn build_base_skin_overrides(
    game_dir: &Path,
    champion_id: &str,
    target_skin: u32,
    overrides: &mut Overrides,
) -> AppResult<()> {
    let primary_wad_path = find_champion_wad_path(game_dir, champion_id)
        .ok_or_else(|| AppError::Other(format!("Champion WAD for '{champion_id}' not found")))?;

    let file = fs::File::open(&primary_wad_path)?;
    let mut wad = ltk_wad::Wad::mount(file)?;

    let source_path = skin_bin_path(champion_id, target_skin);
    let source_bytes = read_wad_chunk_from_mounted(&mut wad, &source_path)?.ok_or_else(|| {
        AppError::Other(format!(
            "Could not find skin bin {} in {}",
            source_path,
            primary_wad_path.display()
        ))
    })?;

    let companion_ids =
        referenced_companion_skin_ids(&wad, champion_id, target_skin, &source_bytes);
    let rewrite = rewrite_skin_to_base(champion_id, target_skin, source_bytes)?;

    let primary_wad_name = wad_file_name(&primary_wad_path)?;
    overrides.insert(
        &primary_wad_name,
        skin_bin_path(champion_id, 0).as_str(),
        rewrite.bin_bytes,
    );

    let mut linked_chunks = rewrite.linked_chunks;

    for companion_id in companion_ids {
        let companion_source_path = skin_bin_path(&companion_id, target_skin);
        let Some(companion_source_bytes) =
            read_wad_chunk_from_mounted(&mut wad, &companion_source_path)?
        else {
            continue;
        };

        let companion_rewrite =
            rewrite_skin_to_base(&companion_id, target_skin, companion_source_bytes)?;

        overrides.insert(
            &primary_wad_name,
            skin_bin_path(&companion_id, 0).as_str(),
            companion_rewrite.bin_bytes,
        );
        linked_chunks.extend(companion_rewrite.linked_chunks);
    }

    let mut source_wads = vec![MountedSourceWad {
        name: primary_wad_name,
        wad,
    }];

    for path in champion_locale_wad_paths(game_dir, champion_id)? {
        let file = fs::File::open(&path)?;
        source_wads.push(MountedSourceWad {
            name: wad_file_name(&path)?,
            wad: ltk_wad::Wad::mount(file)?,
        });
    }

    for (source_path, target_path) in linked_chunks {
        for source_wad in &mut source_wads {
            if let Some(bytes) = read_wad_chunk_from_mounted(&mut source_wad.wad, &source_path)? {
                overrides.insert(&source_wad.name, target_path.as_str(), bytes);
                break;
            }
        }
    }

    Ok(())
}

struct MountedSourceWad<TSource: Read + Seek> {
    name: String,
    wad: ltk_wad::Wad<TSource>,
}

fn read_wad_chunk_from_mounted<TSource: Read + Seek>(
    wad: &mut ltk_wad::Wad<TSource>,
    rel_path: &Utf8Path,
) -> AppResult<Option<Vec<u8>>> {
    let path_hash = wad_path_hash(rel_path.as_str());
    let Some(chunk) = wad.chunks().get(path_hash).copied() else {
        return Ok(None);
    };

    Ok(Some(wad.load_chunk_decompressed(&chunk)?.into_vec()))
}

fn wad_path_hash(path: &str) -> WadHash {
    WadHash::hash_str(path)
}

fn referenced_companion_skin_ids<TSource: Read + Seek>(
    wad: &ltk_wad::Wad<TSource>,
    champion_id: &str,
    target_skin: u32,
    source_bytes: &[u8],
) -> BTreeSet<String> {
    let Ok(bin) = Bin::from_reader(&mut Cursor::new(source_bytes)) else {
        return BTreeSet::new();
    };

    let champion_lower = champion_id.to_ascii_lowercase();
    let mut ids = BTreeSet::new();

    for object in bin.objects.values() {
        for value in object.properties.values() {
            collect_referenced_companion_skin_ids(
                wad,
                &champion_lower,
                target_skin,
                value,
                &mut ids,
            );
        }
    }

    ids
}

fn collect_referenced_companion_skin_ids<TSource: Read + Seek>(
    wad: &ltk_wad::Wad<TSource>,
    champion_lower: &str,
    target_skin: u32,
    value: &PropertyValueEnum,
    ids: &mut BTreeSet<String>,
) {
    match value {
        PropertyValueEnum::String(value) => {
            collect_companion_skin_ids_from_string(
                wad,
                champion_lower,
                target_skin,
                &value.value,
                ids,
            );
        }
        PropertyValueEnum::Struct(value) => {
            for prop in value.properties.values() {
                collect_referenced_companion_skin_ids(wad, champion_lower, target_skin, prop, ids);
            }
        }
        PropertyValueEnum::Embedded(value) => {
            for prop in value.0.properties.values() {
                collect_referenced_companion_skin_ids(wad, champion_lower, target_skin, prop, ids);
            }
        }
        PropertyValueEnum::Container(value) => {
            for item in value.items() {
                collect_referenced_companion_skin_ids(wad, champion_lower, target_skin, item, ids);
            }
        }
        PropertyValueEnum::UnorderedContainer(value) => {
            for item in value.items() {
                collect_referenced_companion_skin_ids(wad, champion_lower, target_skin, item, ids);
            }
        }
        PropertyValueEnum::Optional(value) => {
            if let Some(inner) = value.value() {
                collect_referenced_companion_skin_ids(wad, champion_lower, target_skin, inner, ids);
            }
        }
        PropertyValueEnum::Map(value) => {
            for (k, v) in value.entries() {
                collect_referenced_companion_skin_ids(wad, champion_lower, target_skin, k, ids);
                collect_referenced_companion_skin_ids(wad, champion_lower, target_skin, v, ids);
            }
        }
        _ => {}
    }
}

fn collect_companion_skin_ids_from_string<TSource: Read + Seek>(
    wad: &ltk_wad::Wad<TSource>,
    champion_lower: &str,
    target_skin: u32,
    value: &str,
    ids: &mut BTreeSet<String>,
) {
    for candidate in companion_skin_id_candidates_from_string(value, champion_lower) {
        let candidate_path = skin_bin_path(&candidate, target_skin);
        if wad
            .chunks()
            .contains(wad_path_hash(candidate_path.as_str()))
        {
            ids.insert(candidate);
        }
    }
}

fn companion_skin_id_candidates_from_string(value: &str, champion_lower: &str) -> BTreeSet<String> {
    let mut candidates = BTreeSet::new();

    if !value.chars().all(|c| c.is_ascii_alphanumeric()) {
        collect_companion_skin_id_candidates_from_path(value, champion_lower, &mut candidates);
    } else if value.to_ascii_lowercase() != champion_lower {
        candidates.insert(value.to_string());
    }

    collect_companion_skin_id_candidates_from_terms(value, champion_lower, &mut candidates);
    candidates
}

fn collect_companion_skin_id_candidates_from_path(
    value: &str,
    champion_lower: &str,
    candidates: &mut BTreeSet<String>,
) {
    let normalized = value.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();

    for prefix in ["assets/characters/", "characters/"] {
        let Some(start) = lower.find(prefix) else {
            continue;
        };

        let character_start = start + prefix.len();
        let Some(rest) = normalized.get(character_start..) else {
            continue;
        };
        let Some((character, after_character)) = rest.split_once('/') else {
            continue;
        };

        if !after_character.to_ascii_lowercase().starts_with("skins/") {
            continue;
        }

        if character.to_ascii_lowercase() != champion_lower {
            candidates.insert(character.to_string());
        }
    }
}

#[derive(Debug, serde::Deserialize)]
struct CompanionRules {
    direct: Vec<String>,
    alias: Vec<AliasRule>,
}

#[derive(Debug, serde::Deserialize)]
struct AliasRule {
    suffix: String,
    trigger: String,
}

static COMPANION_RULES: OnceLock<CompanionRules> = OnceLock::new();

fn get_companion_rules() -> &'static CompanionRules {
    COMPANION_RULES.get_or_init(|| {
        let toml_str = include_str!("../../../../../src-tauri/data/skin_companion_suffixes.toml");
        toml::from_str(toml_str).expect("Failed to parse skin_companion_suffixes.toml")
    })
}

fn collect_companion_skin_id_candidates_from_terms(
    value: &str,
    champion_lower: &str,
    candidates: &mut BTreeSet<String>,
) {
    let lower = value.to_ascii_lowercase();
    let rules = get_companion_rules();

    for suffix in &rules.direct {
        if lower.contains(suffix) {
            candidates.insert(format!("{champion_lower}{suffix}"));
        }
    }

    for alias in &rules.alias {
        if lower.contains(&alias.trigger) {
            candidates.insert(format!("{champion_lower}{}", alias.suffix));
        }
    }
}

struct SkinBinRewrite {
    bin_bytes: Vec<u8>,
    linked_chunks: BTreeMap<Utf8PathBuf, Utf8PathBuf>,
}

fn rewrite_skin_to_base(
    champion_id: &str,
    target_skin: u32,
    source_bytes: Vec<u8>,
) -> AppResult<SkinBinRewrite> {
    let mut bin = Bin::from_reader(&mut Cursor::new(source_bytes)).map_err(|e| {
        AppError::Other(format!(
            "Failed to parse {champion_id} skin{target_skin}.bin: {e}"
        ))
    })?;

    let object_hash_rewrites = skin_object_hash_rewrites(champion_id, target_skin);
    let source_root = skin_object_hash(champion_id, target_skin, None);
    let base_root = skin_object_hash(champion_id, 0, None);

    let mut object = bin.objects.shift_remove(&source_root).ok_or_else(|| {
        AppError::Other(format!(
            "Could not find root object Characters/{champion_id}/Skins/Skin{target_skin}"
        ))
    })?;
    object.path_hash = base_root;
    bin.objects.insert(base_root, object);

    for (source_hash, target_hash) in &object_hash_rewrites {
        if *source_hash == source_root {
            continue;
        }
        if let Some(mut object) = bin.objects.shift_remove(source_hash) {
            object.path_hash = *target_hash;
            bin.objects.insert(*target_hash, object);
        }
    }

    let replacements = SkinTokenReplacements::new(target_skin);
    let mut linked_chunks = BTreeMap::new();

    for object in bin.objects.values_mut() {
        for value in object.properties.values_mut() {
            rewrite_property_skin_refs(
                champion_id,
                value,
                &object_hash_rewrites,
                &replacements,
                &mut linked_chunks,
            );
        }
    }

    let linked_chunk_hashes = linked_chunks
        .iter()
        .map(|(source_path, target_path)| {
            (
                wad_path_hash(source_path.as_str()),
                wad_path_hash(target_path.as_str()),
            )
        })
        .collect::<HashMap<_, _>>();

    for object in bin.objects.values_mut() {
        for value in object.properties.values_mut() {
            rewrite_wad_chunk_links(value, &linked_chunk_hashes);
        }
    }

    let mut output = Cursor::new(Vec::new());
    bin.to_writer(&mut output).map_err(|e| {
        AppError::Other(format!(
            "Failed to write generated {champion_id} skin remap: {e}"
        ))
    })?;

    Ok(SkinBinRewrite {
        bin_bytes: output.into_inner(),
        linked_chunks,
    })
}

struct SkinTokenReplacements {
    source_tokens: Vec<String>,
}

impl SkinTokenReplacements {
    fn new(target_skin: u32) -> Self {
        let mut source_tokens = vec![
            format!("skin{target_skin:03}"),
            format!("skin{target_skin:02}"),
            format!("skin{target_skin}"),
        ];
        source_tokens.sort_by_key(|token| std::cmp::Reverse(token.len()));
        source_tokens.dedup();
        Self { source_tokens }
    }
}

fn rewrite_property_skin_refs(
    champion_id: &str,
    value: &mut PropertyValueEnum,
    object_hash_rewrites: &HashMap<BinHash, BinHash>,
    replacements: &SkinTokenReplacements,
    linked_chunks: &mut BTreeMap<Utf8PathBuf, Utf8PathBuf>,
) {
    rewrite_value_skin_refs(
        champion_id,
        value.as_mut(),
        object_hash_rewrites,
        replacements,
        linked_chunks,
    );
}

fn rewrite_value_skin_refs(
    champion_id: &str,
    value: ValueMut<'_>,
    object_hash_rewrites: &HashMap<BinHash, BinHash>,
    replacements: &SkinTokenReplacements,
    linked_chunks: &mut BTreeMap<Utf8PathBuf, Utf8PathBuf>,
) {
    match value {
        ValueMut::String(leaf) => {
            rewrite_string_skin_refs(champion_id, &mut leaf.value, replacements, linked_chunks);
        }
        ValueMut::Hash(leaf) => {
            if let Some(bin_hash) = leaf.value.try_as_bin_hash()
                && let Some(target_hash) = object_hash_rewrites.get(&bin_hash)
            {
                leaf.value = (*target_hash).into();
            }
        }
        ValueMut::ObjectLink(leaf) => {
            if let Some(target_hash) = object_hash_rewrites.get(&leaf.value) {
                leaf.value = *target_hash;
            }
        }
        ValueMut::Struct(leaf) => {
            for prop in leaf.properties.values_mut() {
                rewrite_property_skin_refs(
                    champion_id,
                    prop,
                    object_hash_rewrites,
                    replacements,
                    linked_chunks,
                );
            }
        }
        ValueMut::Embedded(leaf) => {
            for prop in leaf.0.properties.values_mut() {
                rewrite_property_skin_refs(
                    champion_id,
                    prop,
                    object_hash_rewrites,
                    replacements,
                    linked_chunks,
                );
            }
        }
        ValueMut::Container(leaf) => {
            for i in 0..leaf.len() {
                if let Some(mut slot) = leaf.slot(i) {
                    rewrite_value_skin_refs(
                        champion_id,
                        slot.as_mut(),
                        object_hash_rewrites,
                        replacements,
                        linked_chunks,
                    );
                }
            }
        }
        ValueMut::UnorderedContainer(leaf) => {
            for i in 0..leaf.0.len() {
                if let Some(mut slot) = leaf.0.slot(i) {
                    rewrite_value_skin_refs(
                        champion_id,
                        slot.as_mut(),
                        object_hash_rewrites,
                        replacements,
                        linked_chunks,
                    );
                }
            }
        }
        ValueMut::Optional(leaf) => {
            if let Some(mut slot) = leaf.slot() {
                rewrite_value_skin_refs(
                    champion_id,
                    slot.as_mut(),
                    object_hash_rewrites,
                    replacements,
                    linked_chunks,
                );
            }
        }
        ValueMut::Map(leaf) => {
            for i in 0..leaf.entries().len() {
                if let Some(mut slot) = leaf.slot(i) {
                    rewrite_value_skin_refs(
                        champion_id,
                        slot.as_mut(),
                        object_hash_rewrites,
                        replacements,
                        linked_chunks,
                    );
                }
            }
        }
        _ => {}
    }
}

fn rewrite_wad_chunk_links(
    value: &mut PropertyValueEnum,
    linked_chunk_hashes: &HashMap<WadHash, WadHash>,
) {
    rewrite_value_wad_chunk_links(value.as_mut(), linked_chunk_hashes);
}

fn rewrite_value_wad_chunk_links(
    value: ValueMut<'_>,
    linked_chunk_hashes: &HashMap<WadHash, WadHash>,
) {
    match value {
        ValueMut::WadChunkLink(leaf) => {
            if let Some(target_hash) = linked_chunk_hashes.get(&leaf.value) {
                leaf.value = *target_hash;
            }
        }
        ValueMut::Struct(leaf) => {
            for prop in leaf.properties.values_mut() {
                rewrite_wad_chunk_links(prop, linked_chunk_hashes);
            }
        }
        ValueMut::Embedded(leaf) => {
            for prop in leaf.0.properties.values_mut() {
                rewrite_wad_chunk_links(prop, linked_chunk_hashes);
            }
        }
        ValueMut::Container(leaf) => {
            for i in 0..leaf.len() {
                if let Some(mut slot) = leaf.slot(i) {
                    rewrite_value_wad_chunk_links(slot.as_mut(), linked_chunk_hashes);
                }
            }
        }
        ValueMut::UnorderedContainer(leaf) => {
            for i in 0..leaf.0.len() {
                if let Some(mut slot) = leaf.0.slot(i) {
                    rewrite_value_wad_chunk_links(slot.as_mut(), linked_chunk_hashes);
                }
            }
        }
        ValueMut::Optional(leaf) => {
            if let Some(mut slot) = leaf.slot() {
                rewrite_value_wad_chunk_links(slot.as_mut(), linked_chunk_hashes);
            }
        }
        ValueMut::Map(leaf) => {
            for i in 0..leaf.entries().len() {
                if let Some(mut slot) = leaf.slot(i) {
                    rewrite_value_wad_chunk_links(slot.as_mut(), linked_chunk_hashes);
                }
            }
        }
        _ => {}
    }
}

fn rewrite_string_skin_refs(
    champion_id: &str,
    value: &mut String,
    replacements: &SkinTokenReplacements,
    linked_chunks: &mut BTreeMap<Utf8PathBuf, Utf8PathBuf>,
) {
    if is_unscoped_runtime_identifier(champion_id, value) {
        return;
    }

    let Some(rewritten) = replace_skin_tokens(value, replacements) else {
        return;
    };

    if let Some((source_path, target_path)) = skin_chunk_path_pair(value, &rewritten) {
        linked_chunks.insert(source_path, target_path);
    }

    *value = rewritten;
}

fn replace_skin_tokens(value: &str, replacements: &SkinTokenReplacements) -> Option<String> {
    let lower = value.to_ascii_lowercase();
    let mut output = String::with_capacity(value.len());
    let mut index = 0;
    let mut changed = false;

    while index < value.len() {
        let mut matched = None;
        for token in &replacements.source_tokens {
            if lower[index..].starts_with(token)
                && lower[index + token.len()..]
                    .chars()
                    .next()
                    .map(|c| !c.is_ascii_digit())
                    .unwrap_or(true)
            {
                matched = Some(token.len());
                break;
            }
        }

        if let Some(len) = matched {
            let original = &value[index..index + len];
            let replacement = if original.starts_with('S') {
                "Skin0"
            } else {
                "skin0"
            };
            output.push_str(replacement);
            index += len;
            changed = true;
        } else {
            let ch = value[index..].chars().next().expect("valid string index");
            output.push(ch);
            index += ch.len_utf8();
        }
    }

    changed.then_some(output)
}

fn skin_chunk_path_pair(source: &str, target: &str) -> Option<(Utf8PathBuf, Utf8PathBuf)> {
    if !source.contains('/') || !source.rsplit('/').next()?.contains('.') {
        return None;
    }

    Some((normalize_wad_path(source)?, normalize_wad_path(target)?))
}

fn is_unscoped_runtime_identifier(champion_id: &str, value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let champion = champion_id.to_ascii_lowercase();
    let is_identifier = !lower.contains('/') && !lower.contains('\\');

    lower.contains("wwise")
        || lower.starts_with("play_sfx_")
        || lower.starts_with("stop_sfx_")
        || lower.starts_with("play_vo_")
        || lower.starts_with("stop_vo_")
        || (is_identifier && lower.starts_with(&format!("{champion}skin")))
        || (is_identifier
            && (lower.contains("_sfx") || lower.contains("_vo") || lower.contains("_audio")))
}

fn normalize_wad_path(path: &str) -> Option<Utf8PathBuf> {
    let normalized = path
        .trim_start_matches('/')
        .replace('\\', "/")
        .to_ascii_lowercase();

    if normalized.is_empty() {
        return None;
    }

    Some(Utf8PathBuf::from(normalized))
}

fn skin_object_hash(champion_id: &str, skin_number: u32, suffix: Option<&str>) -> BinHash {
    let suffix = suffix.unwrap_or_default();
    BinHash::from(format!("Characters/{champion_id}/Skins/Skin{skin_number}{suffix}").as_str())
}

fn skin_object_hash_rewrites(champion_id: &str, target_skin: u32) -> HashMap<BinHash, BinHash> {
    [None, Some("/Resources")]
        .into_iter()
        .map(|suffix| {
            (
                skin_object_hash(champion_id, target_skin, suffix),
                skin_object_hash(champion_id, 0, suffix),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
