import type { ItemId } from './items'
import { ITEM_PICTURES } from './pictures'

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

/** A thing's picture. */
export function ItemIcon({ id }: { id: ItemId }) {
  return <img className="item-photo" src={ITEM_PICTURES[id]} alt="" draggable={false} />
}
