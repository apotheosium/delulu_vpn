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
import {
  IconClose,
  IconDashboard,
  IconLogs,
  IconRules,
  IconSettings,
} from "./icons";

type Tab = "dashboard" | "rules" | "settings" | "logs";

const TABS: Array<{ id: Tab; labelKey: string; icon: typeof IconDashboard }> = [
  { id: "dashboard", labelKey: "app.tab.dashboard", icon: IconDashboard },
  { id: "rules", labelKey: "app.tab.rules", icon: IconRules },
  { id: "settings", labelKey: "app.tab.settings", icon: IconSettings },
  { id: "logs", labelKey: "app.tab.logs", icon: IconLogs },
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

  const state = status?.state ?? "disconnected";

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true">
            d
          </span>
          <span className="brand-name">delulu VPN</span>
        </div>

        <nav className="nav" aria-label={t("app.nav.aria")}>
          {TABS.map(({ id, labelKey, icon: Icon }) => (
            <button
              key={id}
              type="button"
              className={`nav-item ${tab === id ? "nav-item-active" : ""}`}
              onClick={() => setTab(id)}
              aria-current={tab === id ? "page" : undefined}
            >
              <Icon />
              <span>{t(labelKey)}</span>
            </button>
          ))}
        </nav>

        <div className="sidebar-foot">
          <div className="sidebar-status">
            <span className={`dot dot-${state}`} aria-hidden="true" />
            <span>{stateLabel(state)}</span>
          </div>
          <span className="sidebar-version">версия 0.1.0</span>
        </div>
      </aside>

      <div className="main">
        {error ? (
          <div className="alert" role="alert">
            <span className="alert-text">{error}</span>
            <button
              type="button"
              className="icon-btn"
              onClick={() => setError(null)}
              aria-label={t("app.error.dismiss")}
            >
              <IconClose />
            </button>
          </div>
        ) : null}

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
      </div>
    </div>
  );
}
