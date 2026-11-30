import { useState, type FormEvent } from "react";
import {
  connect,
  disconnect,
  errorText,
  importProfile,
  previewConfig,
  type Profile,
  type Status,
} from "../lib/api";

interface Props {
  status: Status | null;
  profiles: Profile[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  killSwitch: boolean;
  onKillSwitch: (enabled: boolean) => void;
  onRefresh: () => Promise<void>;
  onError: (message: string | null) => void;
}

const STATE_LABELS: Record<string, string> = {
  disconnected: "Disconnected",
  connecting: "Connecting…",
  connected: "Connected",
  stopping: "Stopping…",
  error: "Error",
};

export function Dashboard({
  status,
  profiles,
  selectedId,
  onSelect,
  killSwitch,
  onKillSwitch,
  onRefresh,
  onError,
}: Props) {
  const [link, setLink] = useState("");
  const [busy, setBusy] = useState(false);
  const [preview, setPreview] = useState<string | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);

  const state = status?.state ?? "disconnected";
  const active = state === "connected" || state === "connecting";
  const selected = profiles.find((profile) => profile.id === selectedId) ?? null;

  const toggle = async () => {
    onError(null);
    if (active) {
      setBusy(true);
      try {
        await disconnect();
        await onRefresh();
      } catch (error) {
        onError(errorText(error));
      } finally {
        setBusy(false);
      }
      return;
    }
    if (!selectedId) {
      onError("Import a profile first.");
      return;
    }
    setBusy(true);
    try {
      await connect(selectedId, killSwitch);
      await onRefresh();
    } catch (error) {
      onError(errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const submitLink = async (event: FormEvent) => {
    event.preventDefault();
    onError(null);
    if (!link.trim()) return;
    setBusy(true);
    try {
      const profile = await importProfile(link.trim());
      setLink("");
      onSelect(profile.id);
      await onRefresh();
    } catch (error) {
      onError(errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const loadPreview = async () => {
    if (!selectedId) return;
    setPreviewError(null);
    try {
      setPreview(await previewConfig(selectedId));
    } catch (error) {
      setPreview(null);
      setPreviewError(errorText(error));
    }
  };

  return (
    <section className="panel" aria-labelledby="dashboard-title">
      <h2 id="dashboard-title">Dashboard</h2>

      <div className="status-row">
        <span
          className={`badge badge-${state}`}
          role="status"
          aria-live="polite"
        >
          {STATE_LABELS[state] ?? state}
        </span>
        {status && status.pid > 0 ? (
          <span className="muted small">
            pid {status.pid}
            {status.since > 0
              ? ` · since ${new Date(status.since * 1000).toLocaleTimeString()}`
              : ""}
          </span>
        ) : null}
      </div>

      {status?.last_error ? (
        <p className="inline-error">{status.last_error}</p>
      ) : null}

      <button
        type="button"
        className={`toggle ${active ? "toggle-on" : ""}`}
        onClick={toggle}
        disabled={busy || (!active && !selectedId)}
        aria-pressed={active}
        aria-label={active ? "Disconnect from the VPN" : "Connect to the VPN"}
      >
        <span className="toggle-dot" aria-hidden="true" />
        {active ? "Disconnect" : "Connect"}
      </button>

      <div className="grid-two">
        <label className="field">
          <span>Profile</span>
          <select
            value={selectedId ?? ""}
            onChange={(event) => {
              onSelect(event.target.value);
              setPreview(null);
            }}
            disabled={profiles.length === 0}
          >
            {profiles.length === 0 ? (
              <option value="">No profiles yet</option>
            ) : null}
            {profiles.map((profile) => (
              <option key={profile.id} value={profile.id}>
                {profile.name} — {profile.host}:{profile.port}
              </option>
            ))}
          </select>
        </label>

        <label className="checkbox-field">
          <input
            type="checkbox"
            checked={killSwitch}
            onChange={(event) => onKillSwitch(event.target.checked)}
          />
          <span>
            Kill switch
            <small className="muted">
              Block traffic if the tunnel drops (nftables)
            </small>
          </span>
        </label>
      </div>

      {selected ? (
        <p className="muted small">
          SNI {selected.sni} · Reality key {selected.public_key.slice(0, 8)}… ·
          transport tcp
        </p>
      ) : null}

      <form className="import-form" onSubmit={submitLink}>
        <label className="field">
          <span>Add profile from vless:// link</span>
          <textarea
            value={link}
            onChange={(event) => setLink(event.target.value)}
            placeholder="vless://…@host:443?security=reality&sni=…#Name"
            rows={3}
            spellCheck={false}
          />
        </label>
        <button type="submit" className="button" disabled={busy || !link.trim()}>
          Import profile
        </button>
      </form>

      <details
        className="preview"
        onToggle={(event) => {
          if ((event.target as HTMLDetailsElement).open && !preview) {
            void loadPreview();
          }
        }}
      >
        <summary>Redacted sing-box config</summary>
        {previewError ? <p className="inline-error">{previewError}</p> : null}
        <pre>{preview ?? "Loading…"}</pre>
        <p className="muted small">
          The VLESS UUID is replaced with <code>&lt;redacted&gt;</code>. This is
          exactly what the daemon receives.
        </p>
      </details>
    </section>
  );
}
