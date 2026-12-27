import maplibregl, { type GeoJSONSource } from 'maplibre-gl'
import 'maplibre-gl/dist/maplibre-gl.css'
import workerUrl from 'maplibre-gl/dist/maplibre-gl-csp-worker.js?url'
import { useEffect, useRef, useState } from 'react'
import type { JobMarketOffer } from '../../shared/host'
import { useLook } from '../state/hooks'
import { useText } from '../state/text'
import { jobPlaces } from './jobPlaces'
import { labelLines, placeLabels } from './labels'
import { type MapLabel, useMapData } from './mapData'
import { drawPlaceIcon, parsePlaceIcon } from './placeIcons'
import { usePlaces } from './places'
import { fromLngLat, toLngLat } from './projection'
import { planJobRoute } from './routeChange'
import { groundColor, mapStyle, OFFERED_SOURCE } from './style'
import './jobRouteMap.css'

maplibregl.setWorkerUrl(workerUrl)

type LngLat = [number, number]

/**
 * The job market's map (owner 2026-12-25: "a pessoa sabe de onde que ela está saindo e para onde que ela vai"): the
 * way from the job's sender to its receiver on the player's map, whole, from above. The player moves it as the Maps
 * app's ("igual um mapa mesmo de verdade"): dragged, the wheel or a pinch zooms, and buttons zoom, bring the whole way
 * back and make it taller. Its own map, not the live one (liveMap.ts is one map for every screen, on the truck): still
 * until it's touched. Nothing at all where the player has no map, or the map hasn't both places.
 */
export function JobRouteMap({ offer }: { offer: JobMarketOffer }) {
  const data = useMapData()
  const places = usePlaces()
  const { appearance } = useLook()
  const text = useText()
  const frame = useRef<HTMLDivElement>(null)
  const host = useRef<HTMLDivElement>(null)
  const shown = useRef<{ map: maplibregl.Map; whole: () => void } | null>(null)
  const [moved, setMoved] = useState(false)
  const [tall, setTall] = useState(false)
  const [failed, setFailed] = useState(false)
  const ends = data && !data.blank && places ? jobPlaces(offer, places, data.labels) : null
  // The offers come anew with every refresh: the same places, the same map.
  const key = ends ? JSON.stringify(ends) : null

  useEffect(() => {
    if (!host.current || !data || !key) return
    const { from, to } = JSON.parse(key) as NonNullable<typeof ends>
    // The phone's own light or dark, which the player may have set apart from the cab's.
    const phone = host.current.closest('.handset')?.classList
    const look = phone?.contains('appearance-light') ? 'light' : phone?.contains('appearance-dark') ? 'dark' : appearance
    let map: maplibregl.Map
    try {
      map = new maplibregl.Map({
        container: host.current,
        style: mapStyle(look, data),
        bounds: boundsOf([from.at, to.at]),
        fitBoundsOptions: FIT,
        // Moved and zoomed, never turned or tilted: north stays up.
        dragRotate: false,
        pitchWithRotate: false,
        touchPitch: false,
        keyboard: false,
        boxZoom: false,
        attributionControl: false,
        fadeDuration: 0,
        minZoom: MIN_ZOOM,
        maxZoom: MAX_ZOOM,
        maxBounds: around(data.bounds, [from.at, to.at]),
        canvasContextAttributes: { antialias: false },
      })
    } catch {
      setFailed(true)
      return
    }
    map.touchZoomRotate.disableRotation()
    // Let go, it stops nearly where it is: MapLibre's own glide threw this small map off its way.
    map.dragPan.enable({ linearity: 0.3, maxSpeed: 300, deceleration: 3000 })
    let gone = false
    let [bounds, touched] = [boundsOf([from.at, to.at]), false]
    const whole = (duration = 350) => {
      touched = false
      setMoved(false)
      map.fitBounds(bounds, { ...FIT, duration })
    }
    shown.current = { map, whole }
    setMoved(false)
    // The player's own hand (or the buttons, which say so themselves): the way isn't fitted over it.
    const move = () => {
      touched = true
      setMoved(true)
    }
    map.on('movestart', (event) => {
      if ((event as { originalEvent?: unknown; byHand?: boolean }).originalEvent || (event as { byHand?: boolean }).byHand) move()
    })
    // MapLibre starts the wheel's zoom without saying whose hand it was.
    map.getCanvasContainer().addEventListener('wheel', move, { passive: true })
    // Made taller or shorter: the whole way again, unless the player is looking somewhere.
    map.on('resize', () => {
      if (!touched) whole(0)
    })
    const fontFamily = getComputedStyle(host.current).fontFamily
    // The companies' and services' icons, drawn when the map first needs each (placeIcons.ts).
    map.on('styleimagemissing', ({ id }: { id: string }) => {
      const icon = parsePlaceIcon(id)
      if (!icon || map.hasImage(id)) return
      // Half the cab screen's size: this one is read in the hand.
      const pixelRatio = window.devicePixelRatio || 1
      map.addImage(id, drawPlaceIcon(icon.kind, icon.name, look, pixelRatio, fontFamily, 1), {
        pixelRatio: pixelRatio * 2,
      })
    })
    showNames(map, data.labels, look, fontFamily)
    pin('job-pin from', from.at, map)
    pin('job-pin to', to.at, map)
    const loaded = new Promise<void>((resolve) => map.once('load', () => resolve()))
    // A map read from the game as it runs hasn't the coasts: all but the roads' own ground would be sea.
    if (data.live)
      map.once('load', () => {
        for (const layer of ['beyond', 'sea', 'water']) map.setPaintProperty(layer, 'fill-color', groundColor(look))
      })
    const end = ({ at, node }: { at: LngLat; node?: string }) => {
      const [x, z] = fromLngLat(...at)
      return { node, x, z }
    }
    Promise.all([planJobRoute([end(from), end(to)]), loaded]).then(([way]) => {
      if (gone || !way || way.length < 2) return
      const line = way.map(([x, z]) => toLngLat(x, z))
      map.getSource<GeoJSONSource>(OFFERED_SOURCE)?.setData({
        type: 'Feature',
        properties: { picked: true, index: 0 },
        geometry: { type: 'LineString', coordinates: line },
      })
      bounds = boundsOf([from.at, to.at, ...line])
      if (!touched) whole(0)
    })
    return () => {
      gone = true
      shown.current = null
      map.remove()
    }
  }, [data, key, appearance])

  const zoom = (by: 1 | -1) => {
    const map = shown.current?.map
    map?.easeTo({ zoom: map.getZoom() + by, duration: 250 }, { byHand: true })
  }
  const stretch = () => {
    setTall(!tall)
    requestAnimationFrame(() => frame.current?.scrollIntoView({ block: tall ? 'nearest' : 'start' }))
  }

  if (!key || failed) return null
  return (
    <div ref={frame} className={tall ? 'job-route-map tall' : 'job-route-map'}>
      <div ref={host} className="job-route-canvas" />
      <div className="job-route-buttons">
        <button type="button" aria-label={tall ? 'Diminuir o mapa' : 'Aumentar o mapa'} onClick={stretch}>
          <svg viewBox="0 0 24 24" aria-hidden>
            <path d={tall ? 'M20 10h-6V4M4 14h6v6M14 10l6-6M10 14l-6 6' : 'M14 4h6v6M10 20H4v-6M20 4l-6 6M4 20l6-6'} />
          </svg>
        </button>
        <button type="button" aria-label={text.zoomIn} onClick={() => zoom(1)}>
          <svg viewBox="0 0 24 24" aria-hidden>
            <path d="M12 5v14M5 12h14" />
          </svg>
        </button>
        <button type="button" aria-label={text.zoomOut} onClick={() => zoom(-1)}>
          <svg viewBox="0 0 24 24" aria-hidden>
            <path d="M5 12h14" />
          </svg>
        </button>
      </div>
      {moved && (
        <button type="button" className="job-route-whole" onClick={() => shown.current?.whole()}>
          {text.recentre}
        </button>
      )}
      <div className="job-route-names">
        <span className="from">{offer.originCity}</span>
        <i aria-hidden>→</i>
        <span className="to">{offer.destCity}</span>
      </div>
    </div>
  )
}

