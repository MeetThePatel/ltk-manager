use super::*;
use crate::mods::types::SkinRemap;

#[test]
fn normalize_skin_remap_trims_and_normalizes_fields() {
    let remap = normalize_skin_remap(SkinRemap {
        champion_id: " Ahri ".to_string(),
        champion_name: " Ahri ".to_string(),
        target_skin_number: 27,
        target_skin_name: Some(" Star Guardian Ahri ".to_string()),
        target_chroma_id: Some(103027),
        target_chroma_name: Some(" Ruby ".to_string()),
    })
    .unwrap();

    assert_eq!(remap.champion_id, "ahri");
    assert_eq!(remap.champion_name, "Ahri");
    assert_eq!(remap.target_skin_number, 27);
    assert_eq!(
        remap.target_skin_name,
        Some("Star Guardian Ahri".to_string())
    );
    assert_eq!(remap.target_chroma_id, Some(103027));
    assert_eq!(remap.target_chroma_name, Some("Ruby".to_string()));
}

#[test]
fn normalize_skin_remap_rejects_skin_zero() {
    let err = normalize_skin_remap(SkinRemap {
        champion_id: "ahri".to_string(),
        champion_name: "Ahri".to_string(),
        target_skin_number: 0,
        target_skin_name: None,
        target_chroma_id: None,
        target_chroma_name: None,
    });

    assert!(err.is_err());
}

#[test]
fn normalize_skin_remap_rejects_empty_champion_id() {
    let err = normalize_skin_remap(SkinRemap {
        champion_id: "   ".to_string(),
        champion_name: "Ahri".to_string(),
        target_skin_number: 1,
        target_skin_name: None,
        target_chroma_id: None,
        target_chroma_name: None,
    });

    assert!(err.is_err());
}

#[test]
fn normalize_skin_remap_rejects_empty_champion_name() {
    let err = normalize_skin_remap(SkinRemap {
        champion_id: "ahri".to_string(),
        champion_name: "   ".to_string(),
        target_skin_number: 1,
        target_skin_name: None,
        target_chroma_id: None,
        target_chroma_name: None,
    });

    assert!(err.is_err());
}
