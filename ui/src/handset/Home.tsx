import { type PointerEvent, type ReactNode, type RefObject, Suspense, useEffect, useMemo, useRef, useState } from 'react'
import { formatGameTime } from '../shared/format'
import { cabClock } from '../shared/host'
import { MapView } from './lazy'
import { NowPlayingWidget } from '../cabin/dashboard/widgets'
import { useTemperature } from '../cabin/dashboard/useTemperature'
import { nearestCity } from '../cabin/dashboard/destination'
import { formatTemperature } from '../cabin/dashboard/temperature'
import { weatherView } from '../cabin/dashboard/weather'
import { WeatherGlyph } from '../cabin/dashboard/WeatherGlyph'
import { EMPTY, useDestinationView } from '../cabin/dashboard/widgetState'
import { useMapData } from '../cabin/maps/mapData'
import { useLive } from '../cabin/state/store'
import { useText } from '../cabin/state/text'
import { type AppId, AppIcon } from './icons'
import { arrange, type Device, type HomeLayout, isDefault, move, type Slot } from './homeLayout'
import { type Prefs, setPrefs, speed, speedUnit, usePrefs } from './prefs'
import { Scaled } from './Scaled'

/** How much smaller the minimap draws the cab's map. */
const MINIMAP_SCALE = 0.45
/** How far a drag goes before it's a swipe to the other page, not a tap (px). */
const SWIPE = 50
/** How far a pointer moves before it's a drag, not a tap (px): a finger's tap wanders a little. */
const DRAG = 14

/** The home screen's page last shown: back from an app, the phone is on the page it was left on (owner 2026-11-11:
 * out of TikTok, on the second page, it went back to the first, "to drag again each time"). */
let lastPage = 0

export interface HomeWords {
  apps: Record<AppId, string>
  /** The home screen's other page, by its corner buttons. */
  pageBack: string
  pageNext: string
  days: string[]
  noGame: string
  openMap: string
  /** Stops arranging the icons. */
  editDone: string
}

/**
 * The home screen as the iPhone's (owner 2026-11-03: "everything as on the iPhone", and "a second screen for
 * more apps"): its pages side by side, swiped from one to the other (a finger, or the mouse dragged with the
 * screen's key held), their dots, and the dock under them. The first page has the widgets (the time, the
 * weather or the truck, what plays, where the truck is headed) and the apps; the second, the map.
 */

