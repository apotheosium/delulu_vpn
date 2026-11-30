import { useId } from "react";

interface Props {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  size?: "regular" | "small";
}

/** macOS-like switch. The native input stays focusable for keyboard users. */
export function Switch({ checked, onChange, label, size = "regular" }: Props) {
  const id = useId();
  return (
    <span className={`switch ${size === "small" ? "switch-small" : ""}`}>
      <input
        id={id}
        type="checkbox"
        role="switch"
        checked={checked}
        aria-checked={checked}
        aria-label={label}
        onChange={(event) => onChange(event.target.checked)}
      />
      <span className="switch-track" aria-hidden="true">
        <span className="switch-thumb" />
      </span>
    </span>
  );
}
