use super::*;
use ltk_meta::BinObject;
use ltk_meta::property::values;
use ltk_wad::{WadBuilder, WadChunkBuilder};
use std::io::Write;

fn sample_skin_bin(champion_id: &str, skin_number: u32) -> Vec<u8> {
    let object = BinObject::builder(
        skin_object_hash(champion_id, skin_number, None),
        BinHash::from("SkinCharacterDataProperties"),
    )
    .property(
        BinHash::from("championSkinName"),
        values::String::from(format!("{champion_id}Skin{skin_number}")),
    )
    .property(BinHash::from("skinNumber"), values::U32::from(skin_number))
    .build();

    let mut bin = Bin::default();
    bin.dependencies
        .push("DATA/Characters/Test/Test.bin".to_string());
    bin.objects.insert(object.path_hash, object);

    let mut output = Cursor::new(Vec::new());
    bin.to_writer(&mut output).unwrap();
    output.into_inner()
}

fn sample_skin_bin_with_strings(
    champion_id: &str,
    skin_number: u32,
    strings: &[(&str, &str)],
) -> Vec<u8> {
    let mut object = BinObject::builder(
        skin_object_hash(champion_id, skin_number, None),
        BinHash::from("SkinCharacterDataProperties"),
    );

    for (name, value) in strings {
        object = object.property(BinHash::from(*name), values::String::from(*value));
    }

    let built = object.build();
    let mut bin = Bin::default();
    bin.dependencies
        .push("DATA/Characters/Test/Test.bin".to_string());
    bin.objects.insert(built.path_hash, built);

    let mut output = Cursor::new(Vec::new());
    bin.to_writer(&mut output).unwrap();
    output.into_inner()
}

fn write_test_wad(path: &Path, chunks: Vec<(&str, Vec<u8>)>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut builder = WadBuilder::default();
    let mut chunk_bytes = HashMap::new();

    for (chunk_path, bytes) in &chunks {
        builder = builder.with_chunk(WadChunkBuilder::default().with_path(*chunk_path));
        chunk_bytes.insert(wad_path_hash(chunk_path), bytes.clone());
    }

    let mut file = fs::File::create(path).unwrap();
    builder
        .build_to_writer(&mut file, |path_hash, cursor| {
            cursor.write_all(&chunk_bytes[&path_hash])?;
            Ok(())
        })
        .unwrap();
}

#[test]
fn rewrite_skin_root_moves_target_root_to_base_root() {
    let rewrite = rewrite_skin_to_base("Ahri", 27, sample_skin_bin("Ahri", 27)).unwrap();
    let bin = Bin::from_reader(&mut Cursor::new(rewrite.bin_bytes)).unwrap();

    assert!(bin.objects.contains_key(&skin_object_hash("Ahri", 0, None)));
    assert!(
        !bin.objects
            .contains_key(&skin_object_hash("Ahri", 27, None))
    );
}

#[test]
fn rewrite_skin_root_moves_resource_object_to_base_resources() {
    let root = BinObject::new(
        skin_object_hash("Graves", 3, None),
        BinHash::from("SkinCharacterDataProperties"),
    );
    let resources = BinObject::builder(
        skin_object_hash("Graves", 3, Some("/Resources")),
        BinHash::from("ResourceResolver"),
    )
    .property(
        BinHash::from("selfLink"),
        values::ObjectLink::from(skin_object_hash("Graves", 3, Some("/Resources"))),
    )
    .build();

    let mut bin = Bin::default();
    bin.dependencies
        .push("DATA/Characters/Test/Test.bin".to_string());
    bin.objects.insert(root.path_hash, root);
    bin.objects.insert(resources.path_hash, resources);

    let mut bytes = Cursor::new(Vec::new());
    bin.to_writer(&mut bytes).unwrap();

    let rewrite = rewrite_skin_to_base("Graves", 3, bytes.into_inner()).unwrap();
    let bin = Bin::from_reader(&mut Cursor::new(rewrite.bin_bytes)).unwrap();
    let resources = bin
        .objects
        .get(&skin_object_hash("Graves", 0, Some("/Resources")))
        .unwrap();

    assert!(
        !bin.objects
            .contains_key(&skin_object_hash("Graves", 3, Some("/Resources")))
    );
    assert_eq!(
        resources
            .properties
            .get(&BinHash::from("selfLink"))
            .unwrap(),
        &PropertyValueEnum::ObjectLink(values::ObjectLink::from(skin_object_hash(
            "Graves",
            0,
            Some("/Resources")
        )))
    );
}