/** Around the way: room for the pins, the buttons at the right and the names along the bottom. */
const FIT = { padding: { top: 26, right: 58, bottom: 58, left: 26 }, maxZoom: 13 }
/** From the whole of a big map down to a company's yard, as the Maps app (liveMap.ts). */
const MIN_ZOOM = 4
const MAX_ZOOM = 19

/** The player's map with half its size to spare each side: never lost in the empty beyond it. */
function around([west, south, east, north]: [number, number, number, number], ends: LngLat[]): [LngLat, LngLat] {
  const [[w, s], [e, n]] = boundsOf([[west, south], [east, north], ...ends])
  const [x, y] = [(e - w) / 2, (n - s) / 2]
  return [
    [w - x, Math.max(-85, s - y)],
    [e + x, Math.min(85, n + y)],
  ]
}

/** The towns' names, the biggest first, none over another; placed again as the map moves. */
function showNames(map: maplibregl.Map, labels: MapLabel[], look: 'light' | 'dark', fontFamily: string) {
  const measure = document.createElement('canvas').getContext('2d')
  if (measure) measure.font = `600 13px ${fontFamily}`
  const names = [...labels]
    .sort((a, b) => b.population - a.population)
    .map((label) => {
      const name = labelLines(label.name, label.localized).first
      const width = (measure?.measureText(name).width ?? name.length * 8) + 6
      return { name, at: label.at, width, marker: null as maplibregl.Marker | null }
    })
  let placed = -Infinity
  const place = () => {
    placed = performance.now()
    const { clientWidth, clientHeight } = map.getContainer()
    const boxes = names.map(({ at, width }) => {
      const { x, y } = map.project(at)
      const inView = x > -width && x < clientWidth + width && y > -20 && y < clientHeight + 20
      return inView ? { x, y, width, height: 18 } : null
    })
    const chosen = placeLabels(boxes, 8)
    names.forEach((one, index) => {
      if (chosen.has(index) && !one.marker) {
        const element = document.createElement('div')
        element.className = `job-town ${look}`
        element.textContent = one.name
        one.marker = new maplibregl.Marker({ element }).setLngLat(one.at).addTo(map)
      } else if (!chosen.has(index) && one.marker) {
        one.marker.remove()
        one.marker = null
      }
    })
  }
  map.on('move', () => {
    if (performance.now() - placed > 120) place()
  })
  map.on('moveend', place)
  place()
}

function pin(className: string, at: LngLat, map: maplibregl.Map) {
  const element = document.createElement('div')
  element.className = className
  new maplibregl.Marker({ element }).setLngLat(at).addTo(map)
}

function boundsOf(points: LngLat[]): [LngLat, LngLat] {
  let [west, south, east, north] = [Infinity, Infinity, -Infinity, -Infinity]
  for (const [lng, lat] of points) {
    ;[west, south, east, north] = [Math.min(west, lng), Math.min(south, lat), Math.max(east, lng), Math.max(north, lat)]
  }
  return [
    [west, south],
    [east, north],
  ]
}
