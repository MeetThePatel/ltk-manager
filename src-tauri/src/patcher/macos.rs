//! macOS Apple Silicon process patcher daemon management and lifecycle.

use crate::error::{AppError, AppResult};
use crate::mods::ModLibraryState;
use crate::patcher::thread::TauriPatcherEvents;
use crate::patcher::{
    PatcherError, PatcherEvents, PatcherPhase, PatcherState, StoredPatcherConfig,
};
use crate::services::patcher::PatcherConfig;
use crate::state::SettingsState;
use fs_err as fs;
use ltk_manager_runtime::launcher::is_game_running;
use ltk_manager_runtime::patcher::injector::SessionEnd;
use ltk_manager_runtime::patcher::refresh::OverlayRefresh;
use parking_lot::Mutex;
use std::io::{Read, Write};
#[cfg(ltk_macos_process_patcher_bundled)]
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};

const HELPER_NAME: &str = "ltk_macos_process_patcher";
const HELPER_PID_FILE: &str = "ltk_macos_process_patcher.pid";
const HELPER_LOG_FILE: &str = "ltk_macos_process_patcher.log";
const HELPER_SOCKET_FILE: &str = "ltk_macos_process_patcher.sock";
const POLL_INTERVAL: Duration = Duration::from_millis(250);
const BROKER_START_TIMEOUT: Duration = Duration::from_secs(5);
const BROKER_CONNECT_TIMEOUT: Duration = Duration::from_millis(500);

static BROKER_START: Mutex<()> = Mutex::new(());

#[cfg(ltk_macos_process_patcher_bundled)]
const BUNDLED_PROCESS_PATCHER: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/ltk_macos_process_patcher"));

/// Starts the macOS background patcher thread.
pub fn start_macos_patcher(
    app_handle: &AppHandle,
    state: &State<PatcherState>,
    settings: &State<SettingsState>,
    library: &State<ModLibraryState>,
    config: PatcherConfig,
) -> AppResult<()> {
    if state.handle().lock().is_running() {
        return Err(PatcherError::AlreadyRunning.into());
    }

    let helper = resolve_process_patcher(app_handle)?;
    let helper_process = ensure_process_patcher_broker(app_handle, &helper)?;

    let mut patcher_state = state.handle().lock();
    if patcher_state.is_running() {
        return Err(PatcherError::AlreadyRunning.into());
    }

    let stored_config = StoredPatcherConfig {
        workshop_projects: config.workshop_projects.clone(),
        workshop_layers: config.workshop_layers.clone(),
    };
    let is_workshop = stored_config.origin().is_workshop();
    let workshop_projects = ltk_manager_core::patching::workshop_tests(&stored_config);
    let config_snapshot = settings.config();
    let mut force_rebuild = config.force_rebuild.unwrap_or(false);

    patcher_state.stop_flag.store(false, Ordering::SeqCst);
    patcher_state.begin_session(stored_config.origin());
    patcher_state.last_config = Some(stored_config);

    let events: Arc<dyn PatcherEvents> =
        Arc::new(TauriPatcherEvents::new(app_handle.clone(), is_workshop));
    events.phase_changed(PatcherPhase::Building);

    let state_handle = Arc::clone(state.handle());
    let stop_flag = Arc::clone(&patcher_state.stop_flag);
    let refresh = Arc::clone(&patcher_state.overlay_refresh);
    let library_inner = library.inner().0.clone();

    patcher_state.thread_handle = Some(thread::spawn(move || {
        loop {
            refresh.clear();

            let stop_check = Arc::clone(&stop_flag);
            let build = library_inner.ensure_overlay(
                &config_snapshot,
                &workshop_projects,
                force_rebuild,
                move || stop_check.load(Ordering::SeqCst),
            );

            let build = match build {
                Ok(b) => b,
                Err(AppError::Overlay(ltk_overlay::Error::CalledOff)) => {
                    tracing::info!("Stop requested during overlay build, exiting");
                    state_handle.lock().end_session();
                    events.phase_changed(PatcherPhase::Idle);
                    return;
                }
                Err(e) => {
                    tracing::error!(error = ?e, "Overlay build failed");
                    events.error(e);
                    state_handle.lock().end_session();
                    events.phase_changed(PatcherPhase::Idle);
                    return;
                }
            };

            force_rebuild = false;
            library_inner.record_overlay_build(&config_snapshot, build.outcome, &build.record);

            if stop_flag.load(Ordering::SeqCst) {
                tracing::info!("Stop requested after overlay build, exiting");
                state_handle.lock().end_session();
                events.phase_changed(PatcherPhase::Idle);
                return;
            }

            let overlay_root = build.overlay_root;
            let mut overlay_prefix = overlay_root.display().to_string();
            if !overlay_prefix.ends_with(std::path::MAIN_SEPARATOR) {
                overlay_prefix.push(std::path::MAIN_SEPARATOR);
            }

            if let Err(error) = helper_process.start_patching(&overlay_root) {
                tracing::error!(?error, "macOS process patcher rejected the overlay");
                events.error(error);
                state_handle.lock().end_session();
                events.phase_changed(PatcherPhase::Idle);
                return;
            }

            state_handle.lock().enter_patching(overlay_prefix);
            events.phase_changed(PatcherPhase::Patching);

            match run_process_patcher_loop(&helper_process, &stop_flag, &refresh, events.as_ref()) {
                Ok(SessionEnd::Refresh) => {
                    state_handle.lock().resume_building();
                    events.phase_changed(PatcherPhase::Building);
                }
                Ok(SessionEnd::Stopped) => break,
                Err(e) => {
                    tracing::error!(error = ?e, "macOS patcher error");
                    events.error(e);
                    break;
                }
            }
        }

        state_handle.lock().end_session();
        events.phase_changed(PatcherPhase::Idle);
        tracing::info!("macOS patcher thread exiting");
    }));

    Ok(())
}

