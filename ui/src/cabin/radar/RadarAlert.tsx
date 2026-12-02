import { languageOf } from '../state/strings'
import { useLive } from '../state/store'
import { useRadarAlert } from './follow'
import { RADAR_WORDS, roundedMetres } from './words'
import './radar.css'

/**
 * The radar warning on the cab's screen, over whatever it shows (owner 2026-12-02): a card at the top with the
 * camera, how far it is (counting down, with a bar running out), and its limit as the road's sign shows it. Red
 * and pulsing while the truck is over the limit ("Reduza a velocidade"); green for a moment as it's passed.
 */
export function RadarAlert() {
  const shown = useRadarAlert((state) => state.shown)
  const words = RADAR_WORDS[languageOf(useLive((state) => state.gameLanguage))]
  if (!shown) return null
  const left = shown.from > 0 ? Math.max(0, Math.min(1, shown.distance / shown.from)) : 0
  const state = shown.passed ? 'passed' : shown.over ? 'over' : 'near'
  return (
    <div className={`radar-alert ${state}`} role="alert">
      <span className="radar-alert-icon" aria-hidden>
        <RadarGlyph />
      </span>
      <span className="radar-alert-words">
        <span className="radar-alert-title">
          {shown.saved ? words.saved : `${words.radar} ${shown.passed ? '' : words.ahead}`}
          {shown.over && !shown.passed && ` · ${roundedMetres(shown.distance)} m`}
        </span>
        <span className="radar-alert-detail">
          {shown.saved
            ? words.savedNote
            : shown.passed
              ? '✓'
              : shown.over
                ? words.slowDown
                : `${roundedMetres(shown.distance)} m`}
        </span>
      </span>
      {shown.limit > 0 && (
        <span className="radar-alert-limit" aria-label={`${shown.limit} km/h`}>
          {shown.limit}
        </span>
      )}
      <span className="radar-alert-bar" aria-hidden>
        <span style={{ transform: `scaleX(${left})` }} />
      </span>
    </div>
  )
}

/** A speed camera on its post, its lens flashing. */
export function RadarGlyph() {
  return (
    <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" strokeWidth="1.8">
      <rect x="3" y="6" width="13" height="8" rx="2" fill="currentColor" stroke="none" />
      <circle cx="12.5" cy="10" r="2.2" fill="var(--radar-lens, #111)" stroke="none" />
      <path d="M16 8.5l3.5-1.6v6.2L16 11.5" fill="currentColor" stroke="none" />
      <path d="M8 14v7M5 21h6" strokeLinecap="round" />
      <path d="M19.5 3.5l1.5-1.5M21 6.5h1.6M17.5 2.6V1" strokeLinecap="round" />
    </svg>
  )
}
