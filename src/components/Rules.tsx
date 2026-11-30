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
import { actionLabel, matchTypeLabel, matchTypeShort, t } from "../i18n";
import { Switch } from "./Switch";
import { Confirm } from "./Confirm";
import { IconDown, IconTrash, IconUp } from "../icons";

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
  const [pendingDelete, setPendingDelete] = useState<Rule | null>(null);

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
    onError(null);
    try {
      await deleteRule(rule.id);
      setPendingDelete(null);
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
        await testRule(testDomain.trim(), testProcess.trim() || null, scope),
      );
    } catch (error) {
      setTestResult(undefined);
      onError(errorText(error));
    }
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>{t("rules.title")}</h1>
          <p>{t("rules.subtitle")}</p>
        </div>
      </header>

      <div className="toolbar">
        <div
          className="segmented"
          role="group"
          aria-label={t("rules.scope.aria")}
        >
          <button
            type="button"
            className={scope === null ? "segment-active" : ""}
            onClick={() => setScope(null)}
            aria-pressed={scope === null}
          >
            {t("rules.scope.global")}
          </button>
          {profiles.map((profile) => (
            <button
              key={profile.id}
              type="button"
              className={scope === profile.id ? "segment-active" : ""}
              onClick={() => setScope(profile.id)}
              aria-pressed={scope === profile.id}
              title={
                profile.id === activeId
                  ? t("dashboard.profiles.active")
                  : undefined
              }
            >
              {profile.id === activeId ? (
                <span className="segment-dot" aria-hidden="true" />
              ) : null}
              {profile.name}
            </button>
          ))}
        </div>
        <span className="toolbar-note">{t("rules.scope.priority")}</span>
      </div>

      <section className="card list" aria-busy={loading}>
        {loading ? (
          <p className="empty-text padded">{t("rules.loading")}</p>
        ) : rules.length === 0 ? (
          <div className="empty">
            <p className="empty-title">{t("rules.empty.title")}</p>
            <p className="empty-text">{t("rules.empty.text")}</p>
          </div>
        ) : (
          <ul className="rule-list">
            {rules.map((rule, index) => (
              <li
                key={rule.id}
                className={`rule-row ${rule.enabled ? "" : "rule-row-off"}`}
              >
                <Switch
                  checked={rule.enabled}
                  onChange={(enabled) => void patch(rule, { enabled })}
                  label={t("rules.enable.aria", { value: rule.match_value })}
                  size="small"
                />

                <div className="rule-body">
                  <div className="rule-head">
                    <span className="chip">
                      {matchTypeShort(rule.match_type)}
                    </span>
                    <code className="rule-value">{rule.match_value}</code>
                    {rule.profile_id === null ? null : (
                      <span className="chip chip-plain">
                        {t("rules.scope.only", {
                          name: profileName(rule.profile_id),
                        })}
                      </span>
                    )}
                    {rule.system ? (
                      <span className="chip chip-ghost">
                        {t("rules.preset")}
                      </span>
                    ) : null}
                  </div>
                  {rule.note ? (
                    <div className="rule-note">{rule.note}</div>
                  ) : null}
                </div>

                <div className="rule-actions">
                  <select
                    className={`action-select action-${rule.action}`}
                    value={rule.action}
                    onChange={(event) =>
                      void patch(rule, {
                        action: event.target.value as Action,
                      })
                    }
                    aria-label={t("rules.action.aria", {
                      value: rule.match_value,
                    })}
                  >
                    {ACTIONS.map((item) => (
                      <option key={item} value={item}>
                        {actionLabel(item)}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={() => void move(index, -1)}
                    disabled={index === 0}
                    aria-label={t("rules.moveUp.aria")}
                  >
                    <IconUp />
                  </button>
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={() => void move(index, 1)}
                    disabled={index === rules.length - 1}
                    aria-label={t("rules.moveDown.aria")}
                  >
                    <IconDown />
                  </button>
                  {rule.system ? (
                    <span className="rule-locked" aria-hidden="true" />
                  ) : (
                    <button
                      type="button"
                      className="icon-btn icon-btn-danger"
                      onClick={() => setPendingDelete(rule)}
                      aria-label={t("rules.delete.aria")}
                    >
                      <IconTrash />
                    </button>
                  )}
                </div>
              </li>
            ))}
          </ul>
        )}
      </section>

      <h2 className="section-title">{t("rules.add.title")}</h2>
      <form className="card form-card" onSubmit={add}>
        <div className="form-row">
          <label className="field field-sm">
            <span>{t("rules.matchType")}</span>
            <select
              value={matchType}
              onChange={(event) =>
                setMatchType(event.target.value as MatchType)
              }
            >
              {MATCH_TYPES.map((item) => (
                <option key={item} value={item}>
                  {matchTypeLabel(item)}
                </option>
              ))}
            </select>
          </label>
          <label className="field field-grow">
            <span>{t("rules.value")}</span>
            <input
              value={value}
              onChange={(event) => setValue(event.target.value)}
              placeholder={matchType === "ip_cidr" ? "10.0.0.0/8" : ".ru"}
              spellCheck={false}
            />
          </label>
          <label className="field field-sm">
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
        </div>
        <div className="form-footer">
          <span className="note">{t("rules.add.scope", { scope: scopeLabel })}</span>
          <button
            type="submit"
            className="btn btn-primary"
            disabled={!value.trim()}
          >
            {t("rules.add")}
          </button>
        </div>
      </form>

      <h2 className="section-title">{t("rules.test.title")}</h2>
      <form className="card form-card" onSubmit={runTest}>
        <div className="form-row">
          <label className="field field-grow">
            <span>{t("rules.test.domain")}</span>
            <input
              value={testDomain}
              onChange={(event) => setTestDomain(event.target.value)}
              placeholder="example.ru"
              spellCheck={false}
            />
          </label>
          <label className="field field-sm">
            <span>{t("rules.test.process")}</span>
            <input
              value={testProcess}
              onChange={(event) => setTestProcess(event.target.value)}
              placeholder="firefox"
              spellCheck={false}
            />
          </label>
          <button
            type="submit"
            className="btn"
            disabled={!testDomain.trim()}
          >
            {t("rules.test.submit")}
          </button>
        </div>
        {testResult === null ? (
          <p className="note">{t("rules.test.noMatch")}</p>
        ) : null}
        {testResult ? (
          <p className="test-result">
            {t("rules.test.match")}{" "}
            <span className="chip">{matchTypeLabel(testResult.match_type)}</span>{" "}
            <code>{testResult.match_value}</code> →{" "}
            <span className={`chip chip-action action-${testResult.action}`}>
              {actionLabel(testResult.action)}
            </span>
          </p>
        ) : null}
        <p className="note">{t("rules.test.note")}</p>
      </form>

      {pendingDelete ? (
        <Confirm
          title={t("rules.delete.title")}
          text={t("rules.delete.confirm", { value: pendingDelete.match_value })}
          danger
          confirmLabel={t("dialog.delete")}
          onCancel={() => setPendingDelete(null)}
          onConfirm={() => void remove(pendingDelete)}
        />
      ) : null}
    </div>
  );
}
