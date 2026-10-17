//! Polling the League Client (LCU) for the active champion in champ select.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use parking_lot::Mutex;
use reqwest::blocking::Client;
use serde::Deserialize;

use ltk_manager_base::events::{BackendEvent, ChampSelectChampion, EventSink};

use super::detect_league_install_root;
use super::lockfile::{Lockfile, find_lockfile};

const CHAMP_SELECT_ENDPOINT: &str = "/lol-champ-select/v1/session";
const REQUEST_TIMEOUT: Duration = Duration::from_millis(1500);

/// Data extracted from `/lol-champ-select/v1/session`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChampSelectSession {
    local_player_cell_id: Option<i64>,
    #[serde(default)]
    my_team: Vec<ChampSelectTeamMember>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChampSelectTeamMember {
    cell_id: i64,
    #[serde(default)]
    champion_id: u32,
    #[serde(default)]
    champion_pick_intent: u32,
}

impl ChampSelectSession {
    /// Extracts the champion key the local player has hovered or picked.
    fn local_player_champion_key(&self) -> Option<u32> {
        let cell_id = self.local_player_cell_id?;
        let member = self.my_team.iter().find(|m| m.cell_id == cell_id)?;

        if member.champion_id > 0 {
            Some(member.champion_id)
        } else if member.champion_pick_intent > 0 {
            Some(member.champion_pick_intent)
        } else {
            None
        }
    }
}

/// Watches LCU for champ select state in a background thread.
pub struct ChampSelectWatcher {
    league_path: Arc<Mutex<Option<PathBuf>>>,
    stop: Arc<AtomicBool>,
    current: Arc<Mutex<Option<u32>>>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl ChampSelectWatcher {
    /// Start polling LCU for champ select state.
    pub fn start(league_path: Option<PathBuf>, events: Arc<dyn EventSink>) -> Self {
        let league_path = Arc::new(Mutex::new(league_path));
        let stop = Arc::new(AtomicBool::new(false));
        let current = Arc::new(Mutex::new(None));

        let path_clone = Arc::clone(&league_path);
        let stop_clone = Arc::clone(&stop);
        let current_clone = Arc::clone(&current);

        let thread = std::thread::Builder::new()
            .name("champ-select-poller".to_string())
            .spawn(move || {
                run_poller(path_clone, events, current_clone, stop_clone);
            })
            .ok();

        Self {
            league_path,
            stop,
            current,
            thread: Mutex::new(thread),
        }
    }

    /// Update the League path used to find the LCU lockfile.
    pub fn update_league_path(&self, new_path: Option<PathBuf>) {
        *self.league_path.lock() = new_path;
    }

    /// The champion key currently hovered or locked in champ select.
    pub fn current_champion_key(&self) -> Option<u32> {
        *self.current.lock()
    }

    /// Stop the background poller thread.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.thread.lock().take() {
            let _ = handle.join();
        }
    }
}

impl Drop for ChampSelectWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_poller(
    league_path: Arc<Mutex<Option<PathBuf>>>,
    events: Arc<dyn EventSink>,
    current: Arc<Mutex<Option<u32>>>,
    stop: Arc<AtomicBool>,
) {
    let client = match Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(REQUEST_TIMEOUT)
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("Failed to create HTTP client for champ select poller: {e}");
            return;
        }
    };

    let mut last_key: Option<u32> = None;

    while !stop.load(Ordering::Relaxed) {
        let path = league_path
            .lock()
            .clone()
            .or_else(detect_league_install_root);
        let lockfile = path.as_deref().and_then(find_lockfile);

        let (new_key, sleep_duration) = match lockfile {
            Some(ref lockfile) => match fetch_champ_select_session(&client, lockfile) {
                Some(session) => {
                    let key = session.local_player_champion_key();
                    (key, Duration::from_millis(1000))
                }
                None => (None, Duration::from_millis(1500)),
            },
            None => (None, Duration::from_millis(3000)),
        };

        if new_key != last_key {
            last_key = new_key;
            *current.lock() = new_key;
            events.emit(BackendEvent::ChampSelectChampion(ChampSelectChampion {
                champion_key: new_key,
            }));
        }

        let step = Duration::from_millis(250);
        let mut elapsed = Duration::ZERO;
        while elapsed < sleep_duration && !stop.load(Ordering::Relaxed) {
            std::thread::sleep(step);
            elapsed += step;
        }
    }
}

fn fetch_champ_select_session(client: &Client, lockfile: &Lockfile) -> Option<ChampSelectSession> {
    let url = format!(
        "https://127.0.0.1:{}{}",
        lockfile.port, CHAMP_SELECT_ENDPOINT
    );
    let resp = client
        .get(&url)
        .basic_auth("riot", Some(&lockfile.password))
        .header("Accept", "application/json")
        .send()
        .ok()?;

    if !resp.status().is_success() {
        return None;
    }

    serde_json::from_reader(resp).ok()
}

#[cfg(test)]
mod tests;
