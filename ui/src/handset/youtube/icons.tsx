/**
 * The YouTube app's icons, drawn here (SVG, in the text's colour) in place of the emoji and symbols it had: those
 * look different on every PC's fonts, and some weren't there at all.
 */

const solid = { viewBox: '0 0 24 24', fill: 'currentColor', 'aria-hidden': true } as const
const line = {
  viewBox: '0 0 24 24',
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 2,
  strokeLinecap: 'round',
  strokeLinejoin: 'round',
  'aria-hidden': true,
} as const

export const PlayIcon = () => (
  <svg {...solid}>
    <path d="M8 5.6v12.8c0 .8.9 1.3 1.6.9l10-6.4a1.05 1.05 0 0 0 0-1.8l-10-6.4c-.7-.4-1.6.1-1.6.9Z" />
  </svg>
)

export const PauseIcon = () => (
  <svg {...solid}>
    <rect x="6" y="5" width="4.2" height="14" rx="1.2" />
    <rect x="13.8" y="5" width="4.2" height="14" rx="1.2" />
  </svg>
)

export const NextIcon = () => (
  <svg {...solid}>
    <path d="M5 6.5v11c0 .8.9 1.3 1.6.8l8-5.5a1 1 0 0 0 0-1.6l-8-5.5C5.9 5.2 5 5.7 5 6.5Z" />
    <rect x="16.5" y="5.5" width="2.6" height="13" rx="1" />
  </svg>
)

/** A round arrow with "10" in it: back (`forward` false) or on ten seconds. */
export const SkipIcon = ({ forward }: { forward: boolean }) => (
  <svg viewBox="0 0 24 24" aria-hidden>
    <g transform={forward ? 'matrix(-1 0 0 1 24 0)' : undefined}>
      <path d="M12 4.5a7.5 7.5 0 1 1-7.3 9.3" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
      <path d="M12 1.6v6l-4-3Z" fill="currentColor" />
    </g>
    <text x="12" y="15.4" textAnchor="middle" fontSize="7.2" fontWeight="700" fill="currentColor">
      10
    </text>
  </svg>
)

export const CloseIcon = () => (
  <svg {...line} strokeWidth={2.4}>
    <path d="M6 6l12 12M18 6 6 18" />
  </svg>
)

export const ChevronLeftIcon = () => (
  <svg {...line} strokeWidth={2.6}>
    <path d="M15 4.5 7.5 12l7.5 7.5" />
  </svg>
)

export const ChevronDownIcon = () => (
  <svg {...line} strokeWidth={2.6}>
    <path d="M4.5 8.5 12 16l7.5-7.5" />
  </svg>
)

export const SpeakerIcon = ({ level }: { level: 0 | 1 | 2 }) => (
  <svg {...line}>
    <path d="M11 5 6 9H3v6h3l5 4V5Z" fill="currentColor" />
    {level === 0 && <path d="m16 9.5 5 5m0-5-5 5" />}
    {level >= 1 && <path d="M15.5 9a4 4 0 0 1 0 6" />}
    {level === 2 && <path d="M18.5 6.5a7.5 7.5 0 0 1 0 11" />}
  </svg>
)

export const PhoneIcon = () => (
  <svg {...line}>
    <rect x="6.5" y="2.5" width="11" height="19" rx="2.6" />
    <path d="M10.5 18.2h3" />
  </svg>
)

export const TruckIcon = () => (
  <svg {...line}>
    <path d="M2.5 6.5h11v9h-11zM13.5 9.5h4l3.5 3.5v2.5h-7.5z" />
    <circle cx="6.5" cy="17.5" r="1.8" fill="currentColor" stroke="none" />
    <circle cx="17" cy="17.5" r="1.8" fill="currentColor" stroke="none" />
  </svg>
)

export const HistoryIcon = () => (
  <svg {...line}>
    <path d="M3.5 12a8.5 8.5 0 1 0 2.5-6" />
    <path d="M3 4v4h4M12 7.5V12l3 2" />
  </svg>
)

export const SearchIcon = () => (
  <svg {...line} strokeWidth={2.2}>
    <circle cx="10.5" cy="10.5" r="6.5" />
    <path d="m20 20-4.6-4.6" />
  </svg>
)

export const AlertIcon = () => (
  <svg {...line}>
    <circle cx="12" cy="12" r="9" />
    <path d="M12 7.5v5.5M12 16.4v.1" />
  </svg>
)

/** YouTube's logo: the red rounded play button (its wordmark is the app's own text beside it). */
export const YouTubeMark = () => (
  <svg viewBox="0 0 28 20" aria-hidden>
    <rect width="28" height="20" rx="5.6" fill="#ff0033" />
    <path d="M11.2 6v8l7-4z" fill="#fff" />
  </svg>
)
