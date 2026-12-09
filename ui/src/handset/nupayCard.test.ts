import { describe, expect, it } from 'vitest'
import { createNupayCard, isValidPin, receiptCodes, resetNupayCardPin, verifyNupayPin } from './nupayCard'

describe('nupayCard', () => {
  it('validates 4-digit numeric PINs', () => {
    expect(isValidPin('1234')).toBe(true)
    expect(isValidPin('0000')).toBe(true)
    expect(isValidPin('123')).toBe(false)
    expect(isValidPin('12345')).toBe(false)
    expect(isValidPin('12ab')).toBe(false)
  })

  it('creates a card with holder, last4, expiry and verifies PIN', () => {
    const card = createNupayCard('4321', 'Mateus Silva', new Date('2026-12-07T18:00:00Z'))
    expect(card.holder).toBe('MATEUS SILVA')
    expect(card.last4).toMatch(/^\d{4}$/)
    expect(card.expiry).toBe('12/31')
    expect(verifyNupayPin(card, '4321')).toBe(true)
    expect(verifyNupayPin(card, '9999')).toBe(false)
    expect(verifyNupayPin(null, '4321')).toBe(false)
  })

  it('resets the card PIN without changing card details', () => {
    const card = createNupayCard('1111', 'Motorista')
    const updated = resetNupayCardPin(card, '2468')
    expect(updated.last4).toBe(card.last4)
    expect(updated.holder).toBe(card.holder)
    expect(verifyNupayPin(updated, '1111')).toBe(false)
    expect(verifyNupayPin(updated, '2468')).toBe(true)
  })

  it('rejects invalid PINs on creation and reset', () => {
    expect(() => createNupayCard('12')).toThrow()
    const card = createNupayCard('1234')
    expect(() => resetNupayCardPin(card, 'abcd')).toThrow()
  })

  it('generates deterministic 6-digit thermal receipt codes', () => {
    const a = receiptCodes(7, 450.25)
    const b = receiptCodes(7, 450.25)
    expect(a).toEqual(b)
    expect(a.auth).toMatch(/^\d{6}$/)
    expect(a.nsu).toMatch(/^\d{6}$/)
    expect(a.doc).toMatch(/^\d{6}$/)
  })
})
