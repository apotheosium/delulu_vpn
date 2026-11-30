//! nftables kill switch.
//!
//! The ruleset is generated as a pure string so it can be unit tested without
//! root privileges. While active, all host output is dropped except loopback,
//! established flows, the local resolver, DHCP and the proxy server itself.
//! That makes a leaked tunnel fail closed instead of falling back to the
//! physical interface.

use std::process::Stdio;

use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::{timeout, Duration};

const TABLE: &str = "inet delulu_ks";
const NFT_TIMEOUT: Duration = Duration::from_secs(10);

/// Render the complete nft script for the kill switch.
///
/// `allowed` contains addresses that must stay reachable: the proxy server and
/// any local DNS resolver that is not the system stub. `tun_interface` is the
/// sing-box TUN device — traffic routed into it must never be dropped, it is
/// the tunnel itself.
///
/// The output is deterministic: allow rules are emitted in input order and the
/// chain always ends with an unconditional drop.
pub fn kill_switch_ruleset(allowed: &[String], tun_interface: &str) -> String {
    let mut script = String::with_capacity(512);
    // `table` + `delete` makes the script idempotent whether or not the table
    // already exists.
    script.push_str("table ");
    script.push_str(TABLE);
    script.push('\n');
    script.push_str("delete table ");
    script.push_str(TABLE);
    script.push('\n');
    script.push_str("table ");
    script.push_str(TABLE);
    script.push_str(" {\n");
    script.push_str("\tchain output {\n");
    script.push_str("\t\ttype filter hook output priority 0; policy accept;\n");
    script.push_str("\t\toifname \"lo\" accept\n");
    // sing-box marks every socket it creates (0x80000/0xff0000) so its own
    // outbound traffic skips the policy route back into the tunnel. Allowing
    // that mark lets `direct` rules and the local DNS resolver work without
    // opening the firewall to the internet: only a process with
    // CAP_NET_ADMIN can set the mark, and that is the daemon's child.
    // `meta mark and MASK == VALUE` is nft's bitwise form; a `value/mask`
    // literal is parsed as a CIDR prefix and rejected.
    script.push_str("\t\tmeta mark and 0xff0000 == 0x80000 accept\n");
    script.push_str("\t\toifname \"");
    script.push_str(tun_interface);
    script.push_str("\" accept\n");
    script.push_str("\t\tct state established,related accept\n");
    script.push_str("\t\tip daddr 127.0.0.53 accept\n");
    // Local networks and Tailscale/CGNAT stay reachable; the tunnel itself and
    // the proxy server are handled below.
    script.push_str("\t\tip daddr { 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 169.254.0.0/16, 100.64.0.0/10 } accept\n");
    script.push_str("\t\tip6 daddr { fc00::/7, fe80::/10 } accept\n");
    script.push_str("\t\tudp dport { 67, 68 } accept\n");
    for addr in allowed {
        let addr = addr.trim();
        if addr.is_empty() {
            continue;
        }
        if addr.contains(':') {
            script.push_str("\t\tip6 daddr ");
        } else {
            script.push_str("\t\tip daddr ");
        }
        script.push_str(addr);
        script.push_str(" accept\n");
    }
    script.push_str("\t\tdrop\n");
    script.push_str("\t}\n");
    script.push_str("}\n");
    script
}

/// Install the kill switch with the given allowed addresses.
pub async fn apply(allowed: &[String], tun_interface: &str) -> Result<(), String> {
    let script = kill_switch_ruleset(allowed, tun_interface);
    run_script(&script).await
}

/// Remove the kill switch table. Missing table counts as success.
pub async fn clear() -> Result<(), String> {
    let mut child = Command::new("nft")
        .args(["delete", "table", TABLE])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| format!("cannot run nft: {err}"))?;

    let status = match timeout(NFT_TIMEOUT, child.wait()).await {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => return Err(format!("nft wait failed: {err}")),
        Err(_) => {
            let _ = child.start_kill();
            return Err("nft timed out after 10s".to_string());
        }
    };
    // A missing table yields a non-zero exit code; that is not an error here.
    let _ = status;
    Ok(())
}

async fn run_script(script: &str) -> Result<(), String> {
    let mut child = Command::new("nft")
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| format!("cannot run nft: {err}"))?;

    let Some(mut stdin) = child.stdin.take() else {
        return Err("nft stdin is unavailable".to_string());
    };
    if let Err(err) = stdin.write_all(script.as_bytes()).await {
        return Err(format!("cannot write nft ruleset: {err}"));
    }
    drop(stdin);

    let output = match timeout(NFT_TIMEOUT, child.wait_with_output()).await {
        Ok(Ok(output)) => output,
        Ok(Err(err)) => return Err(format!("nft failed: {err}")),
        // Dropping the future (and the child, via kill_on_drop) stops nft.
        Err(_) => return Err("nft timed out after 10s".to_string()),
    };
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "nft rejected the ruleset: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruleset_contains_allow_entries_and_ends_with_drop() {
        let rules = kill_switch_ruleset(
            &["203.0.113.7".to_string(), "2001:db8::7".to_string()],
            "delulu0",
        );
        assert!(rules.contains("oifname \"lo\" accept"));
        assert!(rules.contains("oifname \"delulu0\" accept"));
        assert!(rules.contains("ct state established,related accept"));
        // sing-box's own sockets must survive, otherwise `direct` rules and
        // the local resolver are dropped by the kill switch.
        assert!(rules.contains("meta mark and 0xff0000 == 0x80000 accept"));
        assert!(rules.contains("ip daddr 127.0.0.53 accept"));
        assert!(rules.contains("udp dport { 67, 68 } accept"));
        assert!(rules.contains("ip daddr 203.0.113.7 accept"));
        assert!(rules.contains("ip6 daddr 2001:db8::7 accept"));
        let last_rule = rules
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty() && *line != "}");
        assert_eq!(last_rule, Some("drop"));
        assert!(rules.starts_with("table inet delulu_ks\ndelete table inet delulu_ks\n"));
    }

    #[test]
    fn ruleset_is_deterministic() {
        let allowed = vec!["198.51.100.1".to_string()];
        assert_eq!(
            kill_switch_ruleset(&allowed, "delulu0"),
            kill_switch_ruleset(&allowed, "delulu0")
        );
    }

    #[test]
    fn ruleset_escapes_nothing_but_uses_the_given_interface() {
        let rules = kill_switch_ruleset(&[], "tun9");
        assert!(rules.contains("oifname \"tun9\" accept"));
        // TUN traffic is accepted before the unconditional drop.
        let tun = rules.find("oifname \"tun9\" accept").unwrap();
        let drop = rules.rfind("\t\tdrop").unwrap();
        assert!(tun < drop);
    }
}
