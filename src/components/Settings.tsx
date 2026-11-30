import { useEffect, useState, type FormEvent } from "react";
import {
  errorText,
  getSettings,
  saveSettings,
  type Action,
  type Settings as SettingsData,
} from "../lib/api";
import { t } from "../i18n";
import { Switch } from "./Switch";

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
      <div className="page">
        <header className="page-head">
          <div>
            <h1>{t("settings.title")}</h1>
            <p>{t("settings.subtitle")}</p>
          </div>
        </header>
        <p className="empty-text">{t("settings.loading")}</p>
      </div>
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
    <form className="page" id="settings-form" onSubmit={submit}>
      <header className="page-head">
        <div>
          <h1>{t("settings.title")}</h1>
          <p>{t("settings.subtitle")}</p>
        </div>
        <div className="head-actions">
          {saved ? (
            <span className="saved" role="status">
              {t("settings.saved")}
            </span>
          ) : null}
          <button type="submit" className="btn btn-primary" disabled={saving}>
            {saving ? t("settings.saving") : t("settings.save")}
          </button>
        </div>
      </header>

      <h2 className="section-title">{t("settings.group.connection")}</h2>
      <section className="card">
        <div className="setting-row">
          <div className="setting-text">
            <span>{t("settings.defaultAction")}</span>
            <small>{t("settings.defaultAction.hint")}</small>
          </div>
          <select
            className="control"
            value={draft.default_action}
            onChange={(event) =>
              update("default_action", event.target.value as Action)
            }
          >
            <option value="proxy">{t("action.option.proxy")}</option>
            <option value="direct">{t("action.option.direct")}</option>
            <option value="block">{t("action.option.block")}</option>
          </select>
        </div>

        <div className="setting-row">
          <div className="setting-text">
            <span>{t("settings.killSwitch")}</span>
            <small>{t("settings.killSwitch.hint")}</small>
          </div>
          <Switch
            checked={draft.kill_switch}
            onChange={(value) => update("kill_switch", value)}
            label={t("settings.killSwitch")}
          />
        </div>

        <div className="setting-row">
          <div className="setting-text">
            <span>{t("settings.ipv6")}</span>
            <small>{t("settings.ipv6.hint")}</small>
          </div>
          <Switch
            checked={draft.ipv6}
            onChange={(value) => update("ipv6", value)}
            label={t("settings.ipv6")}
          />
        </div>

        <div className="setting-row">
          <div className="setting-text">
            <span>{t("settings.tunMtu")}</span>
            <small>{t("settings.tunMtu.hint")}</small>
          </div>
          <input
            className="control control-num"
            type="number"
            min={576}
            max={9000}
            value={draft.tun_mtu}
            onChange={(event) =>
              update("tun_mtu", Number(event.target.value) || 0)
            }
          />
        </div>
      </section>

      <h2 className="section-title">{t("settings.group.dns")}</h2>
      <section className="card">
        <div className="setting-row">
          <div className="setting-text">
            <span>{t("settings.dnsSplit")}</span>
            <small>{t("settings.dnsSplit.hint")}</small>
          </div>
          <Switch
            checked={draft.dns_split}
            onChange={(value) => update("dns_split", value)}
            label={t("settings.dnsSplit")}
          />
        </div>

        <div className="setting-row setting-row-wide">
          <div className="setting-text">
            <span>{t("settings.dns.remote")}</span>
            <small>{t("settings.dns.remote.hint")}</small>
          </div>
          <input
            className="control control-wide"
            value={draft.dns_remote}
            onChange={(event) => update("dns_remote", event.target.value)}
            placeholder="https://1.1.1.1/dns-query"
            spellCheck={false}
          />
        </div>

        <div className="setting-row setting-row-wide">
          <div className="setting-text">
            <span>{t("settings.dns.local")}</span>
            <small>{t("settings.dns.local.hint")}</small>
          </div>
          <input
            className="control control-wide"
            value={draft.dns_local ?? ""}
            onChange={(event) =>
              update("dns_local", event.target.value || null)
            }
            placeholder={t("settings.dns.local.placeholder")}
            spellCheck={false}
          />
        </div>
      </section>

      <h2 className="section-title">{t("settings.group.logs")}</h2>
      <section className="card">
        <div className="setting-row">
          <div className="setting-text">
            <span>{t("settings.logLevel")}</span>
            <small>{t("settings.logLevel.hint")}</small>
          </div>
          <select
            className="control"
            value={draft.log_level}
            onChange={(event) => update("log_level", event.target.value)}
          >
            {LOG_LEVELS.map((level) => (
              <option key={level} value={level}>
                {level}
              </option>
            ))}
          </select>
        </div>
      </section>

      <h2 className="section-title">{t("settings.group.api")}</h2>
      <section className="card">
        <div className="setting-row">
          <div className="setting-text">
            <span>{t("settings.clashPort")}</span>
            <small>{t("settings.clashPort.hint")}</small>
          </div>
          <input
            className="control control-num"
            type="number"
            min={1}
            max={65535}
            value={draft.clash_port}
            onChange={(event) =>
              update("clash_port", Number(event.target.value) || 0)
            }
          />
        </div>
      </section>
    </form>
  );
}