#[test]
fn rewrite_skin_root_preserves_skin_scoped_child_object_hashes() {
    let source_path = "Characters/Naafiri/Skins/Skin11/Particles/Naafiri_Skin11_W_Dash";
    let target_path = "Characters/Naafiri/Skins/Skin0/Particles/Naafiri_Skin0_W_Dash";
    let path_property = BinHash::from("path");
    let link_property = BinHash::from("effectLink");

    let root = BinObject::builder(
        skin_object_hash("Naafiri", 11, None),
        BinHash::from("SkinCharacterDataProperties"),
    )
    .property(
        link_property,
        values::ObjectLink::from(BinHash::from(source_path)),
    )
    .build();

    let effect = BinObject::builder(
        BinHash::from(source_path),
        BinHash::from("VfxSystemDefinitionData"),
    )
    .property(path_property, values::String::from(source_path))
    .build();

    let mut bin = Bin::default();
    bin.dependencies
        .push("DATA/Characters/Test/Test.bin".to_string());
    bin.objects.insert(root.path_hash, root);
    bin.objects.insert(effect.path_hash, effect);

    let mut bytes = Cursor::new(Vec::new());
    bin.to_writer(&mut bytes).unwrap();

    let rewrite = rewrite_skin_to_base("Naafiri", 11, bytes.into_inner()).unwrap();
    let bin = Bin::from_reader(&mut Cursor::new(rewrite.bin_bytes)).unwrap();
    let root = bin
        .objects
        .get(&skin_object_hash("Naafiri", 0, None))
        .unwrap();
    let effect = bin.objects.get(&BinHash::from(source_path)).unwrap();

    assert!(!bin.objects.contains_key(&BinHash::from(target_path)));
    assert_eq!(
        root.properties.get(&link_property).unwrap(),
        &PropertyValueEnum::ObjectLink(values::ObjectLink::from(BinHash::from(source_path)))
    );
    assert_eq!(
        effect.properties.get(&path_property).unwrap(),
        &PropertyValueEnum::String(values::String::from(target_path))
    );
}

#[test]
fn rewrite_skin_root_preserves_champion_scoped_child_object_hashes() {
    let source_path = "Characters/LeeSin/CAC/LeeSin_Skin11";
    let target_path = "Characters/LeeSin/CAC/LeeSin_Skin0";
    let path_property = BinHash::from("path");
    let link_property = BinHash::from("abilityCatalog");

    let root = BinObject::builder(
        skin_object_hash("LeeSin", 11, None),
        BinHash::from("SkinCharacterDataProperties"),
    )
    .property(
        link_property,
        values::ObjectLink::from(BinHash::from(source_path)),
    )
    .build();

    let catalog = BinObject::builder(
        BinHash::from(source_path),
        BinHash::from("CharacterAbilityCatalog"),
    )
    .property(path_property, values::String::from(source_path))
    .build();

    let mut bin = Bin::default();
    bin.dependencies
        .push("DATA/Characters/Test/Test.bin".to_string());
    bin.objects.insert(root.path_hash, root);
    bin.objects.insert(catalog.path_hash, catalog);

    let mut bytes = Cursor::new(Vec::new());
    bin.to_writer(&mut bytes).unwrap();

    let rewrite = rewrite_skin_to_base("LeeSin", 11, bytes.into_inner()).unwrap();
    let bin = Bin::from_reader(&mut Cursor::new(rewrite.bin_bytes)).unwrap();
    let root = bin
        .objects
        .get(&skin_object_hash("LeeSin", 0, None))
        .unwrap();
    let catalog = bin.objects.get(&BinHash::from(source_path)).unwrap();

    assert!(!bin.objects.contains_key(&BinHash::from(target_path)));
    assert_eq!(
        root.properties.get(&link_property).unwrap(),
        &PropertyValueEnum::ObjectLink(values::ObjectLink::from(BinHash::from(source_path)))
    );
    assert_eq!(
        catalog.properties.get(&path_property).unwrap(),
        &PropertyValueEnum::String(values::String::from(target_path))
    );
}

