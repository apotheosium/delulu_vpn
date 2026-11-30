//! Child-process lifecycle for sing-box plus the pure state machine around it.
//!
//! The daemon never shells out to sing-box without a validated config file:
//! every start is preceded by `sing-box check`. Restarts after an unexpected
//! exit are exponential with a five-attempt cap.

use std::net::IpAddr;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::time::{sleep, timeout, Duration, Instant};

use crate::firewall;
use crate::paths::Paths;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);
const READY_TIMEOUT: Duration = Duration::from_secs(5);
const READY_POLL_INTERVAL: Duration = Duration::from_millis(100);
const STOP_TIMEOUT: Duration = Duration::from_secs(3);

/// Maximum number of automatic restart attempts after a crash.
pub const MAX_RESTART_ATTEMPTS: u32 = 5;
/// Upper bound for a single restart delay.
pub const MAX_BACKOFF: Duration = Duration::from_secs(30);

/// Errors surfaced to the D-Bus layer.
#[derive(Debug, Error)]
pub enum SuperError {
    #[error("{0}")]
    Config(String),
    #[error("sing-box check failed: {0}")]
    Check(String),
    #[error("{0}")]
    Spawn(String),
    #[error("{0}")]
    KillSwitch(String),
    #[error("{0}")]
    Io(String),
}

/// Public state strings used on the bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Disconnected,
    Connecting,
    Connected,
    Stopping,
    Error,
}

impl State {
    /// Wire representation (`org.delulu.vpn.Manager` state argument).
    pub fn as_str(self) -> &'static str {
        match self {
            State::Disconnected => "disconnected",
            State::Connecting => "connecting",
            State::Connected => "connected",
            State::Stopping => "stopping",
            State::Error => "error",
        }
    }

    /// A connect request starts here.
    pub fn on_connect(self) -> Self {
        State::Connecting
    }

    /// The child is up and the Clash API answered.
    pub fn on_ready(self) -> Self {
        State::Connected
    }

    /// A disconnect request starts here.
    pub fn on_stop_requested(self) -> Self {
        State::Stopping
    }

    /// The child has exited and the firewall has been cleaned up.
    pub fn on_stopped(self) -> Self {
        State::Disconnected
    }

    /// Any failed validation, spawn or probe lands here.
    pub fn on_failure(self) -> Self {
        State::Error
    }
}

/// Delay before restart attempt `attempt` (1-based): 1s, 2s, 4s, 8s, 16s,
/// then capped at 30s.
pub fn backoff_delay(attempt: u32) -> Duration {
    let exponent = attempt.saturating_sub(1).min(5);
    let secs = 1u64 << exponent;
    Duration::from_secs(secs.min(MAX_BACKOFF.as_secs()))
}

/// The proxy outbound address extracted from the config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyServer {
    Ip(IpAddr),
    Hostname(String),
}

/// The parts of a sing-box config the daemon needs at runtime.
#[derive(Debug, Clone)]
pub struct ConfigSpec {
    proxy: ProxyServer,
    clash_port: u16,
    clash_secret: String,
    tun_interface: String,
    /// Local resolvers from `dns.servers[tag=dns-local]` that are not the
    /// system stub; the kill switch must keep them reachable.
    local_dns: Vec<String>,
}

impl ConfigSpec {
    /// Addresses permitted by the kill switch: the proxy server plus any
    /// explicit local DNS resolver. A hostname is fine for the tunnel, but the
    /// firewall cannot resolve it safely, so enabling the kill switch with a
    /// hostname is a hard error.
    pub fn allowed_ips(&self) -> Result<Vec<String>, SuperError> {
        let mut allowed = match &self.proxy {
            ProxyServer::Ip(ip) => vec![ip.to_string()],
            ProxyServer::Hostname(host) => {
                return Err(SuperError::Config(format!(
                "kill switch requires the proxy server to be an IP address, got hostname `{host}`"
            )))
            }
        };
        allowed.extend(self.local_dns.iter().cloned());
        Ok(allowed)
    }

    /// TUN device name, always accepted by the kill switch.
    pub fn tun_interface(&self) -> &str {
        &self.tun_interface
    }
}

