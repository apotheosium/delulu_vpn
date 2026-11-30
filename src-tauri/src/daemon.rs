//! Client for the privileged daemon's system D-Bus interface.
//!
//! Contract: `docs/ipc.md`, implementation: `crates/daemon/src/dbus.rs`.
//! The daemon owns `org.delulu.vpn` on the **system** bus and exports
//! `org.delulu.vpn.Manager` at `/org/delulu/vpn`.

use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

/// Well-known bus name owned by `delulu-vpnd`.
pub const SERVICE: &str = "org.delulu.vpn";
/// Object path of the manager interface.
pub const PATH: &str = "/org/delulu/vpn";
/// D-Bus interface with the methods and signals.
pub const INTERFACE: &str = "org.delulu.vpn.Manager";

/// Raw result of the `Status` method.
#[derive(Debug, Clone, Serialize)]
pub struct DaemonStatus {
    pub state: String,
    pub pid: u32,
    pub since: u64,
    pub last_error: String,
}

/// Payload of the `tunnel-state` Tauri event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TunnelStateEvent {
    pub state: String,
    pub error: String,
}

/// `Status` — read-only, no polkit prompt.
pub async fn status() -> Result<DaemonStatus, String> {
    let proxy = proxy().await?;
    let reply: (String, u32, u64, String) = proxy.call("Status", &()).await.map_err(map_error)?;
    Ok(DaemonStatus {
        state: reply.0,
        pid: reply.1,
        since: reply.2,
        last_error: reply.3,
    })
}

/// `Connect(config_json, kill_switch) -> state`
pub async fn connect(config_json: &str, kill_switch: bool) -> Result<String, String> {
    let proxy = proxy().await?;
    let reply: String = proxy
        .call("Connect", &(config_json, kill_switch))
        .await
        .map_err(map_error)?;
    Ok(reply)
}

/// `Reload(config_json) -> state`
pub async fn reload(config_json: &str) -> Result<String, String> {
    let proxy = proxy().await?;
    let reply: String = proxy
        .call("Reload", &(config_json,))
        .await
        .map_err(map_error)?;
    Ok(reply)
}

/// `Disconnect() -> state`
pub async fn disconnect() -> Result<String, String> {
    let proxy = proxy().await?;
    let reply: String = proxy.call("Disconnect", &()).await.map_err(map_error)?;
    Ok(reply)
}

/// `SetKillSwitch(enabled) -> state`
pub async fn set_kill_switch(enabled: bool) -> Result<String, String> {
    let proxy = proxy().await?;
    let reply: String = proxy
        .call("SetKillSwitch", &(enabled,))
        .await
        .map_err(map_error)?;
    Ok(reply)
}

/// Follow `StateChanged(state, error)` for the lifetime of the app.
///
/// Reconnects with a backoff when the daemon is not running yet or the bus
/// drops the subscription. Emits `tunnel-state` and keeps the tray in sync.
pub async fn subscribe(app: AppHandle) {
    loop {
        match listen(&app).await {
            Ok(()) => eprintln!("[delulu] tunnel-state subscription ended; reconnecting"),
            Err(err) => eprintln!("[delulu] tunnel-state subscription failed: {err}"),
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

async fn listen(app: &AppHandle) -> Result<(), String> {
    let proxy = proxy().await?;
    let mut stream = proxy
        .receive_signal("StateChanged")
        .await
        .map_err(|err| format!("cannot subscribe to StateChanged: {err}"))?;

    while let Some(message) = stream.next().await {
        let parsed: Result<(String, String), _> = message.body().deserialize();
        let (state, error) = parsed.unwrap_or_else(|_| {
            (
                "error".to_string(),
                "malformed StateChanged signal".to_string(),
            )
        });
        let payload = TunnelStateEvent {
            state: state.clone(),
            error,
        };
        if let Err(err) = app.emit("tunnel-state", payload) {
            eprintln!("[delulu] cannot emit tunnel-state: {err}");
        }
        crate::tray::apply_state(app, &state);
    }
    Ok(())
}

async fn proxy() -> Result<zbus::Proxy<'static>, String> {
    let connection = zbus::Connection::system()
        .await
        .map_err(|err| format!("cannot reach the system bus: {err}"))?;
    zbus::Proxy::new(&connection, SERVICE, PATH, INTERFACE)
        .await
        .map_err(|err| format!("cannot create a proxy for {SERVICE}: {err}"))
}

/// Translate D-Bus failures into messages the UI can show as-is.
///
/// The daemon's error names are documented in `crates/daemon/src/dbus.rs`:
/// `NotAuthorized`, `InvalidConfig` (detail carries `sing-box check` stderr)
/// and `Failed`.
fn map_error(err: zbus::Error) -> String {
    if let zbus::Error::MethodError(name, detail, _) = &err {
        match name.as_str() {
            "org.delulu.vpn.NotAuthorized" => return "authorization denied".to_string(),
            "org.delulu.vpn.InvalidConfig" => {
                return detail
                    .clone()
                    .unwrap_or_else(|| "the daemon rejected the config".to_string())
            }
            "org.delulu.vpn.Failed" => {
                return detail
                    .clone()
                    .unwrap_or_else(|| "the daemon reported a failure".to_string())
            }
            _ => {}
        }
    }
    if matches!(
        &err,
        zbus::Error::InputOutput(_) | zbus::Error::Connection(..)
    ) {
        return format!("the delulu daemon is not running or the system bus is unavailable: {err}");
    }
    format!("daemon request failed: {err}")
}
