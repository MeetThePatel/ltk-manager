//! Unit tests for champ select session parsing.

use super::*;

#[test]
fn extracts_locked_in_champion() {
    let json = serde_json::json!({
        "localPlayerCellId": 2,
        "myTeam": [
            { "cellId": 0, "championId": 1, "championPickIntent": 0 },
            { "cellId": 2, "championId": 103, "championPickIntent": 103 },
            { "cellId": 3, "championId": 0, "championPickIntent": 0 }
        ]
    });

    let session: ChampSelectSession = serde_json::from_value(json).unwrap();
    assert_eq!(session.local_player_champion_key(), Some(103));
}

#[test]
fn extracts_hovered_champion_when_not_locked_in() {
    let json = serde_json::json!({
        "localPlayerCellId": 1,
        "myTeam": [
            { "cellId": 1, "championId": 0, "championPickIntent": 51 },
            { "cellId": 2, "championId": 103, "championPickIntent": 0 }
        ]
    });

    let session: ChampSelectSession = serde_json::from_value(json).unwrap();
    assert_eq!(session.local_player_champion_key(), Some(51));
}

#[test]
fn returns_none_when_no_champion_selected() {
    let json = serde_json::json!({
        "localPlayerCellId": 1,
        "myTeam": [
            { "cellId": 1, "championId": 0, "championPickIntent": 0 }
        ]
    });

    let session: ChampSelectSession = serde_json::from_value(json).unwrap();
    assert_eq!(session.local_player_champion_key(), None);
}

#[test]
fn returns_none_when_local_player_cell_id_is_missing() {
    let json = serde_json::json!({
        "myTeam": [
            { "cellId": 1, "championId": 103, "championPickIntent": 0 }
        ]
    });

    let session: ChampSelectSession = serde_json::from_value(json).unwrap();
    assert_eq!(session.local_player_champion_key(), None);
}
