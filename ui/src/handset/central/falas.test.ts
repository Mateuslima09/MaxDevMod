/// <reference types="node" />
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { allPhrases, recordings } from './falas'
import { clipOf, numberWords } from './sound'

const FILE = resolve(import.meta.dirname, '../../../../tools/central/falas.json')

describe('the central voice clips', () => {
  it('gives each phrase its own clip', () => {
    const clips = allPhrases().map(clipOf)
    expect(new Set(clips).size).toBe(clips.length)
    for (const clip of clips) expect(clip).toMatch(/^[a-z0-9_]+$/)
  })

  it('says the numbers in words', () => {
    expect(numberWords(90)).toBe('noventa')
    expect(numberWords(45)).toBe('quarenta e cinco')
    expect(numberWords(100)).toBe('cem')
    expect(numberWords(120)).toBe('cento e vinte')
    expect(numberWords(15)).toBe('quinze')
  })

  // FALAS_WRITE=1 to write it after a phrase changes; then tools/central/gerar_falas.bat records them.
  it('keeps tools/central/falas.json the list recorded', () => {
    const json = `${JSON.stringify(recordings(), null, 2)}\n`
    if (process.env.FALAS_WRITE) writeFileSync(FILE, json)
    expect(readFileSync(FILE, 'utf8').replace(/\r\n/g, '\n')).toBe(json)
  })
})
