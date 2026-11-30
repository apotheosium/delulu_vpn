import { useCallback, useEffect, useState } from "react";
import type { UnlistenFn } from "@tauri-apps/api/event";
import {
  errorText,
  getSettings,
  listProfiles,
  onAppError,
  onTunnelState,
  status as fetchStatus,
  type Profile,
  type Status,
} from "./lib/api";
import { Dashboard } from "./components/Dashboard";
import { Rules } from "./components/Rules";
import { Settings } from "./components/Settings";
import { Logs } from "./components/Logs";

type Tab = "dashboard" | "rules" | "settings" | "logs";

const TABS: Array<{ id: Tab; label: string }> = [
  { id: "dashboard", label: "Dashboard" },
  { id: "rules", label: "Rules" },
  { id: "settings", label: "Settings" },
  { id: "logs", label: "Logs" },
];

export default function App() {
  const [tab, setTab] = useState<Tab>("dashboard");
  const [status, setStatus] = useState<Status | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [killSwitch, setKillSwitch] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [nextStatus, nextProfiles] = await Promise.all([
        fetchStatus(),
        listProfiles(),
      ]);
      setStatus(nextStatus);
      setProfiles(nextProfiles);
      setSelectedId((current) => {
        if (current && nextProfiles.some((item) => item.id === current)) {
          return current;
        }
        return nextStatus.profile?.id ?? nextProfiles[0]?.id ?? null;
      });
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
        <nav className="tabs" aria-label="Sections">
          {TABS.map((item) => (
            <button
              key={item.id}
              type="button"
              className={`tab ${tab === item.id ? "tab-active" : ""}`}
              onClick={() => setTab(item.id)}
              aria-current={tab === item.id ? "page" : undefined}
            >
              {item.label}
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
            aria-label="Dismiss error"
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
            selectedId={selectedId}
            onSelect={setSelectedId}
            killSwitch={killSwitch}
            onKillSwitch={setKillSwitch}
            onRefresh={refresh}
            onError={setError}
          />
        ) : null}
        {tab === "rules" ? <Rules onError={setError} /> : null}
        {tab === "settings" ? <Settings onError={setError} /> : null}
        {tab === "logs" ? <Logs /> : null}
      </main>

      <footer className="app-footer muted small">
        {status ? `daemon: ${status.state}` : "daemon: unknown"} · config is
        generated locally, secrets stay in the keyring
      </footer>
    </div>
  );
}
