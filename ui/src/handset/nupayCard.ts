/**
 * Player's Nupay debit/credit card used at the fuel station's MaxDevMod Pay card machine.
 * Starts as `null` by default (owner 2026-12-07: player creates the card and 4-digit PIN inside Nupay's Card tab,
 * and can reset the PIN there anytime if forgotten).
 */
export interface NupayCard {
  /** Cardholder name printed on the card and thermal receipt. */
  holder: string
  /** Last 4 digits shown on the card and masked on the receipt. */
  last4: string
  /** Expiry date (MM/YY) printed on the card. */
  expiry: string
  /** 4-digit numeric PIN required on the card machine. */
  pin: string
  /** ISO timestamp of when the card was created. */
  createdAt: string
}

/** True when `pin` is exactly 4 ASCII digits. */
export function isValidPin(pin: string): boolean {
  return /^\d{4}$/.test(pin)
}

/** Generates 4 plausible card digits (avoiding 0000). */
function randomLast4(): string {
  const n = 1000 + Math.floor(Math.random() * 9000)
  return String(n)
}

/** Creates a new Nupay card with a 4-digit PIN and optional holder name. */
export function createNupayCard(pin: string, holder = 'MOTORISTA', now = new Date()): NupayCard {
  if (!isValidPin(pin)) {
    throw new Error('PIN must be exactly 4 digits')
  }
  const cleanHolder =
    holder
      .trim()
      .toUpperCase()
      .replace(/[^A-Z0-9 .\-ÁÀÂÃÉÈÊÍÌÎÓÒÔÕÚÙÛÇ]/g, '')
      .slice(0, 22) || 'MOTORISTA'
  const expYear = String((now.getFullYear() + 5) % 100).padStart(2, '0')
  const expMonth = String(now.getMonth() + 1).padStart(2, '0')
  return {
    holder: cleanHolder,
    last4: randomLast4(),
    expiry: `${expMonth}/${expYear}`,
    pin,
    createdAt: now.toISOString(),
  }
}

/** Returns a copy of `card` with a new 4-digit PIN. */
export function resetNupayCardPin(card: NupayCard, newPin: string): NupayCard {
  if (!isValidPin(newPin)) {
    throw new Error('PIN must be exactly 4 digits')
  }
  return { ...card, pin: newPin }
}

/** Checks whether `pin` matches the stored card's 4-digit PIN. */
export function verifyNupayPin(card: NupayCard | null, pin: string): boolean {
  return card !== null && isValidPin(pin) && card.pin === pin
}

/** Deterministic realistic authorization codes for the thermal receipt. */
export function receiptCodes(billId: number, total: number): { auth: string; nsu: string; doc: string } {
  const seed = Math.abs(Math.imul(billId + 37, 2654435761) ^ Math.round(total * 100)) >>> 0
  const auth = String((seed % 899999) + 100000)
  const nsu = String(((seed >>> 5) % 899999) + 100000)
  const doc = String(((seed >>> 11) % 899999) + 100000)
  return { auth, nsu, doc }
}
