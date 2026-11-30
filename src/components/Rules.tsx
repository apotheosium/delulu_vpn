import { useCallback, useEffect, useState, type FormEvent } from "react";
import {
  deleteRule,
  errorText,
  listRules,
  reorderRules,
  saveRule,
  testRule,
  type Action,
  type MatchType,
  type Profile,
  type Rule,
} from "../lib/api";
import { actionLabel, matchTypeLabel, t } from "../i18n";

interface Props {
  profiles: Profile[];
  activeId: string | null;
  onError: (message: string | null) => void;
}

const MATCH_TYPES: MatchType[] = [
  "domain",
  "suffix",
  "keyword",
  "regex",
  "ip_cidr",
  "port",
  "process",
  "rule_set",
];

const ACTIONS: Action[] = ["proxy", "direct", "block"];

export function Rules({ profiles, activeId, onError }: Props) {
  const [rules, setRules] = useState<Rule[]>([]);
  const [loading, setLoading] = useState(true);
  const [scope, setScope] = useState<string | null>(null);
  const [matchType, setMatchType] = useState<MatchType>("suffix");
  const [value, setValue] = useState("");
  const [action, setAction] = useState<Action>("direct");
  const [testDomain, setTestDomain] = useState("");
  const [testProcess, setTestProcess] = useState("");
  const [testResult, setTestResult] = useState<Rule | null | undefined>(
    undefined,
  );

  const reload = useCallback(async () => {
    try {
      setRules(await listRules(scope));
    } catch (error) {
      onError(errorText(error));
    } finally {
      setLoading(false);
    }
  }, [onError, scope]);

  useEffect(() => {
    void reload();
  }, [reload]);

  useEffect(() => {
    setTestResult(undefined);
  }, [scope]);

  const profileName = (id: string) =>
    profiles.find((profile) => profile.id === id)?.name ??
    t("rules.scope.unknownProfile");

  const scopeLabel =
    scope === null
      ? t("rules.scope.global")
      : t("rules.scope.only", { name: profileName(scope) });

  const patch = async (rule: Rule, changes: Partial<Rule>) => {
    onError(null);
    try {
      await saveRule({ ...rule, ...changes });
      await reload();
    } catch (error) {
      onError(errorText(error));
    }
  };

  const move = async (index: number, offset: number) => {
    const target = index + offset;
    if (target < 0 || target >= rules.length) return;
    // Do not move a rule across the profile/global boundary.
    if (rules[index].profile_id !== rules[target].profile_id) return;
    const ids = rules.map((rule) => rule.id);
    const moved = ids[index];
    ids[index] = ids[target];
    ids[target] = moved;
    onError(null);
    try {
      await reorderRules(ids);
      await reload();
    } catch (error) {
      onError(errorText(error));
    }
  };

  const remove = async (rule: Rule) => {
    if (!window.confirm(t("rules.delete.confirm", { value: rule.match_value })))
      return;
    onError(null);
    try {
      await deleteRule(rule.id);
      await reload();
    } catch (error) {
      onError(errorText(error));
    }
  };

  const add = async (event: FormEvent) => {
    event.preventDefault();
    if (!value.trim()) return;
    onError(null);
    try {
      await saveRule({
        id: "",
        profile_id: scope,
        position: 0,
        enabled: true,
        match_type: matchType,
        match_value: value.trim(),
        action,
        note: null,
        created_at: 0,
        system: false,
      });
      setValue("");
      await reload();
    } catch (error) {
      onError(errorText(error));
    }
  };

  const runTest = async (event: FormEvent) => {
    event.preventDefault();
    if (!testDomain.trim()) return;
    onError(null);
    try {
      setTestResult(
        await testRule(
          testDomain.trim(),
          testProcess.trim() || null,
          scope,
        ),
      );
    } catch (error) {
      setTestResult(undefined);
      onError(errorText(error));
    }
  };

  return (
    <section className="panel" aria-labelledby="rules-title">
      <h2 id="rules-title">{t("rules.title")}</h2>
      <p className="muted small">{t("rules.intro")}</p>
      <p className="muted small">{t("rules.scope.priority")}</p>

      <div
        className="scope-switch"
        role="group"
        aria-label={t("rules.scope.aria")}
      >
        <button
          type="button"
          className={`scope-chip ${scope === null ? "scope-chip-active" : ""}`}
          onClick={() => setScope(null)}
          aria-pressed={scope === null}
        >
          {t("rules.scope.global")}
        </button>
        {profiles.map((profile) => (
          <button
            key={profile.id}
            type="button"
            className={`scope-chip ${
              scope === profile.id ? "scope-chip-active" : ""
            } ${profile.id === activeId ? "scope-chip-active-profile" : ""}`}
            onClick={() => setScope(profile.id)}
            aria-pressed={scope === profile.id}
            title={
              profile.id === activeId
                ? t("dashboard.profiles.active")
                : undefined
            }
          >
            {profile.name}
          </button>
        ))}
      </div>

      {loading ? <p className="muted">{t("rules.loading")}</p> : null}

      <ol className="rule-list">
        {rules.map((rule, index) => (
          <li
            key={rule.id}
            className={`rule ${rule.enabled ? "" : "rule-disabled"}`}
          >
            <input
              type="checkbox"
              checked={rule.enabled}
              onChange={() => void patch(rule, { enabled: !rule.enabled })}
              aria-label={t("rules.enable.aria", { value: rule.match_value })}
            />
            <div className="rule-main">
              <div className="rule-line">
                <span className="rule-type">
                  {matchTypeLabel(rule.match_type)}
                </span>
                <code className="rule-value">{rule.match_value}</code>
                {rule.system ? (
                  <span className="tag">{t("rules.preset")}</span>
                ) : null}
                <span className="tag tag-scope">
                  {rule.profile_id === null
                    ? t("rules.scope.global.badge")
                    : t("rules.scope.only", {
                        name: profileName(rule.profile_id),
                      })}
                </span>
              </div>
              {rule.note ? <span className="muted small">{rule.note}</span> : null}
            </div>
            <select
              value={rule.action}
              onChange={(event) =>
                void patch(rule, { action: event.target.value as Action })
              }
              aria-label={t("rules.action.aria", { value: rule.match_value })}
            >
              {ACTIONS.map((item) => (
                <option key={item} value={item}>
                  {actionLabel(item)}
                </option>
              ))}
            </select>
            <div className="rule-buttons">
              <button
                type="button"
                className="icon-button"
                onClick={() => void move(index, -1)}
                disabled={index === 0}
                aria-label={t("rules.moveUp.aria")}
              >
                ↑
              </button>
              <button
                type="button"
                className="icon-button"
                onClick={() => void move(index, 1)}
                disabled={index === rules.length - 1}
                aria-label={t("rules.moveDown.aria")}
              >
                ↓
              </button>
              {rule.system ? (
                <span className="rule-locked">{t("rules.systemLocked")}</span>
              ) : (
                <button
                  type="button"
                  className="icon-button danger"
                  onClick={() => void remove(rule)}
                  aria-label={t("rules.delete.aria")}
                >
                  ×
                </button>
              )}
            </div>
          </li>
        ))}
      </ol>

      <form className="add-rule" onSubmit={add}>
        <label className="field">
          <span>{t("rules.matchType")}</span>
          <select
            value={matchType}
            onChange={(event) => setMatchType(event.target.value as MatchType)}
          >
            {MATCH_TYPES.map((item) => (
              <option key={item} value={item}>
                {matchTypeLabel(item)}
              </option>
            ))}
          </select>
        </label>
        <label className="field grow">
          <span>{t("rules.value")}</span>
          <input
            value={value}
            onChange={(event) => setValue(event.target.value)}
            placeholder={matchType === "ip_cidr" ? "10.0.0.0/8" : ".ru"}
            spellCheck={false}
          />
        </label>
        <label className="field">
          <span>{t("rules.action")}</span>
          <select
            value={action}
            onChange={(event) => setAction(event.target.value as Action)}
          >
            {ACTIONS.map((item) => (
              <option key={item} value={item}>
                {actionLabel(item)}
              </option>
            ))}
          </select>
        </label>
        <button type="submit" className="button" disabled={!value.trim()}>
          {t("rules.add")}
        </button>
      </form>
      <p className="muted small">
        {t("rules.add.scope", { scope: scopeLabel })}
      </p>

      <form className="test-rule" onSubmit={runTest}>
        <label className="field grow">
          <span>{t("rules.test.domain")}</span>
          <input
            value={testDomain}
            onChange={(event) => setTestDomain(event.target.value)}
            placeholder="example.ru"
            spellCheck={false}
          />
        </label>
        <label className="field">
          <span>{t("rules.test.process")}</span>
          <input
            value={testProcess}
            onChange={(event) => setTestProcess(event.target.value)}
            placeholder="firefox"
            spellCheck={false}
          />
        </label>
        <button type="submit" className="button" disabled={!testDomain.trim()}>
          {t("rules.test.submit")}
        </button>
      </form>
      {testResult === null ? (
        <p className="muted small">{t("rules.test.noMatch")}</p>
      ) : null}
      {testResult ? (
        <p className="small">
          {t("rules.test.match")}{" "}
          <code>{matchTypeLabel(testResult.match_type)}</code>{" "}
          <code>{testResult.match_value}</code> →{" "}
          <strong>{actionLabel(testResult.action)}</strong>
        </p>
      ) : null}
      <p className="muted small">{t("rules.test.note")}</p>
    </section>
  );
}