export function Home({
  words,
  open,
  units,
  remote,
  ipad = false,
}: {
  words: HomeWords
  open: (app: AppId) => void
  units: Prefs['units']
  remote: boolean
  ipad?: boolean
}) {
  const device: Device = ipad ? 'ipad' : 'phone'
  const prefs = usePrefs()
  const saved = ipad ? prefs.homeIpad : prefs.homePhone
  const layout = useMemo(() => arrange(saved, device), [saved, device])
  const pageCount = layout.pages.length
  const [rawPage, showPage] = useState(lastPage)
  const page = Math.min(rawPage, pageCount - 1)
  const setPage = (next: number) => {
    const clamped = Math.max(0, Math.min(pageCount - 1, next))
    lastPage = clamped
    showPage(clamped)
  }
  const home = useRef<HTMLElement>(null)
  const pages = useRef<HTMLDivElement>(null)
  const edit = useArrange({ layout, device, page, setPage, home, pages })
  const swipe = useSwipe(page, setPage, pageCount, edit.holding)
  const tap = (app: AppId) => {
    if (!edit.editing) open(app)
  }
  const icons = (p: number) => <Icons apps={layout.pages[p] ?? []} page={p} words={words} open={tap} edit={edit} />
  const dots = Array.from({ length: pageCount }, (_, dot) => dot)
  const mapCard = (className: string) => (
    <button type="button" className={`ios-widget ios-widget-map ios-map-card ${className}`} onClick={() => tap('maps')}>
      <AppIcon id="maps" />
      <span className="ios-arrival-title">{words.apps.maps}</span>
      <span className="ios-widget-kicker">{words.openMap}</span>
    </button>
  )
  const pageW = `${100 / pageCount}%`

  return (
    <section
      ref={home}
      className={`ios-home${ipad ? ' ipad-home' : ''}${edit.editing ? ' editing' : ''}`}
      {...edit.handlers}
    >
      {edit.editing && (
        <button type="button" className="ios-edit-done" onClick={edit.done}>
          {words.editDone}
        </button>
      )}
      <div className="ios-pages" ref={pages} {...swipe.handlers}>
        <div
          className="ios-track"
          style={{
            width: `${pageCount * 100}%`,
            transform: `translateX(calc(${-(page * 100) / pageCount}% + ${swipe.offset}px))`,
          }}
        >
          {ipad ? (
            <>
              {/* iPad Page 1: Clean iPadOS widgets + primary apps */}
              <div className="ios-page ipad-page" style={{ width: pageW }}>
                <div className="ipad-widgets">
                  <div className="ipad-widgets-top">
                    <ClockWidget days={words.days} />
                    <WeatherOrTruckWidget units={units} noGame={words.noGame} />
                  </div>
                  <div className="ipad-widgets-bottom">
                    <div className="ios-widget ios-widget-music ipad-widget-music">
                      <NowPlayingWidget onOpenApp={open} />
                    </div>
                    <ArrivalWidget />
                  </div>
                </div>
                {icons(0)}
              </div>
              {/* iPad Page 2: Live minimap + new/extra apps (and room for future apps) */}
              <div className="ios-page ipad-page" style={{ width: pageW }}>
                {remote ? (
                  mapCard('ipad-widget-map')
                ) : (
                  <Scaled scale={0.5} className="ios-widget ios-widget-map ipad-widget-map">
                    {(page === 1 || swipe.offset !== 0) && (
                      <Suspense fallback={null}>
                        <MapView />
                      </Suspense>
                    )}
                  </Scaled>
                )}
                {icons(1)}
              </div>
            </>
          ) : (
            <>
              <div className="ios-page" style={{ width: pageW }}>
                <div className="ios-widget-row">
                  <ClockWidget days={words.days} />
                  <WeatherOrTruckWidget units={units} noGame={words.noGame} />
                </div>
                <div className="ios-widget ios-widget-music">
                  <NowPlayingWidget onOpenApp={open} />
                </div>
                <ArrivalWidget />
                {icons(0)}
              </div>
              <div className="ios-page" style={{ width: pageW }}>
                {/* The map following the truck, its route on it (owner 2026-11-02: "a tiny minimap, the route"); drawn
                    only while its page shows (or is swiped to): a map costs the GPU, which the game needs. On the
                    player's own phone, a card that opens Maps: the map drawn as the page was swiped held a phone for
                    seconds (its report: 2.7 s, 2 frames a second). */}
                {remote ? (
                  mapCard('')
                ) : (
                  <Scaled scale={MINIMAP_SCALE} className="ios-widget ios-widget-map">
                    {(page === 1 || swipe.offset !== 0) && (
                      <Suspense fallback={null}>
                        <MapView />
                      </Suspense>
                    )}
                  </Scaled>
                )}
                {icons(1)}
              </div>
              <div className="ios-page" style={{ width: pageW }}>
                {icons(2)}
              </div>
            </>
          )}
        </div>
      </div>
      <div className="ios-dots" role="tablist">
        {/* The other page by a tap, in the corner (owner 2026-11-11: a drag with the mouse doesn't always take). */}
        <button
          type="button"
          className="ios-page-arrow left"
          aria-label={words.pageBack}
          disabled={page === 0}
          onClick={() => setPage(page - 1)}
        >
          <svg viewBox="0 0 12 20" aria-hidden>
            <path d="M9 3 3 10l6 7" />
          </svg>
        </button>
        <button
          type="button"
          className="ios-page-arrow right"
          aria-label={words.pageNext}
          disabled={page === pageCount - 1}
          onClick={() => setPage(page + 1)}
        >
          <svg viewBox="0 0 12 20" aria-hidden>
            <path d="M3 3l6 7-6 7" />
          </svg>
        </button>
        {dots.map((dot) => (
          <button
            key={dot}
            type="button"
            role="tab"
            aria-selected={dot === page}
            aria-label={String(dot + 1)}
            className={dot === page ? 'on' : undefined}
            onClick={() => setPage(dot)}
          />
        ))}
      </div>
      <nav className={`ios-dock${ipad ? ' ipad-dock' : ''}`} data-where="dock">
        {layout.dock.map((id, index) => (
          <button
            key={id}
            type="button"
            className={edit.classOf(id, 'ios-app')}
            onClick={() => tap(id)}
            aria-label={words.apps[id]}
            data-app={id}
            data-where="dock"
            data-index={index}
          >
            <AppIcon id={id} />
          </button>
        ))}
      </nav>
      {edit.drag && (
        <div className="ios-drag-ghost" style={{ left: edit.drag.x, top: edit.drag.y }} aria-hidden>
          <AppIcon id={edit.drag.app} />
        </div>
      )}
    </section>
  )
}

