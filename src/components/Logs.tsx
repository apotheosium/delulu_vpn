import { t } from "../i18n";

export function Logs() {
  return (
    <section className="panel" aria-labelledby="logs-title">
      <h2 id="logs-title">{t("logs.title")}</h2>
      <p className="muted">{t("logs.soon")}</p>
      <p className="muted small">
        {t("logs.command.before")}{" "}
        <code>journalctl -u delulu-vpnd -f</code>
        {t("logs.command.after")}
      </p>
    </section>
  );
}
