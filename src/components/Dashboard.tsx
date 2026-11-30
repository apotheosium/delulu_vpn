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
import { Switch } from "./Switch";
import { Confirm } from "./Confirm";
import { IconCheck, IconPencil, IconPlus, IconTrash } from "../icons";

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
  const [formOpen, setFormOpen] = useState(false);
  const [preview, setPreview] = useState<string | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [editing, setEditing] = useState<{ id: string; value: string } | null>(
    null,
  );
  const [pendingDelete, setPendingDelete] = useState<Profile | null>(null);

  const state = status?.state ?? "disconnected";
  const connected = state === "connected" || state === "connecting";
  const selected = profiles.find((profile) => profile.id === activeId) ?? null;

  // Open the import form on an empty install, but only once the profile list
  // has actually been loaded — otherwise it flashes during the first render.
  useEffect(() => {
    if (status !== null && profiles.length === 0) setFormOpen(true);
  }, [status, profiles.length]);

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
      setFormOpen(false);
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

  const saveRename = async (profile: Profile) => {
    const next = editing?.value.trim() ?? "";
    if (!next) {
      setEditing(null);
      return;
    }
    if (next === profile.name) {
      setEditing(null);
      return;
    }
    onError(null);
    try {
      await renameProfile(profile.id, next);
      setEditing(null);
      await onRefresh();
    } catch (error) {
      onError(errorText(error));
    }
  };

  const remove = async (profile: Profile) => {
    onError(null);
    try {
      await deleteProfile(profile.id);
      setPendingDelete(null);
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
    <div className="page">
      <header className="page-head">
        <div>
          <h1>{t("dashboard.title")}</h1>
          <p>{t("dashboard.subtitle")}</p>
        </div>
      </header>

      <section className="card hero" aria-labelledby="hero-state">
        <div className="hero-top">
          <div className="hero-status">
            <span className={`dot dot-${state}`} aria-hidden="true" />
            <span className="hero-state" id="hero-state">
              {stateLabel(state)}
            </span>
          </div>
          {selected ? (
            <span className="hero-profile">
              {selected.name}
              <span className="hero-profile-host">
                {selected.host}:{selected.port}
              </span>
            </span>
          ) : null}
        </div>

        {status?.last_error ? (
          <p className="inline-alert">{status.last_error}</p>
        ) : null}

        <button
          type="button"
          className={`connect ${connected ? "connect-connected" : ""}`}
          onClick={() => void toggle()}
          disabled={busy || (!connected && profiles.length === 0)}
          aria-pressed={connected}
          aria-label={
            connected ? t("dashboard.disconnect.aria") : t("dashboard.connect.aria")
          }
        >
          {connected ? (
            <>
              <span className="connect-dot" aria-hidden="true" />
              {t("dashboard.disconnect")}
            </>
          ) : (
            t("dashboard.connect")
          )}
        </button>

        <p className="hero-hint">
          {profiles.length === 0
            ? t("dashboard.connect.hint")
            : connected
              ? t("dashboard.connected.hint")
              : t("dashboard.ready.hint")}
        </p>

        {status && status.pid > 0 ? (
          <p className="hero-meta">
            {t("dashboard.pid", { pid: status.pid })}
            {status.since > 0
              ? t("dashboard.since", {
                  time: new Date(status.since * 1000).toLocaleTimeString(),
                })
              : ""}
          </p>
        ) : null}

        <div className="hero-divider" />

        <div className="setting-row">
          <div className="setting-text">
            <span>{t("dashboard.killSwitch")}</span>
            <small>{t("dashboard.killSwitch.hint")}</small>
          </div>
          <Switch
            checked={killSwitch}
            onChange={onKillSwitch}
            label={t("dashboard.killSwitch")}
          />
        </div>
      </section>

      <h2 className="section-title">{t("dashboard.profiles.title")}</h2>
      <section className="card list">
        {profiles.length === 0 ? (
          <div className="empty">
            <p className="empty-title">{t("dashboard.profiles.empty.title")}</p>
            <p className="empty-text">{t("dashboard.profiles.empty.text")}</p>
          </div>
        ) : (
          <ul className="profile-list">
            {profiles.map((profile) => {
              const isActive = profile.id === activeId;
              return (
                <li
                  key={profile.id}
                  className={`profile-row ${isActive ? "profile-row-active" : ""}`}
                >
                  {editing?.id === profile.id ? (
                    <form
                      className="rename"
                      onSubmit={(event) => {
                        event.preventDefault();
                        void saveRename(profile);
                      }}
                    >
                      <input
                        className="rename-input"
                        value={editing.value}
                        onChange={(event) =>
                          setEditing({ id: profile.id, value: event.target.value })
                        }
                        onKeyDown={(event) => {
                          if (event.key === "Escape") setEditing(null);
                        }}
                        maxLength={64}
                        autoFocus
                        aria-label={t("dashboard.profiles.rename.aria", {
                          name: profile.name,
                        })}
                      />
                      <button type="submit" className="btn btn-sm btn-primary">
                        {t("dialog.save")}
                      </button>
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={() => setEditing(null)}
                      >
                        {t("dialog.cancel")}
                      </button>
                    </form>
                  ) : (
                    <button
                      type="button"
                      className="profile-select"
                      onClick={() => void activate(profile.id)}
                      aria-pressed={isActive}
                    >
                      <span className="profile-name">{profile.name}</span>
                      <span className="profile-host">
                        {profile.host}:{profile.port}
                      </span>
                    </button>
                  )}
                  {isActive ? (
                    <span className="tag tag-accent">
                      <IconCheck />
                      {t("dashboard.profiles.active")}
                    </span>
                  ) : null}
                  <div className="row-actions">
                    <button
                      type="button"
                      className="icon-btn"
                      onClick={() =>
                        setEditing({ id: profile.id, value: profile.name })
                      }
                      aria-label={t("dashboard.profiles.rename.aria", {
                        name: profile.name,
                      })}
                      title={t("dashboard.profiles.rename.title")}
                    >
                      <IconPencil />
                    </button>
                    <button
                      type="button"
                      className="icon-btn icon-btn-danger"
                      onClick={() => setPendingDelete(profile)}
                      aria-label={t("dashboard.profiles.delete.aria", {
                        name: profile.name,
                      })}
                      title={t("dashboard.profiles.delete.dialog")}
                    >
                      <IconTrash />
                    </button>
                  </div>
                </li>
              );
            })}
          </ul>
        )}

        {formOpen ? (
          <form className="import" onSubmit={submitLink}>
            <label className="field">
              <span>{t("dashboard.import.label")}</span>
              <textarea
                value={link}
                onChange={(event) => setLink(event.target.value)}
                placeholder="vless://…@host:443?security=reality&sni=…#Name"
                rows={2}
                spellCheck={false}
                autoFocus={profiles.length === 0}
              />
            </label>
            <div className="import-row">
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
              <button
                type="submit"
                className="btn btn-primary"
                disabled={busy || !link.trim()}
              >
                {t("dashboard.import.submit")}
              </button>
              {profiles.length > 0 ? (
                <button
                  type="button"
                  className="btn"
                  onClick={() => setFormOpen(false)}
                >
                  {t("dashboard.import.cancel")}
                </button>
              ) : null}
            </div>
          </form>
        ) : (
          <button
            type="button"
            className="add-row"
            onClick={() => setFormOpen(true)}
          >
            <IconPlus />
            {t("dashboard.import.toggle")}
          </button>
        )}
      </section>

      <details
        className="card details"
        onToggle={(event) => {
          if ((event.target as HTMLDetailsElement).open && !preview) {
            void loadPreview();
          }
        }}
      >
        <summary>{t("dashboard.preview.summary")}</summary>
        {previewError ? <p className="inline-alert">{previewError}</p> : null}
        <pre>{preview ?? t("dashboard.preview.loading")}</pre>
        <p className="note">
          {t("dashboard.preview.note.before")} <code>&lt;redacted&gt;</code>
          {t("dashboard.preview.note.after")}
        </p>
      </details>

      {pendingDelete ? (
        <Confirm
          title={t("dashboard.profiles.delete.dialog")}
          text={t("dashboard.profiles.delete.confirm", {
            name: pendingDelete.name,
          })}
          danger
          confirmLabel={t("dialog.delete")}
          onCancel={() => setPendingDelete(null)}
          onConfirm={() => void remove(pendingDelete)}
        />
      ) : null}
    </div>
  );
}