/// Parse and validate the subset of the config the daemon relies on.
pub fn parse_config(json: &str) -> Result<ConfigSpec, SuperError> {
    let root: Value = serde_json::from_str(json)
        .map_err(|err| SuperError::Config(format!("invalid config JSON: {err}")))?;
    let object = root
        .as_object()
        .ok_or_else(|| SuperError::Config("config JSON must be an object".to_string()))?;

    let outbounds = object
        .get("outbounds")
        .and_then(Value::as_array)
        .ok_or_else(|| SuperError::Config("missing `outbounds` array".to_string()))?;
    let proxy = outbounds
        .iter()
        .find(|outbound| {
            outbound.get("tag").and_then(Value::as_str) == Some(delulu_core::config::PROXY_TAG)
        })
        .ok_or_else(|| SuperError::Config("missing outbound with tag `proxy`".to_string()))?;
    let server = proxy
        .get("server")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|server| !server.is_empty())
        .ok_or_else(|| SuperError::Config("missing `outbounds[tag=proxy].server`".to_string()))?;
    let proxy_server = match parse_ip(server) {
        Some(ip) => ProxyServer::Ip(ip),
        None => ProxyServer::Hostname(server.to_string()),
    };

    let clash = object
        .get("experimental")
        .and_then(|value| value.get("clash_api"))
        .ok_or_else(|| {
            SuperError::Config("missing `experimental.clash_api` (readiness probe)".to_string())
        })?;
    let controller = clash
        .get("external_controller")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            SuperError::Config("missing `experimental.clash_api.external_controller`".to_string())
        })?;
    let clash_port = controller
        .rsplit_once(':')
        .and_then(|(_, port)| port.parse::<u16>().ok())
        .ok_or_else(|| {
            SuperError::Config(format!("invalid clash external controller `{controller}`"))
        })?;
    let clash_secret = clash
        .get("secret")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    let tun_interface = object
        .get("inbounds")
        .and_then(Value::as_array)
        .and_then(|inbounds| {
            inbounds
                .iter()
                .find(|inbound| inbound.get("type").and_then(Value::as_str) == Some("tun"))
        })
        .and_then(|tun| tun.get("interface_name").and_then(Value::as_str))
        .unwrap_or(delulu_core::config::TUN_INTERFACE)
        .to_string();

    let local_dns = object
        .get("dns")
        .and_then(|dns| dns.get("servers"))
        .and_then(Value::as_array)
        .map(|servers| {
            servers
                .iter()
                .filter(|server| {
                    server.get("tag").and_then(Value::as_str)
                        == Some(delulu_core::config::DNS_LOCAL_TAG)
                })
                .filter_map(|server| server.get("server").and_then(Value::as_str))
                .filter(|server| parse_ip(server).is_some())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    Ok(ConfigSpec {
        proxy: proxy_server,
        clash_port,
        clash_secret,
        tun_interface,
        local_dns,
    })
}

fn parse_ip(value: &str) -> Option<IpAddr> {
    let trimmed = value.trim_matches(|c| c == '[' || c == ']');
    trimmed.parse().ok()
}

/// Runtime supervisor. All mutations happen under one async mutex.
pub struct Supervisor {
    paths: Paths,
    state: State,
    pid: Option<u32>,
    since: u64,
    last_error: String,
    child: Option<Child>,
    spec: Option<ConfigSpec>,
    kill_switch: bool,
    desired_running: bool,
    restart_attempts: u32,
}

impl Supervisor {
    /// A fresh supervisor in `disconnected`.
    pub fn new(paths: Paths) -> Self {
        Self {
            paths,
            state: State::Disconnected,
            pid: None,
            since: now_unix(),
            last_error: String::new(),
            child: None,
            spec: None,
            kill_switch: false,
            desired_running: false,
            restart_attempts: 0,
        }
    }

    /// Current state.
    pub fn state(&self) -> State {
        self.state
    }

    /// Current sing-box pid, or 0 when stopped.
    pub fn pid(&self) -> u32 {
        self.pid.unwrap_or(0)
    }

    /// Human readable description of the last failure.
    pub fn last_error(&self) -> &str {
        &self.last_error
    }

    /// `(state, pid, since, last_error)` for `Status`.
    pub fn status(&self) -> (String, u32, u64, String) {
        (
            self.state.as_str().to_string(),
            self.pid(),
            self.since,
            self.last_error.clone(),
        )
    }

    /// Write, check and start a new tunnel.
    pub async fn connect(&mut self, json: &str, kill_switch: bool) -> Result<State, SuperError> {
        let spec = parse_config(json)?;
        if kill_switch {
            spec.allowed_ips()?;
        }
        self.write_config(json)?;
        if let Err(err) = self.check_config().await {
            if self.child.is_none() {
                self.state = self.state.on_failure();
                self.since = now_unix();
                self.last_error = err.to_string();
            }
            return Err(err);
        }

        self.stop_child().await;
        if self.kill_switch && !kill_switch {
            // Drop rules left over from the previous session before starting
            // an unprotected tunnel.
            firewall::clear().await.map_err(SuperError::KillSwitch)?;
        }
        self.state = self.state.on_connect();
        self.since = now_unix();
        self.last_error.clear();
        self.spec = Some(spec);
        self.kill_switch = kill_switch;
        self.restart_attempts = 0;

        self.spawn()?;
        if let Err(err) = self.probe().await {
            self.fail(&err.to_string()).await;
            return Err(err);
        }
        self.mark_connected();

        if self.kill_switch {
            if let Err(err) = self.apply_kill_switch().await {
                self.fail(&err.to_string()).await;
                return Err(err);
            }
        }
        Ok(self.state)
    }

    /// Replace the config. A failed check leaves the running tunnel untouched.
    pub async fn reload(&mut self, json: &str) -> Result<State, SuperError> {
        let spec = parse_config(json)?;
        let was_running = self.child.is_some();
        if was_running && self.kill_switch {
            spec.allowed_ips()?;
        }
        self.write_config(json)?;
        if let Err(err) = self.check_config().await {
            if !was_running {
                self.state = self.state.on_failure();
                self.since = now_unix();
                self.last_error = err.to_string();
            }
            return Err(err);
        }

        if !was_running {
            self.spec = Some(spec);
            return Ok(self.state);
        }

        self.state = self.state.on_connect();
        self.since = now_unix();
        self.last_error.clear();
        self.spec = Some(spec);
        self.restart_attempts = 0;

        self.stop_child().await;
        self.spawn()?;
        if let Err(err) = self.probe().await {
            self.fail(&err.to_string()).await;
            return Err(err);
        }
        self.mark_connected();

        if self.kill_switch {
            if let Err(err) = self.apply_kill_switch().await {
                self.fail(&err.to_string()).await;
                return Err(err);
            }
        }
        Ok(self.state)
    }

    /// Stop sing-box and remove the kill switch.
    pub async fn disconnect(&mut self) -> Result<State, SuperError> {
        self.state = self.state.on_stop_requested();
        self.since = now_unix();
        self.desired_running = false;
        self.stop_child().await;
        // Clear unconditionally: a previous daemon crash may have left the
        // table behind even when our in-memory flag says it is off.
        firewall::clear().await.map_err(SuperError::KillSwitch)?;
        self.kill_switch = false;
        self.state = self.state.on_stopped();
        self.since = now_unix();
        self.restart_attempts = 0;
        Ok(self.state)
    }

    /// Toggle the kill switch. Enabling while disconnected only records intent.
    pub async fn set_kill_switch(&mut self, enabled: bool) -> Result<State, SuperError> {
        if enabled {
            let (allowed, tun_interface) = match &self.spec {
                Some(spec) => (spec.allowed_ips()?, spec.tun_interface().to_string()),
                None => {
                    return Err(SuperError::Config(
                        "connect before enabling the kill switch".to_string(),
                    ))
                }
            };
            if self.state == State::Connected {
                firewall::apply(&allowed, &tun_interface)
                    .await
                    .map_err(SuperError::KillSwitch)?;
            }
            self.kill_switch = true;
        } else {
            // Idempotent: also removes a table left behind by a crash.
            firewall::clear().await.map_err(SuperError::KillSwitch)?;
            self.kill_switch = false;
        }
        Ok(self.state)
    }

    /// Called periodically by the monitor. Returns the restart attempt number
    /// when the child exited unexpectedly and a retry is due.
    pub fn next_restart(&mut self) -> Option<u32> {
        if !self.desired_running {
            return None;
        }
        let exited = match self.child.as_mut() {
            Some(child) => matches!(child.try_wait(), Ok(Some(_))),
            None => true,
        };
        if !exited {
            return None;
        }
        self.child = None;
        self.pid = None;

        if self.restart_attempts >= MAX_RESTART_ATTEMPTS {
            self.state = self.state.on_failure();
            self.last_error =
                "sing-box exited repeatedly; giving up after 5 restart attempts".to_string();
            self.desired_running = false;
            self.since = now_unix();
            return None;
        }
        self.restart_attempts += 1;
        self.state = self.state.on_connect();
        self.since = now_unix();
        Some(self.restart_attempts)
    }

    /// Perform one restart attempt after the backoff has elapsed.
    pub async fn restart(&mut self) -> Result<State, SuperError> {
        if !self.desired_running || self.spec.is_none() {
            return Ok(self.state);
        }
        // Every start goes through `sing-box check`, including restarts.
        self.check_config().await?;
        self.spawn()?;
        if let Err(err) = self.probe().await {
            self.fail(&err.to_string()).await;
            return Err(err);
        }
        self.mark_connected();
        if self.kill_switch {
            if let Err(err) = self.apply_kill_switch().await {
                self.fail(&err.to_string()).await;
                return Err(err);
            }
        }
        Ok(self.state)
    }

    fn mark_connected(&mut self) {
        self.state = self.state.on_ready();
        self.since = now_unix();
        self.last_error.clear();
        self.desired_running = true;
        self.restart_attempts = 0;
    }

    async fn fail(&mut self, message: &str) {
        self.last_error = message.to_string();
        self.state = self.state.on_failure();
        self.since = now_unix();
        self.desired_running = false;
        self.stop_child().await;
        if self.kill_switch {
            if let Err(err) = firewall::clear().await {
                eprintln!("[{}] kill switch cleanup failed: {err}", timestamp());
            }
        }
    }

    async fn apply_kill_switch(&mut self) -> Result<(), SuperError> {
        let Some(spec) = &self.spec else {
            return Err(SuperError::Config("no active config".to_string()));
        };
        let allowed = spec.allowed_ips()?;
        firewall::apply(&allowed, spec.tun_interface())
            .await
            .map_err(SuperError::KillSwitch)
    }

    fn write_config(&self, json: &str) -> Result<(), SuperError> {
        std::fs::create_dir_all(self.paths.run_dir()).map_err(|err| {
            SuperError::Io(format!(
                "cannot create {}: {err}",
                self.paths.run_dir().display()
            ))
        })?;
        set_mode(self.paths.run_dir(), 0o750)?;

        let path = self.paths.config_file();
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&path)
            .map_err(|err| SuperError::Io(format!("cannot write {}: {err}", path.display())))?;
        set_mode(&path, 0o600)?;
        std::io::Write::write_all(&mut file, json.as_bytes())
            .map_err(|err| SuperError::Io(format!("cannot write {}: {err}", path.display())))?;
        file.sync_all()
            .map_err(|err| SuperError::Io(format!("cannot sync {}: {err}", path.display())))?;
        Ok(())
    }

    async fn check_config(&self) -> Result<(), SuperError> {
        let mut command = Command::new(self.paths.sing_box());
        command
            .arg("check")
            .arg("-c")
            .arg(self.paths.config_file())
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true);
        let output = match timeout(COMMAND_TIMEOUT, command.output()).await {
            Ok(Ok(output)) => output,
            Ok(Err(err)) => return Err(SuperError::Check(format!("cannot run sing-box: {err}"))),
            Err(_) => {
                return Err(SuperError::Check(
                    "sing-box check timed out after 10s".to_string(),
                ))
            }
        };
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(SuperError::Check(stderr.trim().to_string()))
        }
    }

    fn spawn(&mut self) -> Result<(), SuperError> {
        let child = Command::new(self.paths.sing_box())
            .arg("run")
            .arg("-c")
            .arg(self.paths.config_file())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::inherit())
            .stderr(std::process::Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .map_err(|err| SuperError::Spawn(format!("cannot start sing-box: {err}")))?;
        self.pid = child.id();
        self.child = Some(child);
        Ok(())
    }

    async fn probe(&self) -> Result<(), SuperError> {
        let Some(spec) = &self.spec else {
            return Err(SuperError::Config("no active config".to_string()));
        };
        let deadline = Instant::now() + READY_TIMEOUT;
        let mut last = String::from("no attempt");
        while Instant::now() < deadline {
            match probe_once(spec).await {
                Ok(()) => return Ok(()),
                Err(err) => last = err,
            }
            sleep(READY_POLL_INTERVAL).await;
        }
        Err(SuperError::Io(format!(
            "sing-box did not become ready: {last}"
        )))
    }

    async fn stop_child(&mut self) {
        let Some(mut child) = self.child.take() else {
            self.pid = None;
            return;
        };
        if let Some(pid) = child.id() {
            let _ = Command::new("kill")
                .arg("-TERM")
                .arg(pid.to_string())
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .await;
            if timeout(STOP_TIMEOUT, child.wait()).await.is_err() {
                let _ = child.start_kill();
                let _ = child.wait().await;
            }
        } else {
            let _ = child.wait().await;
        }
        self.pid = None;
    }
}

