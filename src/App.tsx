import { useCallback, useEffect, useState } from "react";
import type { UnlistenFn } from "@tauri-apps/api/event";
import {
  activeProfile,
  errorText,
  getSettings,
  listProfiles,
  onAppError,
  onTunnelState,
  setActiveProfile,
  status as fetchStatus,
  type Profile,
  type Status,
} from "./lib/api";
import { Dashboard } from "./components/Dashboard";
import { Rules } from "./components/Rules";
import { Settings } from "./components/Settings";
import { Logs } from "./components/Logs";
import { stateLabel, t } from "./i18n";

type Tab = "dashboard" | "rules" | "settings" | "logs";

const TABS: Array<{ id: Tab; labelKey: string }> = [
  { id: "dashboard", labelKey: "app.tab.dashboard" },
  { id: "rules", labelKey: "app.tab.rules" },
  { id: "settings", labelKey: "app.tab.settings" },
  { id: "logs", labelKey: "app.tab.logs" },
];

export default function App() {
  const [tab, setTab] = useState<Tab>("dashboard");
  const [status, setStatus] = useState<Status | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [killSwitch, setKillSwitch] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [nextStatus, nextProfiles, nextActive] = await Promise.all([
        fetchStatus(),
        listProfiles(),
        activeProfile(),
      ]);
      setStatus(nextStatus);
      setProfiles(nextProfiles);
      let resolved = nextActive?.id ?? null;
      if (!resolved && nextProfiles.length > 0) {
        resolved = nextProfiles[0].id;
        await setActiveProfile(resolved);
      }
      setActiveId(resolved);
    } catch (err) {
      setError(errorText(err));
    }
  }, []);

  useEffect(() => {
    void refresh();
    getSettings()
      .then((settings) => setKillSwitch(settings.kill_switch))
      .catch(() => {
        // Settings are optional for the dashboard; the Settings tab reports errors.
      });
  }, [refresh]);

  useEffect(() => {
    let disposed = false;
    let unlistenTunnel: UnlistenFn | undefined;
    let unlistenError: UnlistenFn | undefined;

    void onTunnelState(() => {
      if (!disposed) void refresh();
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlistenTunnel = unlisten;
    });

    void onAppError((message) => {
      if (!disposed) setError(message);
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unlistenError = unlisten;
    });

    return () => {
      disposed = true;
      unlistenTunnel?.();
      unlistenError?.();
    };
  }, [refresh]);

  return (
    <div className="app">
      <header className="app-header">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true" />
          <span>delulu VPN</span>
        </div>
        <nav className="tabs" aria-label={t("app.nav.aria")}>
          {TABS.map((item) => (
            <button
              key={item.id}
              type="button"
              className={`tab ${tab === item.id ? "tab-active" : ""}`}
              onClick={() => setTab(item.id)}
              aria-current={tab === item.id ? "page" : undefined}
            >
              {t(item.labelKey)}
            </button>
          ))}
        </nav>
      </header>

      {error ? (
        <div className="error-banner" role="alert">
          <span>{error}</span>
          <button
            type="button"
            className="icon-button"
            onClick={() => setError(null)}
            aria-label={t("app.error.dismiss")}
          >
            ×
          </button>
        </div>
      ) : null}

      <main className="content">
        {tab === "dashboard" ? (
          <Dashboard
            status={status}
            profiles={profiles}
            activeId={activeId}
            killSwitch={killSwitch}
            onKillSwitch={setKillSwitch}
            onRefresh={refresh}
            onError={setError}
          />
        ) : null}
        {tab === "rules" ? (
          <Rules profiles={profiles} activeId={activeId} onError={setError} />
        ) : null}
        {tab === "settings" ? <Settings onError={setError} /> : null}
        {tab === "logs" ? <Logs /> : null}
      </main>

      <footer className="app-footer muted small">
        {t("app.footer", {
          state: stateLabel(status ? status.state : t("app.footer.unknown")),
        })}
      </footer>
    </div>
  );
}
