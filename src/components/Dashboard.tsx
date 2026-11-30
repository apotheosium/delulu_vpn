import { useEffect, useState, type FormEvent } from "react";
import {
  connect,
  deleteProfile,
  disconnect,
  errorText,
  importProfile,
  previewConfig,
  renameProfile,
  setActiveProfile,
  type Profile,
  type Status,
} from "../lib/api";
import { stateLabel, t } from "../i18n";

interface Props {
  status: Status | null;
  profiles: Profile[];
  activeId: string | null;
  killSwitch: boolean;
  onKillSwitch: (enabled: boolean) => void;
  onRefresh: () => Promise<void>;
  onError: (message: string | null) => void;
}

export function Dashboard({
  status,
  profiles,
  activeId,
  killSwitch,
  onKillSwitch,
  onRefresh,
  onError,
}: Props) {
  const [link, setLink] = useState("");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [preview, setPreview] = useState<string | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);

  const state = status?.state ?? "disconnected";
  const connected = state === "connected" || state === "connecting";
  const selected = profiles.find((profile) => profile.id === activeId) ?? null;

  useEffect(() => {
    setPreview(null);
    setPreviewError(null);
  }, [activeId]);

  const toggle = async () => {
    onError(null);
    if (connected) {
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
    if (!activeId) {
      onError(t("dashboard.error.noProfile"));
      return;
    }
    setBusy(true);
    try {
      await connect(activeId, killSwitch);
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
      const profile = await importProfile(link.trim(), name.trim() || null);
      setLink("");
      setName("");
      await setActiveProfile(profile.id);
      await onRefresh();
    } catch (error) {
      onError(errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const activate = async (id: string) => {
    if (id === activeId) return;
    onError(null);
    try {
      await setActiveProfile(id);
      await onRefresh();
    } catch (error) {
      onError(errorText(error));
    }
  };

  const rename = async (profile: Profile) => {
    const next = window.prompt(
      t("dashboard.profiles.rename.prompt", { name: profile.name }),
      profile.name,
    );
    if (next === null || !next.trim()) return;
    onError(null);
    try {
      await renameProfile(profile.id, next);
      await onRefresh();
    } catch (error) {
      onError(errorText(error));
    }
  };

  const remove = async (profile: Profile) => {
    if (!window.confirm(t("dashboard.profiles.delete.confirm", { name: profile.name })))
      return;
    onError(null);
    try {
      await deleteProfile(profile.id);
      await onRefresh();
    } catch (error) {
      onError(errorText(error));
    }
  };

  const loadPreview = async () => {
    if (!activeId) return;
    setPreviewError(null);
    try {
      setPreview(await previewConfig(activeId));
    } catch (error) {
      setPreview(null);
      setPreviewError(errorText(error));
    }
  };

  return (
    <section className="panel" aria-labelledby="dashboard-title">
      <h2 id="dashboard-title">{t("dashboard.title")}</h2>

      <div className="status-row">
        <span
          className={`badge badge-${state}`}
          role="status"
          aria-live="polite"
        >
          {stateLabel(state)}
        </span>
        {selected ? (
          <span className="muted small">
            {t("dashboard.activeProfile", { name: selected.name })}
          </span>
        ) : null}
        {status && status.pid > 0 ? (
          <span className="muted small">
            {t("dashboard.pid", { pid: status.pid })}
            {status.since > 0
              ? t("dashboard.since", {
                  time: new Date(status.since * 1000).toLocaleTimeString(),
                })
              : ""}
          </span>
        ) : null}
      </div>

      {status?.last_error ? (
        <p className="inline-error">{status.last_error}</p>
      ) : null}

      {profiles.length === 0 ? (
        <div className="setup-notice">
          <p>
            <strong>{t("dashboard.setup.title")}</strong>
          </p>
          <ol className="setup-steps">
            <li>{t("dashboard.setup.step1")}</li>
            <li>{t("dashboard.setup.step2")}</li>
            <li>{t("dashboard.setup.step3")}</li>
          </ol>
        </div>
      ) : null}

      <button
        type="button"
        className={`toggle ${connected ? "toggle-on" : ""}`}
        onClick={toggle}
        disabled={busy || (!connected && profiles.length === 0)}
        aria-pressed={connected}
        aria-label={
          connected ? t("dashboard.disconnect.aria") : t("dashboard.connect.aria")
        }
      >
        <span className="toggle-dot" aria-hidden="true" />
        {connected ? t("dashboard.disconnect") : t("dashboard.connect")}
      </button>
      {profiles.length === 0 ? (
        <p className="muted small toggle-hint">{t("dashboard.connect.hint")}</p>
      ) : null}

      <form className="import-form" onSubmit={submitLink}>
        <label className="field">
          <span>{t("dashboard.import.label")}</span>
          <textarea
            value={link}
            onChange={(event) => setLink(event.target.value)}
            placeholder="vless://…@host:443?security=reality&sni=…#Name"
            rows={3}
            spellCheck={false}
          />
        </label>
        <label className="field">
          <span>{t("dashboard.import.name")}</span>
          <input
            value={name}
            onChange={(event) => setName(event.target.value)}
            placeholder={t("dashboard.import.name.placeholder")}
            maxLength={64}
            spellCheck={false}
          />
        </label>
        <button type="submit" className="button" disabled={busy || !link.trim()}>
          {t("dashboard.import.submit")}
        </button>
      </form>

      <label className="checkbox-field kill-switch">
        <input
          type="checkbox"
          checked={killSwitch}
          onChange={(event) => onKillSwitch(event.target.checked)}
        />
        <span>
          {t("dashboard.killSwitch")}
          <small className="muted">{t("dashboard.killSwitch.hint")}</small>
        </span>
      </label>

      <div className="profiles-block">
        <div className="profiles-head">
          <h3>{t("dashboard.profiles.title")}</h3>
          <span className="muted small">{t("dashboard.profiles.hint")}</span>
        </div>
        {profiles.length === 0 ? (
          <p className="muted small">{t("dashboard.profiles.empty")}</p>
        ) : (
          <ul className="profile-list">
            {profiles.map((profile) => {
              const isActive = profile.id === activeId;
              return (
                <li
                  key={profile.id}
                  className={`profile-card ${isActive ? "profile-card-active" : ""}`}
                >
                  <button
                    type="button"
                    className="profile-select"
                    onClick={() => void activate(profile.id)}
                    aria-pressed={isActive}
                  >
                    <span className="profile-name">{profile.name}</span>
                    <span className="muted small">
                      {profile.host}:{profile.port}
                    </span>
                  </button>
                  {isActive ? (
                    <span className="tag">{t("dashboard.profiles.active")}</span>
                  ) : null}
                  <div className="profile-actions">
                    <button
                      type="button"
                      className="icon-button"
                      onClick={() => void rename(profile)}
                      aria-label={t("dashboard.profiles.rename.aria", {
                        name: profile.name,
                      })}
                      title={t("dashboard.profiles.rename.title")}
                    >
                      ✎
                    </button>
                    <button
                      type="button"
                      className="icon-button danger"
                      onClick={() => void remove(profile)}
                      aria-label={t("dashboard.profiles.delete.aria", {
                        name: profile.name,
                      })}
                      title={t("dashboard.profiles.delete.title")}
                    >
                      ×
                    </button>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
        {selected ? (
          <p className="muted small">
            {t("dashboard.profile.meta", {
              sni: selected.sni,
              key: selected.public_key.slice(0, 8),
            })}
          </p>
        ) : null}
      </div>

      <details
        className="preview"
        onToggle={(event) => {
          if ((event.target as HTMLDetailsElement).open && !preview) {
            void loadPreview();
          }
        }}
      >
        <summary>{t("dashboard.preview.summary")}</summary>
        {previewError ? <p className="inline-error">{previewError}</p> : null}
        <pre>{preview ?? t("dashboard.preview.loading")}</pre>
        <p className="muted small">
          {t("dashboard.preview.note.before")}{" "}
          <code>&lt;redacted&gt;</code>
          {t("dashboard.preview.note.after")}
        </p>
      </details>
    </section>
  );
}
