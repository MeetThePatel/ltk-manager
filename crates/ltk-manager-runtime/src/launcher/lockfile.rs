//! Reading the League Client lockfile.

use std::path::Path;

use fs_err as fs;

/// Where the League client listens, as its lockfile names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lockfile {
    pub port: u16,
    pub password: String,
}

/// The port and password a lockfile's `content` names.
pub fn parse_lockfile(content: &str) -> Option<Lockfile> {
    let parts: Vec<&str> = content.trim().split(':').collect();

    let (port, password) = match parts.len() {
        4 => (parts[1], parts[2]),
        5 => (parts[2], parts[3]),
        n if n > 5 => {
            tracing::warn!("Lockfile has {} parts, reading it as the 5-part format", n);
            (parts[2], parts[3])
        }
        n => {
            tracing::warn!("Invalid lockfile format: {} parts", n);
            return None;
        }
    };

    let port = port.parse::<u16>().ok()?;
    tracing::debug!("Parsed lockfile ({} parts): port={}", parts.len(), port);

    Some(Lockfile {
        port,
        password: password.to_owned(),
    })
}

/// Find and read the lockfile at `league_path` or standard adjacent locations.
pub fn find_lockfile(league_path: &Path) -> Option<Lockfile> {
    let direct = league_path.join("lockfile");
    if let Some(lockfile) = read_lockfile_at(&direct) {
        return Some(lockfile);
    }

    if let Some(parent) = league_path.parent() {
        let parent_lockfile = parent.join("lockfile");
        if let Some(lockfile) = read_lockfile_at(&parent_lockfile) {
            return Some(lockfile);
        }
    }

    let mac_candidates = [
        league_path.join("Contents").join("LoL").join("lockfile"),
        league_path
            .join("LeagueClient.app")
            .join("Contents")
            .join("LoL")
            .join("lockfile"),
    ];
    for path in mac_candidates {
        if let Some(lockfile) = read_lockfile_at(&path) {
            return Some(lockfile);
        }
    }

    None
}

fn read_lockfile_at(path: &Path) -> Option<Lockfile> {
    let content = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            tracing::debug!("Could not read lockfile at {:?}: {}", path, e);
            return None;
        }
    };

    parse_lockfile(&content)
}

#[cfg(test)]
mod tests;