fn run_process_patcher_loop(
    helper_process: &ProcessPatcherChild,
    stop_flag: &AtomicBool,
    refresh: &OverlayRefresh,
    events: &dyn PatcherEvents,
) -> AppResult<SessionEnd> {
    let end = wait_for_session_end(
        stop_flag,
        refresh,
        || events.overlay_deferred(),
        || {
            if !helper_process.is_running() {
                let log_tail = helper_process.read_log_tail();
                return Err(AppError::Other(format!(
                    "macOS process patcher broker exited unexpectedly. Recent helper log:\n{}",
                    log_tail
                )));
            }

            Ok(is_game_running())
        },
    )?;
    helper_process.stop_patching()?;
    Ok(end)
}

fn wait_for_session_end(
    stop_flag: &AtomicBool,
    refresh: &OverlayRefresh,
    mut overlay_deferred: impl FnMut(),
    mut poll_game: impl FnMut() -> AppResult<bool>,
) -> AppResult<SessionEnd> {
    loop {
        let game_running = poll_game()?;

        if stop_flag.load(Ordering::SeqCst) {
            tracing::info!("Stopping macOS process patcher");
            return Ok(SessionEnd::Stopped);
        }

        if refresh.is_due(Instant::now()) {
            if !game_running {
                return Ok(SessionEnd::Refresh);
            }

            if refresh.defer_to_game_end() {
                overlay_deferred();
            }
        }

        thread::sleep(POLL_INTERVAL);
    }
}

/// Pre-elevates the process patcher broker daemon if not already running.
pub fn prepare_process_patcher(app_handle: &AppHandle) -> AppResult<()> {
    let helper = resolve_process_patcher(app_handle)?;
    let _ = ensure_process_patcher_broker(app_handle, &helper)?;
    Ok(())
}

struct ProcessPatcherChild {
    pid: u32,
    log_file: PathBuf,
    socket_file: PathBuf,
}

impl ProcessPatcherChild {
    fn is_running(&self) -> bool {
        let process_alive = Command::new("/bin/ps")
            .arg("-p")
            .arg(self.pid.to_string())
            .arg("-o")
            .arg("command=")
            .output()
            .map(|output| {
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains(HELPER_NAME)
            })
            .unwrap_or(false);

        process_alive && send_broker_command(&self.socket_file, "ping").is_ok()
    }

    fn start_patching(&self, overlay_root: &Path) -> AppResult<()> {
        let response = send_broker_command(
            &self.socket_file,
            &format!("start {}", overlay_root.display()),
        )?;

        if response.starts_with("OK ") {
            Ok(())
        } else {
            Err(AppError::Other(format!(
                "macOS process patcher broker rejected start command: {}",
                response.trim()
            )))
        }
    }