function Icons({
  apps,
  page,
  words,
  open,
  edit,
}: {
  apps: readonly AppId[]
  page: number
  words: HomeWords
  open: (app: AppId) => void
  edit: Arranging
}) {
  return (
    <nav className="ios-grid" data-where="page" data-page={page}>
      {apps.map((id, index) => (
        <button
          key={id}
          type="button"
          className={edit.classOf(id, 'ios-app')}
          onClick={() => open(id)}
          data-app={id}
          data-where="page"
          data-page={page}
          data-index={index}
        >
          <AppIcon id={id} />
          <span className="ios-app-label">{words.apps[id]}</span>
        </button>
      ))}
    </nav>
  )
}

/** How long a finger rests on an icon before the icons shake to be moved, as on the iPhone (ms). */
const HOLD = 450
/** How long an icon held at the screen's side waits before the next page comes (ms). */
const EDGE_WAIT = 550
/** How close to the screen's side that is (px). */
const EDGE = 22
/** How far a held icon moves before it follows the finger (px). */
const LIFT = 6

type Arranging = ReturnType<typeof useArrange>

/**
 * Arranging the home screen as on the iPhone (owner 2026-12-06: "take the icon with the finger and put it where I
 * want, on screen 1 or 2, lower down"): a finger held on an icon makes them all shake; one then follows the finger,
 * and goes where it's let go: further along its page, onto another (held at the screen's side, the next page comes),
 * into the dock or out of it. "Done" stops it. Kept in the phone's settings, as the player left it.
 */
function useArrange({
  layout,
  device,
  page,
  setPage,
  home,
  pages,
}: {
  layout: HomeLayout
  device: Device
  page: number
  setPage: (page: number) => void
  home: RefObject<HTMLElement | null>
  pages: RefObject<HTMLDivElement | null>
}) {
  const [editing, setEditing] = useState(false)
  const [drag, setDrag] = useState<{ app: AppId; x: number; y: number; over: string | null } | null>(null)
  /** The icon under the finger, held or pressed while arranging, and where the finger went down. */
  const held = useRef<{ app: AppId; x: number; y: number; id: number } | null>(null)
  const pressStart = useRef<{ app: AppId; x: number; y: number; id: number } | null>(null)
  const holdTimer = useRef<number | undefined>(undefined)
  const edgeTimer = useRef<number | undefined>(undefined)
  const edgeSide = useRef(0)
  const pageNow = useRef(page)
  pageNow.current = page

  const clearHold = () => {
    window.clearTimeout(holdTimer.current)
    holdTimer.current = undefined
  }
  const clearEdge = () => {
    window.clearTimeout(edgeTimer.current)
    edgeTimer.current = undefined
    edgeSide.current = 0
  }
  useEffect(
    () => () => {
      clearHold()
      clearEdge()
    },
    [],
  )

  /** Where in the home screen the finger is, in its own pixels (the phone is drawn scaled). */
  const local = (clientX: number, clientY: number) => {
    const box = home.current?.getBoundingClientRect()
    const width = home.current?.offsetWidth || 1
    if (!box) return { x: clientX, y: clientY }
    const scale = box.width / width || 1
    return { x: (clientX - box.left) / scale, y: (clientY - box.top) / scale }
  }

  /** The place under the finger: an icon's (it goes there), a page's or the dock's free space (at its end). */
  const slotAt = (clientX: number, clientY: number): Slot | null => {
    const under = document.elementFromPoint(clientX, clientY) as HTMLElement | null
    if (!under) return null
    const icon = under.closest<HTMLElement>('[data-index]')
    if (icon) {
      const index = Number(icon.dataset.index)
      return icon.dataset.where === 'dock'
        ? { where: 'dock', index }
        : { where: 'page', page: Number(icon.dataset.page), index }
    }
    if (under.closest('[data-where="dock"]')) return { where: 'dock', index: Number.MAX_SAFE_INTEGER }
    if (under.closest('.ios-pages')) return { where: 'page', page: pageNow.current, index: Number.MAX_SAFE_INTEGER }
    return null
  }
  const keyOf = (slot: Slot | null) =>
    slot === null ? null : slot.where === 'dock' ? `dock:${slot.index}` : `page:${slot.page}:${slot.index}`

  /** At the screen's side, the next page after a moment (and the one after, held longer). */
  const watchEdge = (clientX: number) => {
    const box = pages.current?.getBoundingClientRect()
    if (!box) return
    const scale = box.width / (pages.current?.offsetWidth || 1) || 1
    const side = clientX < box.left + EDGE * scale ? -1 : clientX > box.right - EDGE * scale ? 1 : 0
    if (side === edgeSide.current) return
    clearEdge()
    if (side === 0) return
    edgeSide.current = side
    const flip = () => {
      setPage(pageNow.current + side)
      edgeTimer.current = window.setTimeout(flip, EDGE_WAIT + 300)
    }
    edgeTimer.current = window.setTimeout(flip, EDGE_WAIT)
  }

  const save = (next: HomeLayout) =>
    setPrefs(device === 'ipad' ? { homeIpad: isDefault(next, device) ? null : next } : {
      homePhone: isDefault(next, device) ? null : next,
    })

  const finish = () => {
    clearHold()
    clearEdge()
    held.current = null
    setDrag(null)
  }

  return {
    editing,
    drag,
    done: () => {
      finish()
      setEditing(false)
    },
    /** Whether a finger holds an icon: the pages don't swipe under it. */
    holding: () => held.current !== null,
    classOf: (app: AppId, base: string) =>
      `${base}${drag?.app === app ? ' lifted' : ''}${drag && drag.app !== app && drag.over === keyOfApp(layout, app) ? ' drop-target' : ''}`,
    handlers: {
      onPointerDown: (event: PointerEvent<HTMLElement>) => {
        const icon = (event.target as HTMLElement | null)?.closest<HTMLElement>('[data-app]')
        if (!icon || event.button > 0) return
        const app = icon.dataset.app as AppId
        const press = { app, x: event.clientX, y: event.clientY, id: event.pointerId }
        if (editing) {
          held.current = press
          return
        }
        clearHold()
        holdTimer.current = window.setTimeout(() => {
          holdTimer.current = undefined
          held.current = press
          setEditing(true)
        }, HOLD)
        held.current = null
        pressStart.current = press
      },
      onPointerMove: (event: PointerEvent<HTMLElement>) => {
        const start = pressStart.current
        if (holdTimer.current !== undefined && start) {
          if (Math.hypot(event.clientX - start.x, event.clientY - start.y) > DRAG) clearHold()
          return
        }
        const press = held.current
        if (!press) return
        if (!drag && Math.hypot(event.clientX - press.x, event.clientY - press.y) < LIFT) return
        if (!drag) event.currentTarget.setPointerCapture?.(event.pointerId)
        const at = local(event.clientX, event.clientY)
        setDrag({ app: press.app, x: at.x, y: at.y, over: keyOf(slotAt(event.clientX, event.clientY)) })
        watchEdge(event.clientX)
      },
      onPointerUp: (event: PointerEvent<HTMLElement>) => {
        clearHold()
        pressStart.current = null
        if (drag) {
          const slot = slotAt(event.clientX, event.clientY)
          if (slot) save(move(layout, drag.app, slot, device))
        }
        finish()
      },
      onPointerCancel: () => {
        clearHold()
        pressStart.current = null
        finish()
      },
    },
  }
}

