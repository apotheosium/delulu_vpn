export function Logs() {
  return (
    <section className="panel" aria-labelledby="logs-title">
      <h2 id="logs-title">Logs</h2>
      <p className="muted">
        Live sing-box logs and connection history are coming in M2.
      </p>
      <p className="muted small">
        Until then, inspect the daemon with{" "}
        <code>journalctl -u delulu-vpnd -f</code>.
      </p>
    </section>
  );
}
