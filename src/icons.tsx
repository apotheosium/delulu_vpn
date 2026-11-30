/** Inline 16px stroke icons. No icon fonts, no external assets. */
import type { SVGProps } from "react";

type Props = SVGProps<SVGSVGElement>;

function base(props: Props) {
  return {
    width: 16,
    height: 16,
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.7,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
    ...props,
  };
}

export const IconDashboard = (props: Props) => (
  <svg {...base(props)}>
    <path d="M4 12.5 12 5l8 7.5" />
    <path d="M6.5 11v7.5h11V11" />
  </svg>
);

export const IconRules = (props: Props) => (
  <svg {...base(props)}>
    <path d="M4 7h16M4 12h10M4 17h13" />
  </svg>
);

export const IconSettings = (props: Props) => (
  <svg {...base(props)}>
    <path d="M5 7h9M18 7h1M5 17h4M13 17h6M5 12h2M11 12h8" />
    <circle cx="16" cy="7" r="2" />
    <circle cx="11" cy="17" r="2" />
    <circle cx="9" cy="12" r="2" />
  </svg>
);

export const IconLogs = (props: Props) => (
  <svg {...base(props)}>
    <rect x="4" y="5" width="16" height="14" rx="2.5" />
    <path d="m8 10 2.5 2.5L8 15M12.5 15H16" />
  </svg>
);

export const IconPencil = (props: Props) => (
  <svg {...base(props)}>
    <path d="M4.5 19.5h4l10-10a2.1 2.1 0 0 0-3-3l-11 11z" />
  </svg>
);

export const IconTrash = (props: Props) => (
  <svg {...base(props)}>
    <path d="M5 7h14M9 7V5.5h6V7M6.5 7l.8 12h9.4l.8-12M10.5 11v4.5M13.5 11v4.5" />
  </svg>
);

export const IconPlus = (props: Props) => (
  <svg {...base(props)}>
    <path d="M12 5.5v13M5.5 12h13" />
  </svg>
);

export const IconCheck = (props: Props) => (
  <svg {...base(props)}>
    <path d="m5 12.5 4.5 4.5L19 7" />
  </svg>
);

export const IconChevron = (props: Props) => (
  <svg {...base(props)}>
    <path d="m9 6 6 6-6 6" />
  </svg>
);

export const IconUp = (props: Props) => (
  <svg {...base(props)}>
    <path d="M12 19V5M6.5 10.5 12 5l5.5 5.5" />
  </svg>
);

export const IconDown = (props: Props) => (
  <svg {...base(props)}>
    <path d="M12 5v14M6.5 13.5 12 19l5.5-5.5" />
  </svg>
);

export const IconShield = (props: Props) => (
  <svg {...base(props)}>
    <path d="M12 4.5 5.5 7v5.5c0 3.6 2.7 6.4 6.5 7.5 3.8-1.1 6.5-3.9 6.5-7.5V7z" />
  </svg>
);

export const IconRefresh = (props: Props) => (
  <svg {...base(props)}>
    <path d="M19 12a7 7 0 1 1-2.1-5" />
    <path d="M19 5v4h-4" />
  </svg>
);

export const IconClose = (props: Props) => (
  <svg {...base(props)}>
    <path d="m6 6 12 12M18 6 6 18" />
  </svg>
);