async fn probe_once(spec: &ConfigSpec) -> Result<(), String> {
    let address = format!("127.0.0.1:{}", spec.clash_port);
    let stream = timeout(READY_POLL_INTERVAL, TcpStream::connect(&address))
        .await
        .map_err(|_| "connect timed out".to_string())?
        .map_err(|err| format!("connect {address}: {err}"))?;
    let mut stream = stream;
    let auth = if spec.clash_secret.is_empty() {
        String::new()
    } else {
        format!("Authorization: Bearer {}\r\n", spec.clash_secret)
    };
    let request =
        format!("GET /version HTTP/1.1\r\nHost: {address}\r\n{auth}Connection: close\r\n\r\n");
    timeout(READY_POLL_INTERVAL, stream.write_all(request.as_bytes()))
        .await
        .map_err(|_| "write timed out".to_string())?
        .map_err(|err| format!("write: {err}"))?;

    let mut response = Vec::with_capacity(256);
    let read = timeout(READY_POLL_INTERVAL, stream.read_to_end(&mut response)).await;
    match read {
        Ok(Ok(_)) => {}
        Ok(Err(err)) => return Err(format!("read: {err}")),
        Err(_) => return Err("read timed out".to_string()),
    }
    let text = String::from_utf8_lossy(&response);
    if text.starts_with("HTTP/1.1 200") || text.starts_with("HTTP/1.0 200") {
        Ok(())
    } else {
        Err("unexpected response from the Clash API".to_string())
    }
}

