//! Polkit authorization for the daemon's privileged methods.
//!
//! The daemon never trusts the caller's claim of identity: the caller's unique
//! bus name is resolved to a pid through the bus daemon, the process start time
//! is read from `/proc`, and both are handed to polkit as a `unix-process`
//! subject. If polkit is unreachable the request is denied — there is no
//! fail-open path.

use std::collections::HashMap;

use zbus::zvariant::Value;
use zbus::Connection;

/// Polkit action guarding `Connect`, `Reload`, `Disconnect`, `SetKillSwitch`.
pub const POLKIT_ACTION: &str = "org.delulu.vpn.manage";

const SERVICE: &str = "org.freedesktop.PolicyKit1";
const PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
const INTERFACE: &str = "org.freedesktop.PolicyKit1.Authority";

/// Ask polkit whether `pid` (started at `start_time` ticks) may run `action`.
///
/// Returns `Ok(true)` only for an explicit authorization. Failures are
/// reported as `Err` so callers can deny and log.
pub async fn check_authorization(
    connection: &Connection,
    action: &str,
    pid: u32,
    start_time: u64,
) -> Result<bool, String> {
    let proxy = zbus::Proxy::new(connection, SERVICE, PATH, INTERFACE)
        .await
        .map_err(|err| format!("polkit is unavailable: {err}"))?;

    let mut subject_details: HashMap<&str, Value<'static>> = HashMap::new();
    subject_details.insert("pid", Value::U32(pid));
    subject_details.insert("start-time", Value::U64(start_time));
    let subject = ("unix-process", subject_details);
    let details: HashMap<&str, &str> = HashMap::new();
    // Flag 1 == AllowUserInteraction, empty cancellation id.
    let arguments = (subject, action, details, 1u32, "");

    // CheckAuthorization -> (is_authorized, is_challenge, details)
    let reply: (bool, bool, HashMap<String, String>) = proxy
        .call("CheckAuthorization", &arguments)
        .await
        .map_err(|err| format!("polkit CheckAuthorization failed: {err}"))?;

    Ok(reply.0)
}

/// Resolve a unique bus name to the owning pid via the bus daemon.
pub async fn caller_pid(connection: &Connection, sender: &str) -> Result<u32, String> {
    let bus = zbus::Proxy::new(
        connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .await
    .map_err(|err| format!("cannot reach the bus daemon: {err}"))?;
    bus.call("GetConnectionUnixProcessID", &(sender,))
        .await
        .map_err(|err| format!("cannot resolve caller pid: {err}"))
}

/// Read field 22 (`starttime`) from `/proc/<pid>/stat`.
pub fn process_start_time(pid: u32) -> Result<u64, String> {
    let path = format!("/proc/{pid}/stat");
    let stat =
        std::fs::read_to_string(&path).map_err(|err| format!("cannot read {path}: {err}"))?;
    // Field 2 (comm) may contain spaces and parentheses, so split after the
    // last ')' and count from field 3 (state).
    let after_comm = stat
        .rsplit_once(')')
        .map(|(_, rest)| rest)
        .ok_or_else(|| format!("malformed {path}"))?;
    after_comm
        .split_whitespace()
        .nth(19)
        .ok_or_else(|| format!("{path} has no start time"))?
        .parse::<u64>()
        .map_err(|err| format!("bad start time in {path}: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_time_parses_current_process() {
        let pid = std::process::id();
        let start = process_start_time(pid).expect("own start time is readable");
        assert!(start > 0);
    }

    #[test]
    fn missing_process_is_denied() {
        assert!(process_start_time(u32::MAX).is_err());
    }
}
