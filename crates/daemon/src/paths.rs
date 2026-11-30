//! Filesystem locations used by the daemon.
//!
//! Everything lives under a single run directory so the systemd unit only has
//! to grant write access there.

use std::path::{Path, PathBuf};

/// Environment variable overriding the runtime directory.
pub const RUN_DIR_ENV: &str = "DELULU_VPN_RUN_DIR";
/// Environment variable overriding the sing-box binary.
pub const SING_BOX_ENV: &str = "DELULU_VPN_SING_BOX";

const DEFAULT_RUN_DIR: &str = "/run/delulu-vpn";
const SYSTEM_SING_BOX: &str = "/usr/lib/delulu-vpn/sing-box";

/// Resolved paths for one daemon instance.
#[derive(Debug, Clone)]
pub struct Paths {
    run_dir: PathBuf,
    sing_box: PathBuf,
}

impl Paths {
    /// Resolve paths from the environment, falling back to system defaults.
    pub fn from_env() -> Self {
        let run_dir = std::env::var_os(RUN_DIR_ENV)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_RUN_DIR));
        let sing_box = std::env::var_os(SING_BOX_ENV)
            .map(PathBuf::from)
            .unwrap_or_else(default_sing_box);
        Self { run_dir, sing_box }
    }

    /// Runtime directory (`/run/delulu-vpn` by default).
    pub fn run_dir(&self) -> &Path {
        &self.run_dir
    }

    /// The sing-box binary.
    pub fn sing_box(&self) -> &Path {
        &self.sing_box
    }

    /// The validated sing-box configuration handed to the child process.
    pub fn config_file(&self) -> PathBuf {
        self.run_dir.join("config.json")
    }
}

fn default_sing_box() -> PathBuf {
    let system = PathBuf::from(SYSTEM_SING_BOX);
    if system.exists() {
        return system;
    }
    // Development fallback: <workspace>/resources/bin/sing-box.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("resources/bin/sing-box")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_file_lives_in_run_dir() {
        let paths = Paths {
            run_dir: PathBuf::from("/tmp/delulu-test"),
            sing_box: PathBuf::from("/bin/true"),
        };
        assert_eq!(
            paths.config_file(),
            PathBuf::from("/tmp/delulu-test/config.json")
        );
    }
}
