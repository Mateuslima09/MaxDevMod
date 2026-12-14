import type { ItemId } from './items'

const strokeProps = {
  viewBox: '0 0 24 24',
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 1.9,
  strokeLinecap: 'round',
  strokeLinejoin: 'round',
  'aria-hidden': true,
} as const

export function BackpackLogoIcon() {
  return (
    <svg {...strokeProps}>
      <path d="M9 5V4a3 3 0 0 1 6 0v1" />
      <rect x="5" y="5" width="14" height="16" rx="4" />
      <path d="M5 12h14" />
      <rect x="9" y="14.5" width="6" height="3.5" rx="1" />
    </svg>
  )
}

export function CabinIcon() {
  return (
    <svg {...strokeProps}>
      <path d="M3 7h11v9H3zM14 10h4l3 3v3h-7z" />
      <circle cx="7" cy="18" r="1.8" />
      <circle cx="17.5" cy="18" r="1.8" />
    </svg>
  )
}

/**
 * Custom full-color SVG document icons for the Mochila inventory:
 * - `cnh`: Brazilian CNH Digital card (green/yellow header, 3x4 portrait, license fields)
 * - `notaFiscal`: Brazilian DANFE / NF-e freight invoice sheet with barcode
 */
export function ItemIcon({ id }: { id: ItemId }) {
  switch (id) {
    case 'cnh':
      return (
        <svg viewBox="0 0 28 28" aria-hidden="true">
          {/* Card base */}
          <rect x="2" y="5" width="24" height="18" rx="3" fill="#e6f4d7" stroke="#22c55e" strokeWidth="1.5" />
          {/* Official green top band + yellow stripe */}
          <path d="M2 8a3 3 0 0 1 3-3h18a3 3 0 0 1 3 3v2H2V8Z" fill="#15803d" />
          <rect x="2" y="9.8" width="24" height="1.3" fill="#facc15" />
          {/* 3x4 photo box */}
          <rect x="4.5" y="12.5" width="6.2" height="7.5" rx="1" fill="#ffffff" stroke="#166534" strokeWidth="0.9" />
          <circle cx="7.6" cy="15.2" r="1.4" fill="#1d4ed8" />
          <path d="M5.4 19.2c.4-1.5 1.3-2.1 2.2-2.1s1.8.6 2.2 2.1Z" fill="#1d4ed8" />
          {/* Text lines + category badge */}
          <rect x="12.5" y="13" width="7.5" height="1.5" rx="0.7" fill="#14532d" />
          <rect x="12.5" y="15.7" width="10.5" height="1.3" rx="0.6" fill="#475569" />
          <rect x="12.5" y="18.2" width="6.5" height="1.3" rx="0.6" fill="#dc2626" />
          <rect x="20.4" y="12.5" width="3.6" height="3.2" rx="0.8" fill="#facc15" />
        </svg>
      )
    case 'crv':
      return (
        <svg viewBox="0 0 28 28" aria-hidden="true">
          {/* Official green-tinted CRLV-e / CRV sheet */}
          <rect x="4" y="2.5" width="20" height="23" rx="2.5" fill="#ecfdf5" stroke="#10b981" strokeWidth="1.4" />
          {/* Blue-green header */}
          <path d="M4 5a2.5 2.5 0 0 1 2.5-2.5h15A2.5 2.5 0 0 1 24 5v2.8H4V5Z" fill="#0b4a9c" />
          {/* Mini Mercosul plate badge */}
          <rect x="7" y="9.5" width="14" height="5" rx="1" fill="#ffffff" stroke="#0f172a" strokeWidth="1" />
          <rect x="7.5" y="10" width="13" height="1.3" fill="#003399" />
          <rect x="9.5" y="12.2" width="9" height="1.4" rx="0.5" fill="#0f172a" />
          {/* Truck & registration lines */}
          <rect x="7" y="16.8" width="10" height="1.5" rx="0.7" fill="#0d6e43" />
          <rect x="7" y="19.6" width="14" height="1.3" rx="0.6" fill="#64748b" />
          <rect x="7" y="22" width="8.5" height="1.3" rx="0.6" fill="#15803d" />
        </svg>
      )
    case 'notaFiscal':
      return (
        <svg viewBox="0 0 28 28" aria-hidden="true">
          {/* Crisp white DANFE sheet */}
          <path
            d="M6 3h11l5 5v17a1.5 1.5 0 0 1-1.5 1.5h-14A1.5 1.5 0 0 1 5 25V4.5A1.5 1.5 0 0 1 6.5 3Z"
            fill="#f8fafc"
            stroke="#94a3b8"
            strokeWidth="1.4"
          />
          {/* Folded corner */}
          <path d="M17 3v5h5" fill="#cbd5e1" stroke="#94a3b8" strokeWidth="1.2" strokeLinejoin="round" />
          {/* DANFE header bar */}
          <rect x="7.5" y="6.5" width="7.5" height="2.4" rx="0.6" fill="#1d4ed8" />
          {/* Document lines */}
          <rect x="7.5" y="11" width="12" height="1.4" rx="0.6" fill="#334155" />
          <rect x="7.5" y="13.8" width="9.5" height="1.4" rx="0.6" fill="#64748b" />
          <rect x="7.5" y="16.6" width="11.5" height="1.4" rx="0.6" fill="#64748b" />
          {/* Barcode at bottom */}
          <g fill="#0f172a">
            <rect x="7.5" y="20" width="1.1" height="3.5" />
            <rect x="9.5" y="20" width="0.7" height="3.5" />
            <rect x="11" y="20" width="1.4" height="3.5" />
            <rect x="13.3" y="20" width="0.8" height="3.5" />
            <rect x="14.9" y="20" width="1.3" height="3.5" />
            <rect x="17.1" y="20" width="0.7" height="3.5" />
            <rect x="18.6" y="20" width="1.2" height="3.5" />
          </g>
        </svg>
      )
    case 'tecladoCentral':
      return (
        <svg viewBox="0 0 28 28" aria-hidden="true">
          {/* The tracker's keypad: dark body, green LCD, keys */}
          <rect x="3" y="4" width="22" height="20" rx="4" fill="#2b2d31" />
          <rect x="6" y="6.5" width="16" height="5.5" rx="1" fill="#9db86a" />
          <rect x="7.5" y="8" width="8" height="1.1" fill="#1f2a14" />
          <rect x="7.5" y="10" width="5" height="1" fill="#1f2a14" />
          <g fill="#f4f4f4">
            <rect x="6" y="14" width="3.6" height="3" rx="0.8" />
            <rect x="11.2" y="14" width="3.6" height="3" rx="0.8" />
            <rect x="16.4" y="14" width="3.6" height="3" rx="0.8" />
            <rect x="6" y="18.6" width="3.6" height="3" rx="0.8" />
            <rect x="11.2" y="18.6" width="3.6" height="3" rx="0.8" />
          </g>
          <rect x="16.4" y="18.6" width="3.6" height="3" rx="0.8" fill="#22a447" />
          <circle cx="22.6" cy="16" r="1.2" fill="#e2342f" />
        </svg>
      )
  }
}