/** The place key (as `keyOf` gives) of the icon of `app`, to mark the one a dragged icon is over. */
function keyOfApp(layout: HomeLayout, app: AppId): string | null {
  const inDock = layout.dock.indexOf(app)
  if (inDock >= 0) return `dock:${inDock}`
  for (const [p, apps] of layout.pages.entries()) {
    const index = apps.indexOf(app)
    if (index >= 0) return `page:${p}:${index}`
  }
  return null
}

/**
 * Swiping between pages: the page follows the pointer as it drags sideways, and goes to the next or the last
 * once let go far enough. A drag isn't a tap: the app under it doesn't open. Not while a finger holds an icon to
 * move it (`holding`).
 */
function useSwipe(page: number, setPage: (page: number) => void, pages: number, holding: () => boolean) {
  const start = useRef<{ x: number; y: number } | null>(null)
  const dragged = useRef(false)
  const [offset, setOffset] = useState(0)
  const end = () => {
    start.current = null
    if (offset <= -SWIPE) setPage(Math.min(pages - 1, page + 1))
    else if (offset >= SWIPE) setPage(Math.max(0, page - 1))
    setOffset(0)
  }
  return {
    offset,
    handlers: {
      onPointerDown: (event: PointerEvent) => {
        if ((event.target as HTMLElement | null)?.closest('.ios-widget-music button')) return
        start.current = { x: event.clientX, y: event.clientY }
        dragged.current = false
      },
      onPointerMove: (event: PointerEvent) => {
        if (!start.current) return
        if (holding()) {
          start.current = null
          if (offset !== 0) setOffset(0)
          return
        }
        const dx = event.clientX - start.current.x
        const dy = event.clientY - start.current.y
        if (!dragged.current && Math.abs(dx) > DRAG && Math.abs(dx) > Math.abs(dy)) {
          dragged.current = true
          event.currentTarget.setPointerCapture?.(event.pointerId)
        }
        // Past the first page or the last, it gives a little only.
        if (dragged.current) setOffset((page === 0 && dx > 0) || (page === pages - 1 && dx < 0) ? dx / 4 : dx)
      },
      onPointerUp: end,
      onPointerCancel: end,
      onClickCapture: (event: { preventDefault(): void; stopPropagation(): void }) => {
        if (!dragged.current) return
        event.preventDefault()
        event.stopPropagation()
        dragged.current = false
      },
    },
  }
}

