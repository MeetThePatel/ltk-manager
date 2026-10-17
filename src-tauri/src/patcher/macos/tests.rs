use super::*;

#[test]
fn wait_for_session_end_returns_refresh_between_games() {
    let stop = AtomicBool::new(false);
    let refresh = OverlayRefresh::default();
    refresh.request();

    let end = wait_for_session_end(
        &stop,
        &refresh,
        || panic!("No game is running"),
        || Ok(false),
    )
    .unwrap();

    assert_eq!(end, SessionEnd::Refresh);
}

#[test]
fn wait_for_session_end_defers_refresh_until_game_exits() {
    let stop = AtomicBool::new(false);
    let refresh = OverlayRefresh::default();
    refresh.request();

    let mut notifications = 0;
    let end = wait_for_session_end(
        &stop,
        &refresh,
        || notifications += 1,
        || Ok(!refresh.waits_for_game()),
    )
    .unwrap();

    assert_eq!(end, SessionEnd::Refresh);
    assert_eq!(notifications, 1);
    assert!(refresh.waits_for_game());
}

#[test]
fn wait_for_session_end_stops_with_pending_refresh() {
    let stop = AtomicBool::new(true);
    let refresh = OverlayRefresh::default();
    refresh.request();

    let end = wait_for_session_end(&stop, &refresh, || {}, || Ok(true)).unwrap();

    assert_eq!(end, SessionEnd::Stopped);
}
