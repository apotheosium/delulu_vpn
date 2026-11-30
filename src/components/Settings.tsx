import { useEffect, useState, type FormEvent } from "react";
import {
  errorText,
  getSettings,
  saveSettings,
  type Action,
  type Settings as SettingsData,
} from "../lib/api";

interface Props {
  onError: (message: string | null) => void;
}

const LOG_LEVELS = ["trace", "debug", "info", "warn", "error"];

export function Settings({ onError }: Props) {
  const [draft, setDraft] = useState<SettingsData | null>(null);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    let cancelled = false;
    getSettings()
      .then((settings) => {
        if (!cancelled) setDraft(settings);
      })
      .catch((error: unknown) => {
        if (!cancelled) onError(errorText(error));
      });
    return () => {
      cancelled = true;
    };
  }, [onError]);

  if (!draft) {
    return (
      <section className="panel" aria-labelledby="settings-title">
        <h2 id="settings-title">Settings</h2>
        <p className="muted">Loading settings…</p>
      </section>
    );
  }

  const update = <K extends keyof SettingsData>(
    key: K,
    value: SettingsData[K],
  ) => {
    setSaved(false);
    setDraft((current) => (current ? { ...current, [key]: value } : current));
  };

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    onError(null);
    setSaving(true);
    try {
      setDraft(await saveSettings(draft));
      setSaved(true);
    } catch (error) {
      onError(errorText(error));
    } finally {
      setSaving(false);
    }
  };

  return (
    <section className="panel" aria-labelledby="settings-title">
      <h2 id="settings-title">Settings</h2>
      <form className="settings-form" onSubmit={submit}>
        <div className="grid-two">
          <label className="field">
            <span>Default action</span>
            <select
              value={draft.default_action}
              onChange={(event) =>
                update("default_action", event.target.value as Action)
              }
            >
              <option value="proxy">Proxy (through the VPN)</option>
              <option value="direct">Direct (outside the VPN)</option>
              <option value="block">Block</option>
            </select>
          </label>

          <label className="field">
            <span>Log level</span>
            <select
              value={draft.log_level}
              onChange={(event) => update("log_level", event.target.value)}
            >
              {LOG_LEVELS.map((level) => (
                <option key={level} value={level}>
                  {level}
                </option>
              ))}
            </select>
          </label>
        </div>

        <label className="field">
          <span>Remote DNS (DoH)</span>
          <input
            value={draft.dns_remote}
            onChange={(event) => update("dns_remote", event.target.value)}
            placeholder="https://1.1.1.1/dns-query"
            spellCheck={false}
          />
        </label>

        <label className="field">
          <span>Local DNS</span>
          <input
            value={draft.dns_local ?? ""}
            onChange={(event) =>
              update("dns_local", event.target.value || null)
            }
            placeholder="empty = system resolver"
            spellCheck={false}
          />
        </label>

        <div className="grid-two">
          <label className="field">
            <span>TUN MTU</span>
            <input
              type="number"
              min={576}
              max={9000}
              value={draft.tun_mtu}
              onChange={(event) =>
                update("tun_mtu", Number(event.target.value) || 0)
              }
            />
          </label>

          <label className="field">
            <span>Clash API port</span>
            <input
              type="number"
              min={1}
              max={65535}
              value={draft.clash_port}
              onChange={(event) =>
                update("clash_port", Number(event.target.value) || 0)
              }
            />
          </label>
        </div>

        <div className="checkbox-stack">
          <label className="checkbox-field">
            <input
              type="checkbox"
              checked={draft.ipv6}
              onChange={(event) => update("ipv6", event.target.checked)}
            />
            <span>
              IPv6
              <small className="muted">
                Carry IPv6 inside the tunnel and resolve AAAA records
              </small>
            </span>
          </label>

          <label className="checkbox-field">
            <input
              type="checkbox"
              checked={draft.dns_split}
              onChange={(event) => update("dns_split", event.target.checked)}
            />
            <span>
              DNS split
              <small className="muted">
                Resolve direct domains with the local resolver
              </small>
            </span>
          </label>

          <label className="checkbox-field">
            <input
              type="checkbox"
              checked={draft.kill_switch}
              onChange={(event) => update("kill_switch", event.target.checked)}
            />
            <span>
              Kill switch
              <small className="muted">
                Default for new connections; nftables rules block leaks
              </small>
            </span>
          </label>
        </div>

        <div className="form-footer">
          <button type="submit" className="button" disabled={saving}>
            {saving ? "Saving…" : "Save settings"}
          </button>
          {saved ? (
            <span className="muted small" role="status">
              Saved
            </span>
          ) : null}
        </div>
      </form>
    </section>
  );
}