#[test]
fn rewrite_skin_refs_updates_wad_chunk_links_for_copied_paths() {
    let path_property = BinHash::from("resourcePath");
    let link_property = BinHash::from("resourceLink");
    let source_path = "data/characters/ahri/skins/skin27/particles/ahri_skin27_q.tex";
    let target_path = "data/characters/ahri/skins/skin0/particles/ahri_skin0_q.tex";

    let object = BinObject::builder(
        skin_object_hash("Ahri", 27, None),
        BinHash::from("SkinCharacterDataProperties"),
    )
    .property(path_property, values::String::from(source_path))
    .property(
        link_property,
        values::WadChunkLink::new(wad_path_hash(source_path)),
    )
    .build();

    let mut bin = Bin::default();
    bin.dependencies
        .push("DATA/Characters/Test/Test.bin".to_string());
    bin.objects.insert(object.path_hash, object);

    let mut bytes = Cursor::new(Vec::new());
    bin.to_writer(&mut bytes).unwrap();

    let rewrite = rewrite_skin_to_base("Ahri", 27, bytes.into_inner()).unwrap();
    let bin = Bin::from_reader(&mut Cursor::new(rewrite.bin_bytes)).unwrap();
    let object = bin.objects.get(&skin_object_hash("Ahri", 0, None)).unwrap();

    assert!(
        rewrite
            .linked_chunks
            .contains_key(&Utf8PathBuf::from(source_path))
    );
    assert_eq!(
        object.properties.get(&path_property).unwrap(),
        &PropertyValueEnum::String(values::String::from(target_path))
    );
    assert_eq!(
        object.properties.get(&link_property).unwrap(),
        &PropertyValueEnum::WadChunkLink(values::WadChunkLink::new(wad_path_hash(target_path)))
    );
}

#[test]
fn rewrite_skin_refs_preserves_runtime_identifiers() {
    let audio_path_property = BinHash::from("audioPath");
    let bank_property = BinHash::from("audioBank");
    let event_property = BinHash::from("audioEvent");
    let skin_name_property = BinHash::from("championSkinName");
    let source_path =
        "ASSETS/Sounds/Wwise2016/VO/en_US/Characters/Ahri/Skins/Skin27/Ahri_Skin27_VO_audio.bnk";
    let event = "Play_vo_AhriSkin27_Move2DStandard";
    let bank = "Ahri_Skin27_VO";
    let skin_name = "AhriSkin27";

    let bytes = sample_skin_bin_with_strings(
        "Ahri",
        27,
        &[
            ("audioPath", source_path),
            ("audioBank", bank),
            ("audioEvent", event),
            ("championSkinName", skin_name),
        ],
    );

    let rewrite = rewrite_skin_to_base("Ahri", 27, bytes).unwrap();
    let bin = Bin::from_reader(&mut Cursor::new(rewrite.bin_bytes)).unwrap();
    let object = bin.objects.get(&skin_object_hash("Ahri", 0, None)).unwrap();

    assert_eq!(
        object.properties.get(&audio_path_property).unwrap(),
        &PropertyValueEnum::String(values::String::from(source_path))
    );
    assert_eq!(
        object.properties.get(&bank_property).unwrap(),
        &PropertyValueEnum::String(values::String::from(bank))
    );
    assert_eq!(
        object.properties.get(&event_property).unwrap(),
        &PropertyValueEnum::String(values::String::from(event))
    );
    assert_eq!(
        object.properties.get(&skin_name_property).unwrap(),
        &PropertyValueEnum::String(values::String::from(skin_name))
    );
    assert!(rewrite.linked_chunks.is_empty());
}

