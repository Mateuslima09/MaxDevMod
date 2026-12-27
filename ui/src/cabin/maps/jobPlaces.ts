import type { JobMarketOffer } from '../../shared/host'
import type { MapLabel } from './mapData'
import { type Destination, fold } from './places'
import { metresBetween } from './projection'

/**
 * Where a job's sender and receiver are on the player's map (the job market's map). The game names a company and
 * its city by their ids; the map has the companies by name, and on a map read from the game as it runs a city's id
 * may be another than the game's ("guap_" for "guapo"), so the city is found by its name too, its id often the name
 * cut short ("saobernardoc", "rjaneiro"). A company not on the map leaves its city's own middle.
 */
export interface JobPlace {
  /** lng, lat */
  at: [number, number]
  /** The company's map node; none when only the city is known. */
  node?: string
}

type Offer = Pick<
  JobMarketOffer,
  | 'originCompany'
  | 'originCompanyId'
  | 'originCityId'
  | 'originCity'
  | 'destCompany'
  | 'destCompanyId'
  | 'destCityId'
  | 'destCity'
>

const LINKING = new Set(['de', 'da', 'do', 'das', 'dos'])
const wordsOf = (text: string) => fold(text).split(/[^a-z0-9]+/).filter(Boolean)
const joined = (text: string) => wordsOf(text).join('')

/** Whether `id` is `words` cut short, each to its first letters ("rjaneiro": Rio de Janeiro), its first word too. */
function shortened(id: string, words: string[]): boolean {
  if (id === '') return true
  if (words.length === 0) return false
  const [word, ...rest] = words
  if (LINKING.has(word) && shortened(id, rest)) return true
  for (let length = Math.min(word.length, id.length); length > 0; length--) {
    if (id.startsWith(word.slice(0, length)) && shortened(id.slice(length), rest)) return true
  }
  return false
}

/** How well a city named `name` is the one of id `id`: 3 its whole name, 2 its beginning (or a part after a dash:
 * "Alves de Lima - Costa Rica"), 1 its words cut short, 0 not it. */
export function cityMatch(id: string, name: string | undefined): number {
  const asked = joined(id)
  if (!name || asked.length < 3) return 0
  const plain = (text: string) => wordsOf(text).filter((word) => !LINKING.has(word)).join('')
  const parts = [name, ...name.split(/\s+-\s+/)]
  if ([joined(name), plain(name)].includes(asked)) return 3
  if (parts.some((part) => [joined(part), plain(part)].some((whole) => whole === asked))) return 2
  if (asked.length >= 5 && [joined(name), plain(name)].some((whole) => whole.startsWith(asked))) return 2
  return asked.length >= 6 && shortened(asked, wordsOf(name)) ? 1 : 0
}

function placeOf(
  company: string,
  companyId: string,
  cityId: string,
  cityName: string,
  places: readonly Destination[],
  labels: readonly MapLabel[],
): JobPlace | null {
  // The city: the best-named of the map's, the name the game gives it helping where its id doesn't tell.
  const scored = labels
    .map((label) => ({
      label,
      score: Math.max(
        ...[label.name, label.localized].map((name) => Math.max(cityMatch(cityId, name), cityMatch(cityName, name))),
      ),
    }))
    .filter(({ score }) => score > 0)
    .sort((a, b) => b.score - a.score)
  const city = scored[0]?.label ?? null
  const inCity = (place: Destination) =>
    place.cityId === cityId || (!!city && !!place.city && [city.name, city.localized].includes(place.city))
  const names = [joined(company), joined(companyId)].filter(Boolean)
  const named = places.filter((place) => place.kind === 'company' && names.includes(joined(place.name ?? '')))
  const there = named.filter(inCity)
  // More than one of its sites in the city: the nearest its middle.
  if (city) there.sort((a, b) => metresBetween(a.at, city.at) - metresBetween(b.at, city.at))
  const own = there[0] ?? (!city && named.length === 1 ? named[0] : undefined)
  if (own) return { at: own.at, node: own.node }
  if (city) return { at: city.at }
  const some = places.find((place) => place.cityId === cityId)
  return some ? { at: some.at } : null
}

/** The job's sender and receiver on the map; `null` unless both are. */
export function jobPlaces(
  offer: Offer,
  places: readonly Destination[],
  labels: readonly MapLabel[],
): { from: JobPlace; to: JobPlace } | null {
  const from = placeOf(offer.originCompany, offer.originCompanyId, offer.originCityId, offer.originCity, places, labels)
  const to = placeOf(offer.destCompany, offer.destCompanyId, offer.destCityId, offer.destCity, places, labels)
  return from && to ? { from, to } : null
}