/** The time in the game and its day, as iOS's small clock widget. */
function ClockWidget({ days }: { days: string[] }) {
  const time = useLive((state) => (state.telemetry ? cabClock(state.telemetry, state.clockShift) : null))
  return (
    <article className="ios-widget ios-widget-small ios-widget-clock">
      <div className="ios-widget-kicker">{time === null ? '' : days[Math.floor(time / 1440) % 7]}</div>
      <div className="ios-widget-big">{time === null ? '--:--' : formatGameTime(time)}</div>
    </article>
  )
}

/** The weather where the truck is (as the Dashboard's widget); where the game's isn't known, the truck's speed
 * and fuel instead. */
function WeatherOrTruckWidget({ units, noGame }: { units: Prefs['units']; noGame: string }) {
  const weather = useLive((state) => state.weather)
  // What it shows, as it shows it: drawn again only as that changes, not at each of the game's twenty a second.
  const fuel = useLive((state) => (state.telemetry ? Math.round(state.telemetry.fuel) : null))
  const shownSpeed = useLive((state) => (state.telemetry ? speed(state.telemetry.speed, units) : null))
  if (weather) return <WeatherWidget weather={weather} units={units} />
  return (
    <Small className="ios-widget-truck" kicker={fuel === null ? noGame : `${fuel} L`}>
      <div className="ios-widget-big">{shownSpeed ?? '–'}</div>
      <div className="ios-widget-line">{speedUnit(units)}</div>
    </Small>
  )
}

/** The weather, its temperature (in the phone's units) and the nearest city: the map's names (the whole map's data,
 * heavy on a phone) only for it. */
function WeatherWidget({
  weather,
  units,
}: {
  weather: NonNullable<ReturnType<typeof useLive.getState>['weather']>
  units: Prefs['units']
}) {
  const text = useText()
  const labels = useMapData()?.labels
  const gameTime = useLive((state) => (state.telemetry ? cabClock(state.telemetry, state.clockShift) : 0))
  const place = useLive((state) => {
    const t = state.telemetry
    return t && labels ? nearestCity([t.x, t.z], labels) : null
  })
  const temperature = useTemperature(labels)
  const view = weatherView(weather, gameTime, place, text)
  return (
    <article className="ios-widget ios-widget-small ios-widget-weather">
      <div className="ios-widget-kicker">{view.place}</div>
      <div className="ios-weather-now">
        <WeatherGlyph symbol={view.symbol} size={temperature === null ? 46 : 36} />
        {temperature !== null && <span className="ios-widget-big">{formatTemperature(temperature, units)}</span>}
      </div>
      <div className="ios-widget-line">{view.condition}</div>
    </article>
  )
}

function Small({ className, kicker, children }: { className: string; kicker: string; children: ReactNode }) {
  return (
    <article className={`ios-widget ios-widget-small ${className}`}>
      <div className="ios-widget-kicker">{kicker}</div>
      {children}
    </article>
  )
}

/** Where the truck is headed, as the Dashboard's widget (destination.ts): the pickup or the delivery, by when
 * and how far; or where the game's route ends. */
function ArrivalWidget() {
  const view = useDestinationView()
  if (view === EMPTY) return null
  return (
    <article className="ios-widget ios-widget-arrival">
      <span className="ios-arrival-flag" aria-hidden>
        <svg viewBox="0 0 24 24">
          <path d="M6 21V4h11l-2 4 2 4H8v9Z" />
        </svg>
      </span>
      <div className="ios-arrival-text">
        <div className="ios-widget-kicker">{view.kicker}</div>
        <div className="ios-arrival-title">{view.title}</div>
        <div className={`ios-arrival-detail${view.late ? ' late' : ''}`}>
          {[view.subtitle, view.detail].filter(Boolean).join(' · ')}
        </div>
      </div>
    </article>
  )
}