    fn stop_patching(&self) -> AppResult<()> {
        let response = send_broker_command(&self.socket_file, "stop")?;
        if !response.starts_with("OK ") {
            return Err(AppError::Other(format!(
                "macOS process patcher broker rejected stop command: {}",
                response.trim()
            )));
        }

        Ok(())
    }

    fn read_log_tail(&self) -> String {
        let log = fs::read_to_string(&self.log_file).unwrap_or_default();
        let mut lines = log.lines().rev().take(30).collect::<Vec<_>>();
        lines.reverse();
        lines.join("\n")
    }
}

fn ensure_process_patcher_broker(
    app_handle: &AppHandle,
    helper: &Path,
) -> AppResult<ProcessPatcherChild> {
    let _start = BROKER_START.lock();

    let pid_file = process_patcher_pid_file(app_handle)?;
    let log_file = process_patcher_log_file(app_handle)?;
    let socket_file = process_patcher_socket_file(app_handle)?;

    if let Ok(pid) = read_pid_file(&pid_file) {
        let child = ProcessPatcherChild {
            pid,
            log_file: log_file.clone(),
            socket_file: socket_file.clone(),
        };

        if child.is_running() {
            let parent_pid = std::process::id();
            match send_broker_command(&socket_file, &format!("claim {}", parent_pid)) {
                Ok(resp) if resp.starts_with("OK ") => {
                    tracing::info!("Successfully claimed existing process patcher broker");
                    return Ok(child);
                }
                other => {
                    tracing::warn!(
                        "Failed to claim existing process patcher broker: {:?}",
                        other
                    );
                }
            }
        }
    }

    let _ = fs::remove_file(&pid_file);
    let _ = fs::remove_file(&socket_file);
    let _ = fs::remove_file(&log_file);

    spawn_elevated_process_patcher_broker(helper, &socket_file, &pid_file, &log_file)?;
    let pid = read_pid_file(&pid_file)?;
    let child = ProcessPatcherChild {
        pid,
        log_file,
        socket_file,
    };
    wait_for_broker_ready(&child)?;
    Ok(child)
}