#[test]
fn skin_remap_skips_uninstalled_variants_and_generates_installed_champions() {
    let dir = tempfile::tempdir().unwrap();
    let champions = dir.path().join("DATA/FINAL/Champions");
    write_test_wad(
        &champions.join("Ashe.wad.client"),
        vec![(
            "data/characters/ashe/skins/skin8.bin",
            sample_skin_bin("Ashe", 8),
        )],
    );
    let remaps = ["jade_ashe", "ashe"].map(|champion| SkinRemap {
        champion_id: champion.to_string(),
        champion_name: "Ashe".to_string(),
        target_skin_number: 8,
        target_skin_name: Some("PROJECT: Ashe".to_string()),
        target_chroma_id: None,
        target_chroma_name: None,
    });
    let builtin = SkinRemapMod::of(&remaps).unwrap();
    struct EmptyTables;

    impl ltk_wad::PathResolver for EmptyTables {
        fn resolve(&self, _hash: WadHash) -> Option<String> {
            None
        }
    }

    let tables = EmptyTables;
    let game_dir = super::super::GameDir::from_path(dir.path());
    let mut cx = Context::new(&game_dir, &tables, &mut [], dir.path());

    let overrides = builtin.generate(&mut cx).unwrap();
    let paths: Vec<&str> = overrides.iter().map(|(path, _)| path.as_str()).collect();

    assert_eq!(
        paths,
        ["ashe.wad.client/data/characters/ashe/skins/skin0.bin"]
    );
}

#[test]
fn skin_remap_routes_linked_chunks_from_locale_wads() {
    let dir = tempfile::tempdir().unwrap();
    let game_dir = dir.path();
    let champions_dir = game_dir.join("DATA").join("FINAL").join("Champions");
    fs::create_dir_all(&champions_dir).unwrap();

    let primary_wad_path = champions_dir.join("Ahri.wad.client");
    let locale_wad_path = champions_dir.join("Ahri.en_US.wad.client");
    let source_locale_path = "assets/characters/ahri/skins/skin27/particles/ahri_skin27_locale.tex";
    let target_locale_path = "assets/characters/ahri/skins/skin0/particles/ahri_skin0_locale.tex";

    write_test_wad(
        &primary_wad_path,
        vec![(
            "data/characters/ahri/skins/skin27.bin",
            sample_skin_bin_with_strings(
                "Ahri",
                27,
                &[(
                    "localizedParticlePath",
                    "ASSETS/Characters/Ahri/Skins/Skin27/Particles/Ahri_Skin27_Locale.tex",
                )],
            ),
        )],
    );
    write_test_wad(
        &locale_wad_path,
        vec![(source_locale_path, b"localized-particle".to_vec())],
    );

    let mut overrides = Overrides::default();
    build_base_skin_overrides(game_dir, "Ahri", 27, &mut overrides).unwrap();

    let paths: BTreeSet<String> = overrides
        .iter()
        .map(|(path, _)| path.as_str().to_string())
        .collect();

    assert!(paths.contains("ahri.wad.client/data/characters/ahri/skins/skin0.bin"));
    assert!(paths.contains(&format!("ahri.en_us.wad.client/{target_locale_path}")));
}

#[test]
fn skin_remap_generates_referenced_companion_skin_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let game_dir = dir.path();
    let champions_dir = game_dir.join("DATA").join("FINAL").join("Champions");
    fs::create_dir_all(&champions_dir).unwrap();

    let wad_path = champions_dir.join("Naafiri.wad.client");
    let companion_source_path =
        "assets/characters/naafiripackmate/skins/skin20/naafiripackmate_skin20.skn";
    let companion_target_path =
        "assets/characters/naafiripackmate/skins/skin0/naafiripackmate_skin0.skn";

    write_test_wad(
        &wad_path,
        vec![
            (
                "data/characters/naafiri/skins/skin20.bin",
                sample_skin_bin_with_strings(
                    "Naafiri",
                    20,
                    &[("companionCharacter", "NaafiriPackmate")],
                ),
            ),
            (
                "data/characters/naafiripackmate/skins/skin20.bin",
                sample_skin_bin_with_strings(
                    "NaafiriPackmate",
                    20,
                    &[(
                        "modelPath",
                        "ASSETS/Characters/NaafiriPackmate/Skins/Skin20/NaafiriPackmate_Skin20.skn",
                    )],
                ),
            ),
            (companion_source_path, b"companion-model".to_vec()),
        ],
    );

    let mut overrides = Overrides::default();
    build_base_skin_overrides(game_dir, "Naafiri", 20, &mut overrides).unwrap();

    let paths: BTreeSet<String> = overrides
        .iter()
        .map(|(path, _)| path.as_str().to_string())
        .collect();

    assert!(paths.contains("naafiri.wad.client/data/characters/naafiri/skins/skin0.bin"));
    assert!(paths.contains("naafiri.wad.client/data/characters/naafiripackmate/skins/skin0.bin"));
    assert!(paths.contains(&format!("naafiri.wad.client/{companion_target_path}")));
}

