import type { AppId } from './icons'
import {
  IPAD_DOCK,
  IPAD_PAGE_ONE,
  IPAD_PAGE_TWO,
  IPHONE_DOCK,
  IPHONE_PAGE_ONE,
  IPHONE_PAGE_THREE,
  IPHONE_PAGE_TWO,
  MOBILE_APPS,
} from './framework/registry'

/**
 * Where each app is on the home screen (owner 2026-12-06: "take the icon with the finger and put it where I want, on
 * screen 1 or 2, lower down"), as the player arranged it: each page's apps in order, and the dock's. Kept in the
 * phone's settings (prefs.ts), one for the iPhone and one for the iPad.
 */
export interface HomeLayout {
  pages: AppId[][]
  dock: AppId[]
}

export type Device = 'phone' | 'ipad'

/** How many apps each page holds: the first has the widgets over them (one row on the iPhone, two on the iPad), the
 * iPhone's second the map. */
export const PAGE_ROOM: Record<Device, number[]> = { phone: [4, 8, 24], ipad: [10, 15] }
export const DOCK_ROOM: Record<Device, number> = { phone: 4, ipad: 6 }

/** Where an app may go: a place on a page (`index` past its last, at its end), or in the dock. */
export type Slot = { where: 'page'; page: number; index: number } | { where: 'dock'; index: number }

/** The device's own layout. The iPad's pages repeated some of the dock's apps; each app is in one place now, so it
 * can be moved: those stay in the dock. */
export function defaultLayout(device: Device): HomeLayout {
  const [pages, dock] =
    device === 'ipad'
      ? [[IPAD_PAGE_ONE, IPAD_PAGE_TWO], IPAD_DOCK]
      : [[IPHONE_PAGE_ONE, IPHONE_PAGE_TWO, IPHONE_PAGE_THREE], IPHONE_DOCK]
  return { pages: pages.map((page) => page.filter((id) => !dock.includes(id))), dock: [...dock] }
}

/**
 * The layout to draw from what was kept: unknown apps (one taken out) and repeats dropped, each page and the dock no
 * fuller than they hold, and the apps missing (new ones) added where there's room, the last pages first.
 */
export function arrange(saved: HomeLayout | null | undefined, device: Device): HomeLayout {
  const base = defaultLayout(device)
  if (!saved || !Array.isArray(saved.pages) || !Array.isArray(saved.dock)) return base
  const rooms = PAGE_ROOM[device]
  const seen = new Set<AppId>()
  const keep = (id: unknown): id is AppId => {
    if (typeof id !== 'string' || !(id in MOBILE_APPS) || seen.has(id as AppId)) return false
    seen.add(id as AppId)
    return true
  }
  const leftOver: AppId[] = []
  const dock: AppId[] = []
  for (const id of saved.dock) {
    if (!keep(id)) continue
    if (dock.length < DOCK_ROOM[device]) dock.push(id)
    else leftOver.push(id)
  }
  const pages: AppId[][] = rooms.map((room, p) => {
    const page: AppId[] = []
    for (const id of saved.pages[p] ?? []) {
      if (!keep(id)) continue
      if (page.length < room) page.push(id)
      else leftOver.push(id)
    }
    return page
  })
  // Pages kept past the device's (an iPad's layout read on a phone's pages): their apps placed again.
  for (const page of saved.pages.slice(rooms.length)) for (const id of page ?? []) if (keep(id)) leftOver.push(id)
  const missing = (Object.keys(MOBILE_APPS) as AppId[]).filter((id) => !seen.has(id))
  for (const id of [...leftOver, ...missing]) {
    const page = [...pages.keys()].reverse().find((p) => pages[p].length < rooms[p])
    if (page !== undefined) pages[page].push(id)
  }
  return { pages, dock }
}

function where(layout: HomeLayout, app: AppId): Slot | null {
  const inDock = layout.dock.indexOf(app)
  if (inDock >= 0) return { where: 'dock', index: inDock }
  for (const [page, apps] of layout.pages.entries()) {
    const index = apps.indexOf(app)
    if (index >= 0) return { where: 'page', page, index }
  }
  return null
}

function listOf(layout: HomeLayout, slot: Slot): AppId[] {
  return slot.where === 'dock' ? layout.dock : layout.pages[slot.page]
}

function roomOf(slot: Slot, device: Device): number {
  return slot.where === 'dock' ? DOCK_ROOM[device] : (PAGE_ROOM[device][slot.page] ?? 0)
}

function sameList(a: Slot, b: Slot): boolean {
  return a.where === b.where && (a.where === 'dock' || (b.where === 'page' && a.page === b.page))
}

/**
 * `app` dropped at `to`: on its own page (or the dock) it moves there and the others close up; to another that has
 * room, it goes in there; to a full one, it trades places with the app it was dropped on.
 */
export function move(layout: HomeLayout, app: AppId, to: Slot, device: Device): HomeLayout {
  const from = where(layout, app)
  if (!from) return layout
  const next: HomeLayout = { pages: layout.pages.map((p) => [...p]), dock: [...layout.dock] }
  const source = listOf(next, from)
  const target = listOf(next, to)
  if (!target) return layout
  if (sameList(from, to)) {
    source.splice(from.index, 1)
    target.splice(Math.min(to.index, target.length), 0, app)
    return next
  }
  if (target.length < roomOf(to, device)) {
    source.splice(from.index, 1)
    target.splice(Math.min(to.index, target.length), 0, app)
    return next
  }
  // Full: trade places with the app dropped on (the last one when dropped past them).
  const index = Math.min(to.index, target.length - 1)
  const other = target[index]
  target[index] = app
  source[from.index] = other
  return next
}

/** Whether `layout` is the device's own (nothing moved): kept as `null` then, so new apps land as designed. */
export function isDefault(layout: HomeLayout, device: Device): boolean {
  return JSON.stringify(layout) === JSON.stringify(defaultLayout(device))
}
