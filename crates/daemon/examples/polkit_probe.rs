//! Polkit plumbing probe: verifies that the daemon's `CheckAuthorization`
//! call is accepted by the system PolicyKit service.
//!
//! Usage: `cargo run -p delulu-daemon --example polkit_probe [action_id]`
//! It runs unprivileged and never touches sing-box or nftables.

use delulu_daemon::polkit::{check_authorization, process_start_time, POLKIT_ACTION};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let action = std::env::args()
        .nth(1)
        .unwrap_or_else(|| POLKIT_ACTION.to_string());
    let pid = std::process::id();
    let start_time = process_start_time(pid)?;

    let connection = zbus::Connection::system().await?;
    let authorized = check_authorization(&connection, &action, pid, start_time).await?;
    println!("pid={pid} start_time={start_time} action={action} authorized={authorized}");
    Ok(())
}
