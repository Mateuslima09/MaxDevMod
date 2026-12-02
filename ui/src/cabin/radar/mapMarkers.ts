import maplibregl from 'maplibre-gl'
import { liveMapShown } from '../maps/liveMap'
import { toLngLat } from '../maps/projection'
import { useLive } from '../state/store'
import { currentRadars, type Radar } from './radars'
import { useRadarSettings } from './settings'

/**
 * The speed cameras on the live map (Settings › Radar › Show on the map): a small amber marker for each within a
 * few kilometres of the truck, looked at every couple of seconds (a map holds hundreds; a few are near).
 */

/** How far from the truck cameras are shown (metres), and how often that's looked at (ms). */
const NEAR = 6000
const EVERY_MS = 2000

/** RadarAlert.tsx's RadarGlyph, as markup for a marker. */
const GLYPH =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">' +
  '<rect x="3" y="6" width="13" height="8" rx="2" fill="currentColor" stroke="none"/>' +
  '<circle cx="12.5" cy="10" r="2.2" fill="var(--radar-lens, #111)" stroke="none"/>' +
  '<path d="M16 8.5l3.5-1.6v6.2L16 11.5" fill="currentColor" stroke="none"/>' +
  '<path d="M8 14v7M5 21h6" stroke-linecap="round"/></svg>'

function marker(radar: Radar): maplibregl.Marker {
  const element = document.createElement('div')
  element.className = 'radar-marker'
  element.innerHTML = GLYPH
  if (radar.limit > 0) element.title = `${radar.limit} km/h`
  return new maplibregl.Marker({ element, pitchAlignment: 'viewport', rotationAlignment: 'viewport' }).setLngLat(
    toLngLat(radar.x, radar.z),
  )
}

/** Keeps the cameras near the truck on the map shown, from now. Returns the function that stops it. */
export function followRadarMarkers(): () => void {
  const shown = new Map<string, maplibregl.Marker>()
  let on: maplibregl.Map | null = null
  const clear = () => {
    shown.forEach((m) => m.remove())
    shown.clear()
  }
  const tick = () => {
    const map = liveMapShown()
    const truck = useLive.getState().telemetry
    if (map !== on) {
      clear()
      on = map
    }
    if (!map || !truck || !useRadarSettings.getState().onMap) {
      clear()
      return
    }
    const near = new Set<string>()
    for (const radar of currentRadars()) {
      if (Math.hypot(radar.x - truck.x, radar.z - truck.z) > NEAR) continue
      near.add(radar.id)
      if (!shown.has(radar.id)) shown.set(radar.id, marker(radar).addTo(map))
    }
    for (const [id, m] of shown) {
      if (near.has(id)) continue
      m.remove()
      shown.delete(id)
    }
  }
  const timer = setInterval(tick, EVERY_MS)
  return () => {
    clearInterval(timer)
    clear()
  }
}