fn now_unix() -> u64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_secs(),
        Err(_) => 0,
    }
}

fn set_mode(path: &Path, mode: u32) -> Result<(), SuperError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(path, permissions)
            .map_err(|err| SuperError::Io(format!("cannot chmod {}: {err}", path.display())))?;
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
    Ok(())
}

#[allow(dead_code)]
fn timestamp() -> String {
    let now = SystemTime::now();
    let secs = now
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    format!("{secs}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_with_server(server: &str) -> String {
        format!(
            r#"{{
                "outbounds": [
                    {{ "type": "direct", "tag": "direct" }},
                    {{ "type": "vless", "tag": "proxy", "server": "{server}", "server_port": 443 }}
                ],
                "experimental": {{
                    "clash_api": {{ "external_controller": "127.0.0.1:9090", "secret": "s3cret" }}
                }}
            }}"#
        )
    }

    #[test]
    fn state_machine_full_transition() {
        let mut state = State::Disconnected;
        state = state.on_connect();
        assert_eq!(state, State::Connecting);
        state = state.on_ready();
        assert_eq!(state, State::Connected);
        state = state.on_stop_requested();
        assert_eq!(state, State::Stopping);
        state = state.on_stopped();
        assert_eq!(state, State::Disconnected);
        assert_eq!(state.as_str(), "disconnected");
    }

    #[test]
    fn state_machine_error_on_failed_check() {
        assert_eq!(State::Connecting.on_failure(), State::Error);
        assert_eq!(State::Error.as_str(), "error");
    }

    #[test]
    fn backoff_delay_sequence_is_capped() {
        let secs: Vec<u64> = (1..=6).map(|n| backoff_delay(n).as_secs()).collect();
        assert_eq!(secs, vec![1, 2, 4, 8, 16, 30]);
        assert_eq!(backoff_delay(MAX_RESTART_ATTEMPTS), Duration::from_secs(16));
    }

    #[test]
    fn parses_ip_proxy_server() {
        let spec = parse_config(&spec_with_server("203.0.113.9")).expect("valid config");
        assert_eq!(
            spec.proxy,
            ProxyServer::Ip("203.0.113.9".parse().expect("ip literal"))
        );
        assert_eq!(spec.clash_port, 9090);
        assert_eq!(spec.clash_secret, "s3cret");
        assert_eq!(
            spec.allowed_ips().expect("ip is allowed"),
            vec!["203.0.113.9".to_string()]
        );
    }

    #[test]
    fn parses_hostname_proxy_but_kill_switch_fails() {
        let spec = parse_config(&spec_with_server("vpn.example.org")).expect("valid config");
        assert_eq!(
            spec.proxy,
            ProxyServer::Hostname("vpn.example.org".to_string())
        );
        assert!(spec.allowed_ips().is_err());
    }

    #[test]
    fn rejects_malformed_json() {
        let err = parse_config("{not json").expect_err("must fail");
        assert!(matches!(err, SuperError::Config(_)));
        assert!(parse_config("[]").is_err());
        assert!(parse_config("{}").is_err());
    }

    #[test]
    fn rejects_missing_proxy_outbound() {
        let json = r#"{ "outbounds": [], "experimental": { "clash_api": { "external_controller": "127.0.0.1:9090" } } }"#;
        assert!(parse_config(json).is_err());
    }
}
