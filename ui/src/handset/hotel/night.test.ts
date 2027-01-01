import { describe, expect, it } from 'vitest'
import { timeLeft } from './night'

describe('the time left of a night', () => {
  it('reads in hours and minutes', () => {
    expect([1440, 125, 59].map(timeLeft)).toEqual(['24 h', '2 h 5 min', '59 min'])
  })
})
