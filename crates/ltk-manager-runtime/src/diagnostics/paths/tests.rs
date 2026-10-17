use super::*;

#[test]
fn check_league_path_accepts_macos_bundle_and_inner_paths() {
    let dir = tempfile::tempdir().unwrap();
    let bundle = dir.path().join("League of Legends.app");
    let root = bundle.join("Contents").join("LoL");
    let game = root.join("Game");
    fs::create_dir_all(game.join("DATA")).unwrap();
    fs::create_dir(game.join("LeagueofLegends.app")).unwrap();

    for path in [bundle, root, game] {
        let ctx = CheckCtx {
            league_path: Some(path),
            mod_storage_path: None,
            mod_storage_is_default: true,
            patcher_dll_path: None,
            manager_exe: None,
        };

        assert_eq!(check_league_path(&ctx).severity, Severity::Ok);
        assert_eq!(check_league_writability(&ctx).severity, Severity::Ok);
    }
}

#[test]
fn bytes_to_str_formats_units() {
    assert_eq!(bytes_to_str(0), "0 B");
    assert_eq!(bytes_to_str(1024), "1.0 KB");
    assert_eq!(bytes_to_str(1024 * 1024), "1.0 MB");
    assert_eq!(bytes_to_str(2 * 1024 * 1024 * 1024), "2.0 GB");
}

#[test]
fn cloud_token_detection() {
    assert_eq!(
        cloud_token_in_path(Path::new(r"C:\Users\foo\OneDrive\Mods")),
        Some("OneDrive")
    );
    assert_eq!(
        cloud_token_in_path(Path::new(r"D:\Riot Games\League of Legends")),
        None
    );
}

#[test]
fn probe_writable_works_in_temp() {
    let dir = std::env::temp_dir();
    assert!(probe_writable(&dir).is_ok());
}
