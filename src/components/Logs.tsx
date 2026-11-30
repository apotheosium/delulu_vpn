import { useCallback, useEffect, useRef, useState } from "react";
import { errorText, logs as fetchLogs } from "../lib/api";
import { t } from "../i18n";
import { Switch } from "./Switch";
import { IconRefresh } from "../icons";

type Level = "all" | "INFO" | "WARN" | "ERROR";

const FILTERS: Array<{ id: Level; key: string }> = [
  { id: "all", key: "logs.filter.all" },
  { id: "INFO", key: "logs.filter.info" },
  { id: "WARN", key: "logs.filter.warn" },
  { id: "ERROR", key: "logs.filter.error" },
];

interface Entry {
  time: string;
  level: string;
  text: string;
}

/** Journal lines look like `+0300 2026-11-30 16:20:09 INFO [id 0ms] message`. */
function parse(line: string): Entry {
  const match =
    /^(?:\+\d{4}\s+)?(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})(?:\.\d+)?\s+([A-Z]+)\s?(.*)$/.exec(
      line,
    );
  if (!match) return { time: "", level: "", text: line };
  return { time: match[1].slice(11), level: match[2], text: match[3] };
}

export function Logs() {
  const [lines, setLines] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const [auto, setAuto] = useState(true);
  const [filter, setFilter] = useState<Level>("all");
  const [error, setError] = useState<string | null>(null);
  const well = useRef<HTMLDivElement>(null);
  const stick = useRef(true);

  const load = useCallback(async () => {
    try {
      const next = await fetchLogs(400);
      setLines(next);
      setError(null);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    if (!auto) return;
    const timer = window.setInterval(() => void load(), 2000);
    return () => window.clearInterval(timer);
  }, [auto, load]);

  useEffect(() => {
    const node = well.current;
    if (node && stick.current) node.scrollTop = node.scrollHeight;
  }, [lines]);

  const entries = lines.map(parse).filter((entry) => {
    if (filter === "all") return true;
    if (filter === "INFO") return entry.level === "INFO";
    if (filter === "WARN") return entry.level === "WARN";
    return entry.level === "ERROR";
  });

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>{t("logs.title")}</h1>
          <p>{t("logs.subtitle")}</p>
        </div>
      </header>

      <div className="log-toolbar">
        <div className="segmented" role="group" aria-label={t("logs.filter.aria")}>
          {FILTERS.map((item) => (
            <button
              key={item.id}
              type="button"
              className={filter === item.id ? "segment-active" : ""}
              onClick={() => setFilter(item.id)}
              aria-pressed={filter === item.id}
            >
              {t(item.key)}
            </button>
          ))}
        </div>

        <span className="toolbar-note">
          {t("logs.count", { count: entries.length })}
        </span>

        <div className="log-toolbar-right">
          <label className="log-auto">
            <Switch
              checked={auto}
              onChange={setAuto}
              label={t("logs.auto")}
              size="small"
            />
            <span>{t("logs.auto")}</span>
          </label>
          <button type="button" className="btn btn-sm" onClick={() => void load()}>
            <IconRefresh />
            {t("logs.refresh")}
          </button>
        </div>
      </div>

      <section className="card logs" aria-busy={loading}>
        {error ? (
          <p className="inline-alert log-error">{error}</p>
        ) : loading ? (
          <p className="empty-text padded">{t("logs.loading")}</p>
        ) : entries.length === 0 ? (
          <div className="empty">
            <p className="empty-title">{t("logs.empty.title")}</p>
            <p className="empty-text">{t("logs.empty.text")}</p>
            <code className="cmd">journalctl -u delulu-vpnd -f</code>
          </div>
        ) : (
          <div
            className="log-well"
            ref={well}
            onScroll={(event) => {
              const node = event.currentTarget;
              stick.current =
                node.scrollHeight - node.scrollTop - node.clientHeight < 24;
            }}
          >
            {entries.map((entry, index) => (
              <div
                key={`${index}-${entry.text.slice(0, 24)}`}
                className={`log-line log-line-${entry.level.toLowerCase()}`}
              >
                {entry.time ? <span className="log-time">{entry.time}</span> : null}
                {entry.level ? (
                  <span className="log-level">{entry.level}</span>
                ) : null}
                <span className="log-text">{entry.text}</span>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