#[test]
fn skin_remap_generates_cougar_form_skin_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let game_dir = dir.path();
    let champions_dir = game_dir.join("DATA").join("FINAL").join("Champions");
    fs::create_dir_all(&champions_dir).unwrap();

    let wad_path = champions_dir.join("Nidalee.wad.client");
    let cougar_model_source_path =
        "assets/characters/nidaleecougar/skins/skin67/nidaleecougar_skin67.skn";
    let cougar_model_target_path =
        "assets/characters/nidaleecougar/skins/skin0/nidaleecougar_skin0.skn";
    let cougar_audio_event = "Play_sfx_NidaleeCougarSkin67_Attack";

    write_test_wad(
        &wad_path,
        vec![
            (
                "data/characters/nidalee/skins/skin67.bin",
                sample_skin_bin_with_strings(
                    "Nidalee",
                    67,
                    &[("cougarAttackSfx", "Play_sfx_NidaleeSkin67_Cougar_Attack")],
                ),
            ),
            (
                "data/characters/nidaleecougar/skins/skin67.bin",
                sample_skin_bin_with_strings(
                    "NidaleeCougar",
                    67,
                    &[
                        (
                            "modelPath",
                            "ASSETS/Characters/NidaleeCougar/Skins/Skin67/NidaleeCougar_Skin67.skn",
                        ),
                        ("attackSfx", cougar_audio_event),
                    ],
                ),
            ),
            (cougar_model_source_path, b"kittalee-cougar-model".to_vec()),
        ],
    );

    let mut overrides = Overrides::default();
    build_base_skin_overrides(game_dir, "Nidalee", 67, &mut overrides).unwrap();

    let paths: BTreeSet<String> = overrides
        .iter()
        .map(|(path, _)| path.as_str().to_string())
        .collect();

    assert!(paths.contains("nidalee.wad.client/data/characters/nidalee/skins/skin0.bin"));
    assert!(paths.contains("nidalee.wad.client/data/characters/nidaleecougar/skins/skin0.bin"));
    assert!(paths.contains(&format!("nidalee.wad.client/{cougar_model_target_path}")));
}

#[test]
fn companion_skin_id_candidates_include_scanned_suffixes() {
    let cases = [
        (
            "Annie",
            "Play_sfx_AnnieSkin08_AnnieR_tibbers_enraged_buffactivate",
            "annietibbers",
        ),
        ("Gnar", "Play_vo_GnarBig_Attack2DGeneral", "gnarbig"),
        (
            "Zyra",
            "Play_sfx_ZyraThornPlantSkin55_ZyraQPlantMissile_missilelaunch",
            "zyrathornplant",
        ),
        ("Kled", "Play_sfx_KledSkin09_Switch_Mount_Off", "kledmount"),
        (
            "Lux",
            "ASSETS/Characters/Lux/Skins/Skin07/Lux_Air_Skin07.skl",
            "luxair",
        ),
    ];

    for (champion_id, value, expected) in cases {
        let candidates =
            companion_skin_id_candidates_from_string(value, &champion_id.to_ascii_lowercase());
        assert!(
            candidates.contains(expected),
            "expected {expected} from {value}, got {candidates:?}"
        );
    }
}
