use super::*;
use assert_matches::assert_matches;

#[test]
fn resolve_game_dir_no_league_path() {
    let config = Config::default();
    assert_matches!(
        GameDir::resolve(&config),
        Err(AppError::ValidationFailed(_))
    );
}

#[test]
fn resolve_game_dir_with_game_subdir() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("Game")).unwrap();

    let config = Config {
        league_path: Some(dir.path().to_path_buf()),
        ..Config::default()
    };
    let result = GameDir::resolve(&config).unwrap();
    assert!(result.path().ends_with("Game"));
}

#[test]
fn resolve_game_dir_with_data_dir() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("DATA")).unwrap();

    let config = Config {
        league_path: Some(dir.path().to_path_buf()),
        ..Config::default()
    };
    let result = GameDir::resolve(&config).unwrap();
    assert_eq!(result.path(), dir.path());
}

#[test]
fn game_dir_resolves_macos_bundle_and_inner_paths() {
    let dir = tempfile::tempdir().unwrap();
    let bundle = dir.path().join("League of Legends.app");
    let root = bundle.join("Contents").join("LoL");
    let game = root.join("Game");
    fs::create_dir_all(game.join("DATA")).unwrap();
    fs::create_dir(game.join("LeagueofLegends.app")).unwrap();

    for path in [bundle, root, game.clone()] {
        let config = Config {
            league_path: Some(path),
            ..Config::default()
        };
        let resolved = GameDir::resolve(&config).unwrap();

        assert_eq!(resolved.path(), game);
        assert!(resolved.has_executable());
    }
}

#[test]
fn game_dir_rejects_bundle_without_game_directory() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("Contents").join("LoL")).unwrap();

    assert_matches!(
        GameDir::resolve_path(dir.path()),
        Err(AppError::ValidationFailed(_))
    );
}

#[test]
fn game_dir_rejects_game_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("Game"), b"").unwrap();

    assert_matches!(
        GameDir::resolve_path(dir.path()),
        Err(AppError::ValidationFailed(_))
    );
}

#[test]
fn game_dir_has_executable_accepts_supported_names() {
    for name in [
        "League of Legends.exe",
        "LeagueofLegends.app",
        "League of Legends.app",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let game = GameDir::from_path(dir.path());
        assert!(!game.has_executable());

        if name.ends_with(".exe") {
            fs::write(dir.path().join(name), b"").unwrap();
        } else {
            fs::create_dir(dir.path().join(name)).unwrap();
        }

        assert!(game.has_executable());
    }
}

#[test]
fn resolve_game_dir_neither_dir() {
    let dir = tempfile::tempdir().unwrap();
    let config = Config {
        league_path: Some(dir.path().to_path_buf()),
        ..Config::default()
    };
    assert_matches!(
        GameDir::resolve(&config),
        Err(AppError::ValidationFailed(_))
    );
}

#[test]
fn list_game_wads_finds_nested_wads_and_lowercases() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("DATA");
    let final_dir = data.join("FINAL").join("Champions");
    fs::create_dir_all(&final_dir).unwrap();
    fs::write(final_dir.join("Aatrox.wad.client"), b"").unwrap();
    fs::write(final_dir.join("Ahri.wad.client"), b"").unwrap();
    fs::write(data.join("Shared.wad"), b"").unwrap();
    fs::write(final_dir.join("not-a-wad.txt"), b"").unwrap();

    let wads = GameDir::from_path(dir.path()).wads().unwrap();
    assert!(wads.contains(&"aatrox.wad.client".to_string()));
    assert!(wads.contains(&"ahri.wad.client".to_string()));
    assert!(wads.contains(&"shared.wad".to_string()));
    assert_eq!(wads.len(), 3);
}

#[test]
fn list_game_wads_errors_when_data_missing() {
    let dir = tempfile::tempdir().unwrap();
    assert_matches!(
        GameDir::from_path(dir.path()).wads(),
        Err(AppError::ValidationFailed(_))
    );
}

#[test]
fn read_champion_names_reads_wad_stems() {
    let dir = tempfile::tempdir().unwrap();
    let champ_dir = dir.path().join("DATA").join("FINAL").join("Champions");
    fs::create_dir_all(&champ_dir).unwrap();
    fs::write(champ_dir.join("Aatrox.wad.client"), b"").unwrap();
    fs::write(champ_dir.join("MonkeyKing.wad.client"), b"").unwrap();
    fs::write(champ_dir.join("readme.txt"), b"").unwrap();

    let mut names = GameDir::from_path(dir.path()).champion_names();
    names.sort();
    assert_eq!(names, vec!["Aatrox", "MonkeyKing"]);
}

#[test]
fn champion_archives_leave_out_localized_archives() {
    let dir = tempfile::tempdir().unwrap();
    let champ_dir = dir.path().join("DATA").join("FINAL").join("Champions");
    fs::create_dir_all(&champ_dir).unwrap();
    for name in [
        "Ahri.wad.client",
        "Ahri.en_US.wad.client",
        "MonkeyKing.WAD.CLIENT",
    ] {
        fs::write(champ_dir.join(name), b"").unwrap();
    }

    let archives = GameDir::from_path(dir.path()).champion_archives().unwrap();

    let names: Vec<&str> = archives.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Ahri.wad.client", "MonkeyKing.WAD.CLIENT"]);
}

#[test]
fn an_archive_stem_drops_the_suffix_in_any_case() {
    assert_eq!(archive_stem("Ahri.wad.client"), "Ahri");
    assert_eq!(archive_stem("MonkeyKing.WAD.CLIENT"), "MonkeyKing");
    assert_eq!(archive_stem("Ahri.en_US.wad.client"), "Ahri.en_US");
    assert_eq!(archive_stem("client"), "client");
    assert_eq!(archive_stem("Ahri.wad"), "Ahri.wad");
}

#[test]
fn read_champion_names_missing_dir_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    assert!(GameDir::from_path(dir.path()).champion_names().is_empty());
}
