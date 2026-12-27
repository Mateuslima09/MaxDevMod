import { describe, expect, it } from 'vitest'
import { cityMatch, jobPlaces } from './jobPlaces'
import type { MapLabel } from './mapData'
import type { Destination } from './places'

const label = (name: string, at: [number, number]): MapLabel => ({ name, kind: 'city', at, population: 0 })
const labels = [
  label('Aparecida de Goiânia', [1, 0]),
  label('Goiânia', [2, 0]),
  label('Guapó', [3, 0]),
  label('Rochedo - Piracanjuba', [4, 0]),
  label('Aparecida', [5, 0]),
]
const company = (name: string, city: string, at: [number, number], node: string, cityId?: string): Destination => ({
  kind: 'company',
  name,
  city,
  cityId,
  at,
  node,
})
const places = [
  company('Posto Petrobrás', 'Guapó', [3.1, 0], 'a1', 'guap_'),
  company('Posto Petrobrás', 'Goiânia', [2.1, 0], 'a2', 'goi_nia'),
  company('BRM', 'Goiânia', [2.4, 0], 'b2'),
  company('BRM', 'Goiânia', [2.2, 0], 'b1'),
]
const offer = (origin: [string, string], dest: [string, string]) => ({
  originCompany: origin[0],
  originCompanyId: 'x_from',
  originCityId: origin[1],
  originCity: origin[1],
  destCompany: dest[0],
  destCompanyId: 'x_to',
  destCityId: dest[1],
  destCity: dest[1],
})

describe('a job’s places on the map', () => {
  it('knows a city by an id that cuts its name short', () => {
    expect(cityMatch('goiania', 'Goiânia')).toBe(3)
    expect(cityMatch('goiania', 'Aparecida de Goiânia')).toBe(0)
    for (const [id, name] of [
      ['aparecida_g', 'Aparecida de Goiânia'],
      ['rjaneiro', 'Rio de Janeiro'],
      ['ariodoce', 'Aparecida do Rio Doce'],
      ['ribasdoriop', 'Ribas Do Rio Pardo'],
      ['costarica', 'Alves de Lima - Costa Rica'],
      ['rochedo', 'Rochedo - Piracanjuba'],
    ])
      expect(cityMatch(id, name), id).toBeGreaterThan(0)
    expect(cityMatch('guapo', 'Guapimirim')).toBe(0)
  })

  it('finds the company in its city, though the map gives the city another id', () => {
    expect(jobPlaces(offer(['Posto Petrobras', 'guapo'], ['BRM', 'goiania']), places, labels)).toEqual({
      from: { at: [3.1, 0], node: 'a1' },
      to: { at: [2.2, 0], node: 'b1' },
    })
  })

  it('takes the city’s middle for a company the map hasn’t, and nothing for a city it hasn’t', () => {
    const found = jobPlaces(offer(['Terraplanagem', 'rochedo'], ['BRM', 'aparecida_g']), places, labels)
    expect(found).toEqual({ from: { at: [4, 0] }, to: { at: [1, 0] } })
    expect(jobPlaces(offer(['BRM', 'goiania'], ['Obra', 'curitiba']), places, labels)).toBeNull()
  })
})
