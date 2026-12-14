/// <reference types="node" />
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { radarRecordings, recordedClip, spokenLimit } from './falas'
import { RADAR_WORDS } from './words'

const FILE = resolve(import.meta.dirname, '../../../../tools/central/falas_radar.json')

describe('the radar voice clips', () => {
  it('has a clip for every warning it can say in Portuguese', () => {
    const pt = RADAR_WORDS.pt
    for (const limit of [10, 60, 80, 90, 110, 89, 105, 113, 33]) {
      const said = spokenLimit(limit)
      expect(recordedClip(pt.sayWarn(said))).not.toBeNull()
      expect(recordedClip(pt.sayUrge(said))).not.toBeNull()
    }
    expect(spokenLimit(33)).toBe(0)
    expect(recordedClip(pt.sayOver)).not.toBeNull()
    expect(recordedClip(pt.saySaved)).not.toBeNull()
  })

  // FALAS_WRITE=1 to write it after a phrase changes; then tools/central/gerar_falas.bat records them.
  it('keeps tools/central/falas_radar.json the list recorded', () => {
    const json = `${JSON.stringify(radarRecordings(), null, 2)}\n`
    if (process.env.FALAS_WRITE) writeFileSync(FILE, json)
    expect(readFileSync(FILE, 'utf8').replace(/\r\n/g, '\n')).toBe(json)
  })
})
