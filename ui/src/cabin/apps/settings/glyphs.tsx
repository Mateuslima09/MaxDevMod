import type { ReactNode } from 'react'

/**
 * The Settings app's glyphs, our own drawings in the current colour: silver on the list's graphite plates (not Apple's
 * symbols), and the list's chevrons.
 */

function TileGlyph({ children }: { children: ReactNode }) {
  return (
    <svg viewBox="0 0 24 24" width="70%" height="70%" fill="currentColor" aria-hidden>
      {children}
    </svg>
  )
}

/** Appearance: a circle half dark, half light. */
export function AppearanceGlyph() {
  return (
    <TileGlyph>
      <path d="M12 3.2a8.8 8.8 0 1 0 0 17.6 8.8 8.8 0 0 0 0-17.6Zm0 2a6.8 6.8 0 0 1 0 13.6Z" fillRule="evenodd" />
    </TileGlyph>
  )
}

/** Wallpaper: a flower of six petals. */
export function WallpaperGlyph() {
  return (
    <TileGlyph>
      {[0, 60, 120, 180, 240, 300].map((angle) => (
        <ellipse key={angle} cx="12" cy="6.9" rx="2.9" ry="4.1" transform={`rotate(${angle} 12 12)`} opacity="0.92" />
      ))}
      <circle cx="12" cy="12" r="2.4" fill="rgb(0 0 0 / 0.18)" />
    </TileGlyph>
  )
}

/** Dashboard: its widgets, a tall one beside two small ones. */
export function DashboardGlyph() {
  return (
    <TileGlyph>
      <rect x="3.5" y="4" width="8.2" height="16" rx="2.2" />
      <rect x="13.3" y="4" width="7.2" height="7.2" rx="2.2" />
      <rect x="13.3" y="12.8" width="7.2" height="7.2" rx="2.2" />
    </TileGlyph>
  )
}

/** Now Playing: a pair of beamed notes. */
export function NowPlayingGlyph() {
  return (
    <TileGlyph>
      <path d="M19.6 3.4v11.9a3 3 0 1 1-1.8-2.75V7.9l-8.2 1.9v7.5a3 3 0 1 1-1.8-2.75V6.5a1 1 0 0 1 .78-.98l9.8-2.27a1 1 0 0 1 1.22.98Z" />
    </TileGlyph>
  )
}

/** Sound: a speaker, and two waves leaving it. */
/** Adjust Screen: a screen with its corners pulled outward. */
export function ScreenFitGlyph() {
  return (
    <TileGlyph>
      <rect x="6.5" y="8" width="11" height="8" rx="1.4" />
      <path
        d="M3.5 7.5v-3h3M20.5 7.5v-3h-3M3.5 16.5v3h3M20.5 16.5v3h-3"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </TileGlyph>
  )
}

export function SoundGlyph() {
  return (
    <TileGlyph>
      <path d="M4 9.2h3.1l4.4-3.7a.7.7 0 0 1 1.15.54v11.92a.7.7 0 0 1-1.15.54L7.1 14.8H4a1 1 0 0 1-1-1V10.2a1 1 0 0 1 1-1Z" />
      <path
        d="M15.6 9a4.2 4.2 0 0 1 0 6M18.2 6.6a7.6 7.6 0 0 1 0 10.8"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
      />
    </TileGlyph>
  )
}

/** Reversing Camera: a camera, its lens, and the light on top. */
export function ReversingGlyph() {
  return (
    <TileGlyph>
      <path
        d="M4.6 7.4h3l1.3-2.1a1 1 0 0 1 .85-.48h4.5a1 1 0 0 1 .85.48l1.3 2.1h3a1.6 1.6 0 0 1 1.6 1.6v8.6a1.6 1.6 0 0 1-1.6 1.6H4.6A1.6 1.6 0 0 1 3 17.6V9a1.6 1.6 0 0 1 1.6-1.6Zm7.4 2.4a3.6 3.6 0 1 0 0 7.2 3.6 3.6 0 0 0 0-7.2Z"
        fillRule="evenodd"
      />
      <circle cx="12" cy="13.4" r="1.7" />
    </TileGlyph>
  )
}

/** Radar: a speed camera on its post (radar/RadarAlert.tsx's, as a tile's). */
export function RadarTileGlyph() {
  return (
    <TileGlyph>
      <path
        d="M5 6.5h10a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2Zm7.5 2a1.6 1.6 0 1 0 0 3.2 1.6 1.6 0 0 0 0-3.2Z"
        fillRule="evenodd"
      />
      <path d="M17.5 8.6 21 7v6l-3.5-1.6Z" />
      <path d="M7.9 13.5h1.8V20h2.1v1.6H5.8V20h2.1Z" />
    </TileGlyph>
  )
}

/** The chevron after a row that opens a page. */
export function ChevronGlyph({ back = false }: { back?: boolean }) {
  return (
    <svg
      viewBox="0 0 12 20"
      width="12"
      height="20"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      style={back ? { transform: 'scaleX(-1)' } : undefined}
      aria-hidden
    >
      <path d="m3 2.5 7 7.5-7 7.5" />
    </svg>
  )
}

/** The tick on a chosen option. */
export function CheckGlyph() {
  return (
    <svg
      viewBox="0 0 24 24"
      width="20"
      height="20"
      fill="none"
      stroke="currentColor"
      strokeWidth="3"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
    >
      <path d="m5 12.5 4.6 4.6L19 7.5" />
    </svg>
  )
}
