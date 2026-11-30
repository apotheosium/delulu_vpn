import { useEffect, useRef } from "react";
import { t } from "../i18n";

interface Props {
  title: string;
  text?: string;
  confirmLabel?: string;
  danger?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

/**
 * In-app confirmation. Native `window.confirm` is not reliable inside the
 * WebKitGTK webview: it can block the page with no visible dialog.
 */
export function Confirm({ title, text, confirmLabel, danger, onConfirm, onCancel }: Props) {
  const cancelRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    cancelRef.current?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onCancel]);

  return (
    <div className="overlay" role="presentation" onMouseDown={onCancel}>
      <div
        className="dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="dialog-title"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <p className="dialog-title" id="dialog-title">
          {title}
        </p>
        {text ? <p className="dialog-text">{text}</p> : null}
        <div className="dialog-actions">
          <button type="button" className="btn" onClick={onCancel} ref={cancelRef}>
            {t("dialog.cancel")}
          </button>
          <button
            type="button"
            className={`btn ${danger ? "btn-danger" : "btn-primary"}`}
            onClick={onConfirm}
          >
            {confirmLabel ?? t("dialog.delete")}
          </button>
        </div>
      </div>
    </div>
  );
}