fn spawn_elevated_process_patcher_broker(
    helper: &Path,
    socket_file: &Path,
    pid_file: &Path,
    log_file: &Path,
) -> AppResult<()> {
    let parent_pid = std::process::id();
    let shell_command = format!(
        "{} --parent-pid {} --broker-socket {} >> {} 2>&1 & printf %s $! > {}",
        shell_quote_path(helper),
        parent_pid,
        shell_quote_path(socket_file),
        shell_quote_path(log_file),
        shell_quote_path(pid_file),
    );
    let script = format!(
        "do shell script {} with administrator privileges",
        applescript_string(&shell_command)
    );

    let output = Command::new("osascript")
        .arg("-e")
        .arg(script)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| {
            AppError::Other(format!(
                "Failed to start elevated macOS process patcher {}: {}",
                helper.display(),
                e
            ))
        })?;

    if output.status.success() {
        Ok(())
    } else {
        Err(AppError::Other(format!(
            "Elevated macOS process patcher launch failed with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

fn read_pid_file(pid_file: &Path) -> AppResult<u32> {
    fs::read_to_string(pid_file)
        .map_err(|e| {
            AppError::Other(format!(
                "macOS process patcher did not write pid file {}: {}",
                pid_file.display(),
                e
            ))
        })?
        .trim()
        .parse::<u32>()
        .map_err(|e| AppError::Other(format!("Invalid macOS process patcher pid: {}", e)))
}

fn wait_for_broker_ready(child: &ProcessPatcherChild) -> AppResult<()> {
    let started = std::time::Instant::now();
    let mut last_error = None;

    while started.elapsed() < BROKER_START_TIMEOUT {
        match send_broker_command(&child.socket_file, "ping") {
            Ok(response) if response.starts_with("OK ") => return Ok(()),
            Ok(response) => {
                last_error = Some(format!("unexpected response: {}", response.trim()));
            }
            Err(e) => {
                last_error = Some(e.to_string());
            }
        }

        if !process_is_running(child.pid) {
            return Err(AppError::Other(format!(
                "macOS process patcher broker exited during startup. Recent helper log:\n{}",
                child.read_log_tail()
            )));
        }

        thread::sleep(Duration::from_millis(100));
    }

    Err(AppError::Other(format!(
        "Timed out waiting for macOS process patcher broker socket {}. Last error: {}. Recent helper log:\n{}",
        child.socket_file.display(),
        last_error.unwrap_or_else(|| "<none>".to_string()),
        child.read_log_tail()
    )))
}

fn process_is_running(pid: u32) -> bool {
    Command::new("/bin/ps")
        .arg("-p")
        .arg(pid.to_string())
        .arg("-o")
        .arg("command=")
        .output()
        .map(|output| {
            output.status.success() && String::from_utf8_lossy(&output.stdout).contains(HELPER_NAME)
        })
        .unwrap_or(false)
}

fn send_broker_command(socket_file: &Path, command: &str) -> AppResult<String> {
    let mut stream = UnixStream::connect(socket_file).map_err(|e| {
        AppError::Other(format!(
            "Failed to connect to macOS process patcher broker {}: {}",
            socket_file.display(),
            e
        ))
    })?;

    stream.set_read_timeout(Some(BROKER_CONNECT_TIMEOUT))?;
    stream.set_write_timeout(Some(BROKER_CONNECT_TIMEOUT))?;
    stream.write_all(command.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.shutdown(std::net::Shutdown::Write)?;

    let mut response = String::new();
    stream.read_to_string(&mut response)?;

    if response.is_empty() {
        return Err(AppError::Other(
            "macOS process patcher broker returned an empty response".to_string(),
        ));
    }

    Ok(response)
}

fn process_patcher_pid_file(app_handle: &AppHandle) -> AppResult<PathBuf> {
    Ok(process_patcher_helper_dir(app_handle)?.join(HELPER_PID_FILE))
}

fn process_patcher_log_file(app_handle: &AppHandle) -> AppResult<PathBuf> {
    Ok(process_patcher_helper_dir(app_handle)?.join(HELPER_LOG_FILE))
}

fn process_patcher_socket_file(app_handle: &AppHandle) -> AppResult<PathBuf> {
    Ok(process_patcher_helper_dir(app_handle)?.join(HELPER_SOCKET_FILE))
}

fn process_patcher_helper_dir(app_handle: &AppHandle) -> AppResult<PathBuf> {
    let dir = app_handle
        .path()
        .app_cache_dir()
        .map_err(|e| AppError::Other(format!("Failed to resolve app cache directory: {}", e)))?
        .join("helpers");

    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn shell_quote_path(path: &Path) -> String {
    shell_quote(&path.display().to_string())
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn applescript_string(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn resolve_process_patcher(app_handle: &AppHandle) -> AppResult<PathBuf> {
    if let Some(path) = extract_bundled_process_patcher(app_handle)? {
        return Ok(path);
    }

    let mut candidates = Vec::new();
    if let Ok(resource_dir) = app_handle.path().resource_dir() {
        candidates.push(resource_dir.join(HELPER_NAME));
        candidates.push(resource_dir.join("macos").join(HELPER_NAME));
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(HELPER_NAME));
        }
    }

    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../tools/macos-process-patcher")
            .join(HELPER_NAME),
    );

    for candidate in &candidates {
        if candidate.is_file() {
            return Ok(candidate.clone());
        }
    }

    Err(AppError::Other(format!(
        "macOS process patcher helper not found. Build it with `clang++` in tools/macos-process-patcher, then try again. Checked:\n - {}",
        candidates
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n - ")
    )))
}

#[cfg(ltk_macos_process_patcher_bundled)]
fn extract_bundled_process_patcher(app_handle: &AppHandle) -> AppResult<Option<PathBuf>> {
    if BUNDLED_PROCESS_PATCHER.is_empty() {
        return Ok(None);
    }

    let dir = app_handle
        .path()
        .app_cache_dir()
        .map_err(|e| AppError::Other(format!("Failed to resolve app cache directory: {}", e)))?
        .join("helpers");

    fs::create_dir_all(&dir)?;
    let path = dir.join(HELPER_NAME);

    let needs_write = fs::read(&path)
        .map(|current| current != BUNDLED_PROCESS_PATCHER)
        .unwrap_or(true);

    if needs_write {
        fs::write(&path, BUNDLED_PROCESS_PATCHER)?;
        let mut perms = fs::metadata(&path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms)?;
    }

    Ok(Some(path))
}

#[cfg(not(ltk_macos_process_patcher_bundled))]
fn extract_bundled_process_patcher(_app_handle: &AppHandle) -> AppResult<Option<PathBuf>> {
    Ok(None)
}

#[cfg(test)]
mod tests;
