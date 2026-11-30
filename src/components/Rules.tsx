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
  type Rule,
} from "../lib/api";

interface Props {
  onError: (message: string | null) => void;
}

const MATCH_TYPES: Array<{ value: MatchType; label: string }> = [
  { value: "domain", label: "Domain (exact)" },
  { value: "suffix", label: "Domain suffix" },
  { value: "keyword", label: "Domain keyword" },
  { value: "regex", label: "Domain regex" },
  { value: "ip_cidr", label: "IP CIDR" },
  { value: "port", label: "Port" },
  { value: "process", label: "Process name" },
  { value: "rule_set", label: "Rule set" },
];

const ACTIONS: Array<{ value: Action; label: string }> = [
  { value: "proxy", label: "Proxy" },
  { value: "direct", label: "Direct" },
  { value: "block", label: "Block" },
];

export function Rules({ onError }: Props) {
  const [rules, setRules] = useState<Rule[]>([]);
  const [loading, setLoading] = useState(true);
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
      setRules(await listRules());
    } catch (error) {
      onError(errorText(error));
    } finally {
      setLoading(false);
    }
  }, [onError]);

  useEffect(() => {
    void reload();
  }, [reload]);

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
    if (!window.confirm(`Delete rule “${rule.match_value}”?`)) return;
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
        profile_id: null,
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
        await testRule(testDomain.trim(), testProcess.trim() || null),
      );
    } catch (error) {
      setTestResult(undefined);
      onError(errorText(error));
    }
  };

  return (
    <section className="panel" aria-labelledby="rules-title">
      <h2 id="rules-title">Rules</h2>
      <p className="muted small">
        Evaluated top to bottom, first match wins. Built-in presets can be
        disabled but not deleted.
      </p>

      {loading ? <p className="muted">Loading rules…</p> : null}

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
              aria-label={`Enable rule ${rule.match_value}`}
            />
            <div className="rule-main">
              <div className="rule-line">
                <span className="rule-type">{rule.match_type}</span>
                <code className="rule-value">{rule.match_value}</code>
                {rule.system ? <span className="tag">preset</span> : null}
              </div>
              {rule.note ? <span className="muted small">{rule.note}</span> : null}
            </div>
            <select
              value={rule.action}
              onChange={(event) =>
                void patch(rule, { action: event.target.value as Action })
              }
              aria-label={`Action for rule ${rule.match_value}`}
            >
              {ACTIONS.map((item) => (
                <option key={item.value} value={item.value}>
                  {item.label}
                </option>
              ))}
            </select>
            <div className="rule-buttons">
              <button
                type="button"
                className="icon-button"
                onClick={() => void move(index, -1)}
                disabled={index === 0}
                aria-label="Move rule up"
              >
                ↑
              </button>
              <button
                type="button"
                className="icon-button"
                onClick={() => void move(index, 1)}
                disabled={index === rules.length - 1}
                aria-label="Move rule down"
              >
                ↓
              </button>
              <button
                type="button"
                className="icon-button danger"
                onClick={() => void remove(rule)}
                disabled={rule.system}
                aria-label="Delete rule"
                title={rule.system ? "Preset rules cannot be deleted" : undefined}
              >
                ×
              </button>
            </div>
          </li>
        ))}
      </ol>

      <form className="add-rule" onSubmit={add}>
        <label className="field">
          <span>Match type</span>
          <select
            value={matchType}
            onChange={(event) => setMatchType(event.target.value as MatchType)}
          >
            {MATCH_TYPES.map((item) => (
              <option key={item.value} value={item.value}>
                {item.label}
              </option>
            ))}
          </select>
        </label>
        <label className="field grow">
          <span>Value</span>
          <input
            value={value}
            onChange={(event) => setValue(event.target.value)}
            placeholder={matchType === "ip_cidr" ? "10.0.0.0/8" : ".ru"}
            spellCheck={false}
          />
        </label>
        <label className="field">
          <span>Action</span>
          <select
            value={action}
            onChange={(event) => setAction(event.target.value as Action)}
          >
            {ACTIONS.map((item) => (
              <option key={item.value} value={item.value}>
                {item.label}
              </option>
            ))}
          </select>
        </label>
        <button type="submit" className="button" disabled={!value.trim()}>
          Add rule
        </button>
      </form>

      <form className="test-rule" onSubmit={runTest}>
        <label className="field grow">
          <span>Test a domain</span>
          <input
            value={testDomain}
            onChange={(event) => setTestDomain(event.target.value)}
            placeholder="example.ru"
            spellCheck={false}
          />
        </label>
        <label className="field">
          <span>Process (optional)</span>
          <input
            value={testProcess}
            onChange={(event) => setTestProcess(event.target.value)}
            placeholder="firefox"
            spellCheck={false}
          />
        </label>
        <button type="submit" className="button" disabled={!testDomain.trim()}>
          Test
        </button>
      </form>
      {testResult === null ? (
        <p className="muted small">No enabled rule matches locally.</p>
      ) : null}
      {testResult ? (
        <p className="small">
          Matches <code>{testResult.match_type}</code>{" "}
          <code>{testResult.match_value}</code> → <strong>{testResult.action}</strong>
        </p>
      ) : null}
      <p className="muted small">
        Local matching covers exact domains, suffixes, keywords and process
        names. Regex, CIDR, port and rule-set rules are skipped here because
        they are evaluated by sing-box, not by the UI.
      </p>
    </section>
  );
}
