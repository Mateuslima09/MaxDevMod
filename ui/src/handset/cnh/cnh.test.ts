import { describe, expect, it } from 'vitest'
import {
  EXAM_PASS_SCORE,
  EXAM_QUESTION_COUNT,
  QUESTION_BANK,
  classifyFine,
  fallbackMercosulPlate,
  generateCpf,
  generateExam,
  generateRegistro,
  generateRenavam,
  gradeExam,
} from './questions'

function seededRng(seed: number): () => number {
  let s = seed >>> 0
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0
    return s / 0x100000000
  }
}

describe('CNH Digital exam & CTB rules', () => {
  it('builds a 7-question exam with 4 options each and exactly one correct answer per question', () => {
    expect(QUESTION_BANK.length).toBeGreaterThanOrEqual(20)
    const exam = generateExam([], seededRng(42))
    expect(exam).toHaveLength(EXAM_QUESTION_COUNT)
    expect(new Set(exam.map((q) => q.id)).size).toBe(EXAM_QUESTION_COUNT)
    for (const q of exam) {
      expect(q.options).toHaveLength(4)
      expect(q.options.filter((o) => o.correct)).toHaveLength(1)
    }
  })

  it('avoids repeating previous exam questions and shuffles option order independently', () => {
    const first = generateExam([], seededRng(10))
    const firstIds = first.map((q) => q.id)
    const second = generateExam(firstIds, seededRng(20))
    const overlap = second.filter((q) => firstIds.includes(q.id))
    expect(overlap).toHaveLength(0)

    // Even if we force two exams with different RNG seeds over the same pool, options are shuffled.
    const a = generateExam([], seededRng(1), QUESTION_BANK.length)
    const b = generateExam([], seededRng(999), QUESTION_BANK.length)
    const bById = new Map(b.map((q) => [q.id, q]))
    const differentOrderCount = a.filter((qa) => {
      const qb = bById.get(qa.id)!
      return qa.options.some((opt, idx) => opt.id !== qb.options[idx].id)
    }).length
    expect(differentOrderCount).toBeGreaterThan(QUESTION_BANK.length / 2)
  })

  it('grades pass/fail at the exact 5/7 threshold', () => {
    const exam = generateExam([], seededRng(7))
    const passAnswers: Record<string, string> = {}
    const failAnswers: Record<string, string> = {}

    exam.forEach((q, idx) => {
      const right = q.options.find((o) => o.correct)!
      const wrong = q.options.find((o) => !o.correct)!
      passAnswers[q.id] = idx < EXAM_PASS_SCORE ? right.id : wrong.id
      failAnswers[q.id] = idx < EXAM_PASS_SCORE - 1 ? right.id : wrong.id
    })

    const passRes = gradeExam(exam, passAnswers)
    expect(passRes.passed).toBe(true)
    expect(passRes.correct).toBe(EXAM_PASS_SCORE)

    const failRes = gradeExam(exam, failAnswers)
    expect(failRes.passed).toBe(false)
    expect(failRes.correct).toBe(EXAM_PASS_SCORE - 1)
  })

  it('classifies game fines into CTB gravities and points', () => {
    expect(classifyFine('red_signal').points).toBe(7)
    expect(classifyFine('speeding_camera').points).toBe(5)
    expect(classifyFine('no_lights').points).toBe(4)
    expect(classifyFine('generic').points).toBe(3)
  })

  it('generates valid formatted Brazilian identifiers', () => {
    expect(generateRegistro('driver-1')).toMatch(/^\d{11}$/)
    expect(generateCpf('driver-1')).toMatch(/^\d{3}\.\d{3}\.\d{3}-\d{2}$/)
    expect(generateRenavam('truck-1')).toMatch(/^\d{11}$/)
    expect(fallbackMercosulPlate('truck-1')).toMatch(/^[A-Z]{3}\d[A-Z]\d{2}$/)
  })
})
