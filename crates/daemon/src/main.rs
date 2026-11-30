//! `delulu-vpnd`: privileged sing-box supervisor on the system bus.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use delulu_daemon::dbus::{Manager, ManagerSignals, OBJECT_PATH, SERVICE_NAME};
use delulu_daemon::paths::Paths;
use delulu_daemon::supervisor::{backoff_delay, Supervisor};
use tokio::sync::Mutex;
use tokio::time::{sleep, Duration};
use zbus::object_server::SignalEmitter;
use zbus::Connection;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("[{}] delulu-vpnd: {err}", stamp());
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let paths = Paths::from_env();
    eprintln!(
        "[{}] delulu-vpnd starting (run_dir={}, sing_box={})",
        stamp(),
        paths.run_dir().display(),
        paths.sing_box().display()
    );

    let connection = Connection::system().await?;
    // Fail fast (non-zero exit) when another daemon already owns the name.
    connection.request_name(SERVICE_NAME).await.map_err(|err| {
        format!("another delulu-vpnd is already running or the name is unavailable: {err}")
    })?;

    let supervisor = Arc::new(Mutex::new(Supervisor::new(paths)));
    connection
        .object_server()
        .at(OBJECT_PATH, Manager::new(supervisor.clone()))
        .await?;

    let emitter = SignalEmitter::new(&connection, OBJECT_PATH)?;
    spawn_monitor(supervisor, emitter);

    eprintln!("[{}] delulu-vpnd ready on {SERVICE_NAME}", stamp());
    std::future::pending::<()>().await;
    Ok(())
}

fn spawn_monitor(supervisor: Arc<Mutex<Supervisor>>, emitter: SignalEmitter<'static>) {
    tokio::spawn(async move {
        loop {
            sleep(Duration::from_secs(2)).await;
            let attempt = {
                let mut guard = supervisor.lock().await;
                guard.next_restart()
            };
            let Some(attempt) = attempt else {
                continue;
            };

            sleep(backoff_delay(attempt)).await;
            let result = {
                let mut guard = supervisor.lock().await;
                guard.restart().await
            };
            let (state, error) = {
                let guard = supervisor.lock().await;
                (guard.state().as_str(), guard.last_error().to_string())
            };
            if let Err(err) = emitter.state_changed(state, &error).await {
                eprintln!("[{}] cannot emit StateChanged: {err}", stamp());
            }
            if let Err(err) = result {
                eprintln!("[{}] restart attempt {attempt} failed: {err}", stamp());
            }
        }
    });
}

fn stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}
