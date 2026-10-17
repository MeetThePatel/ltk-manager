use super::*;

#[test]
fn installed_game_champions_excludes_uninstalled_variants() {
    let dir = tempfile::tempdir().unwrap();
    let archives = dir.path().join("DATA/FINAL/Champions");
    fs::create_dir_all(&archives).unwrap();
    fs::write(archives.join("Ashe.wad.client"), b"").unwrap();
    fs::write(archives.join("Jade_Ashe.en_US.wad.client"), b"").unwrap();
    let champions = vec![champion("ashe", 21), champion("jade_ashe", 8)];

    let installed = installed_game_champions(champions, &GameDir::from_path(dir.path())).unwrap();

    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].champion_id, "ashe");
}

#[test]
fn installed_game_champions_includes_installed_classic_variants() {
    let dir = tempfile::tempdir().unwrap();
    let archives = dir.path().join("DATA/FINAL/Champions");
    fs::create_dir_all(&archives).unwrap();
    fs::write(archives.join("Jade_Ashe.wad.client"), b"").unwrap();

    let installed = installed_game_champions(
        vec![champion("jade_ashe", 8)],
        &GameDir::from_path(dir.path()),
    )
    .unwrap();

    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].champion_id, "jade_ashe");
}

fn champion(id: &str, skins_count: usize) -> GameChampion {
    GameChampion {
        champion_id: id.to_string(),
        champion_key: Some(1),
        champion_name: id.to_string(),
        skins: (0..skins_count)
            .map(|i| GameSkin {
                skin_number: i as u32,
                skin_name: format!("Skin {i}"),
                chromas: Vec::new(),
            })
            .collect(),
        variant: None,
    }
}

#[test]
fn single_champion_keeps_none_variant() {
    let champions = vec![champion("ahri", 5)];
    let labeled = label_champion_variants(champions);

    assert_eq!(labeled.len(), 1);
    assert_eq!(labeled[0].variant, None);
}

#[test]
fn duplicate_champions_labeled_live_and_classic() {
    let champions = vec![champion("ahri", 3), champion("ahri", 10)];
    let labeled = label_champion_variants(champions);

    assert_eq!(labeled.len(), 2);
    let live = labeled
        .iter()
        .find(|c| c.variant.is_none())
        .expect("live entry");
    let classic = labeled
        .iter()
        .find(|c| c.variant == Some(GameChampionVariant::Classic))
        .expect("classic entry");

    assert_eq!(live.skins.len(), 10);
    assert_eq!(live.champion_name, "ahri");
    assert_eq!(classic.skins.len(), 3);
    assert_eq!(classic.champion_name, "ahri (Classic)");
}
