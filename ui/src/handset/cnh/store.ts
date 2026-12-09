import { create } from 'zustand'
import { createJSONStorage, persist } from 'zustand/middleware'
import { useBackpack } from '../backpack/store'
import type { CrvDocument } from './CrvCard'
import { generateCpf, generateRegistro, hashString } from './questions'

export type CnhCategory = 'C' | 'D' | 'E' | 'AE'
export type CnhAppStatus = 'onboarding' | 'approved' | 'unlicensed'

export interface PhotoCrop {
  /** 1 = full fit, up to 4.5 = close-up zoom on the character's face. */
  zoom: number
  /** Horizontal pan percentage (-50..50). */
  x: number
  /** Vertical pan percentage (-50..50). */
  y: number
}

export const DEFAULT_PHOTO_CROP: PhotoCrop = { zoom: 1, x: 0, y: 0 }

export interface CnhDraft {
  fullName: string
  birthDate: string
  cpf: string
  category: CnhCategory
  uf: string
  city: string
  /** Either a gallery photo URL, a data:image/* URI, or a built-in avatar token like `avatar:1`. */
  photoUrl: string | null
  /** Optional zoom & pan framing so the player can crop a wide game screenshot to a 3x4 face portrait. */
  photoCrop: PhotoCrop
  /** PNG data URL drawn on the signature pad before the exam. */
  signatureDataUrl: string | null
}

export interface CnhDocument {
  fullName: string
  birthDate: string
  cpf: string
  registro: string
  category: CnhCategory
  uf: string
  city: string
  issueDate: string
  expiryDate: string
  firstLicenseDate: string
  securityCode: string
  ear: boolean
  photoUrl: string | null
  photoCrop?: PhotoCrop
  signatureDataUrl: string | null
  examScore: number
  examTotal: number
  issuedAt: number
}

export interface PoliceFineRecord {
  id: string
  at: number
  reason: string
  plate: string
  measuredKg: number
  limitKg: number
  excessKg: number
  amountBrl: number
  points: number
}

interface CnhStore {
  status: CnhAppStatus
  draft: CnhDraft
  license: CnhDocument | null
  /** Last generated CRV / CRLV-e document (also stored in the player's Backpack as `crv`). */
  crv: CrvDocument | null
  /** Weigh-station / PRF fines issued by the police officer. */
  policeFines: PoliceFineRecord[]
  /** Toggle for the weigh-station / PRF inspection system (synced with host). */
  inspectionEnabled: boolean
  /** Fines at or before this timestamp no longer count toward active CNH points. */
  pointsClearedAt: number
  /** Fines at or before this timestamp are hidden/cleared from the Multas list. */
  finesClearedAt: number
  attempts: number
  lastQuestionIds: string[]
  updateDraft: (patch: Partial<CnhDraft>) => void
  recordAttempt: (questionIds: string[]) => void
  issueLicense: (score: number, total: number) => CnhDocument
  issueCrv: (doc: CrvDocument) => void
  addPoliceFine: (fine: PoliceFineRecord) => void
  setInspectionEnabled: (on: boolean) => void
  clearPoints: (untilTs: number) => void
  clearFines: (untilTs: number) => void
  continueWithoutCnh: () => void
  updateLicenseMedia: (
    patch: Partial<
      Pick<CnhDocument, 'photoUrl' | 'photoCrop' | 'signatureDataUrl' | 'fullName' | 'birthDate' | 'city' | 'uf'>
    >,
  ) => void
  resetCnh: () => void
}

const DEFAULT_DRAFT: CnhDraft = {
  fullName: '',
  birthDate: '',
  cpf: '',
  category: 'E',
  uf: 'SP',
  city: 'SÃO PAULO',
  photoUrl: null,
  photoCrop: DEFAULT_PHOTO_CROP,
  signatureDataUrl: null,
}

function formatDateBr(date: Date): string {
  const d = String(date.getDate()).padStart(2, '0')
  const m = String(date.getMonth() + 1).padStart(2, '0')
  const y = date.getFullYear()
  return `${d}/${m}/${y}`
}

function makeSecurityCode(seed: string): string {
  let h = hashString(`sec-${seed}`)
  let out = ''
  for (let i = 0; i < 11; i++) {
    h = (Math.imul(h, 1664525) + 1013904223) >>> 0
    out += String(h % 10)
  }
  return out
}

export const useCnh = create<CnhStore>()(
  persist(
    (set, get) => ({
      status: 'onboarding',
      draft: DEFAULT_DRAFT,
      license: null,
      crv: null,
      policeFines: [],
      inspectionEnabled: true,
      pointsClearedAt: 0,
      finesClearedAt: 0,
      attempts: 0,
      lastQuestionIds: [],

      updateDraft: (patch) =>
        set((state) => ({
          draft: { ...state.draft, ...patch },
        })),

      recordAttempt: (questionIds) =>
        set((state) => ({
          attempts: state.attempts + 1,
          lastQuestionIds: questionIds,
        })),

      issueLicense: (score, total) => {
        const { draft } = get()
        const now = new Date()
        const expiry = new Date(now.getFullYear() + 10, now.getMonth(), now.getDate())
        const name = draft.fullName.trim().toUpperCase() || 'MOTORISTA MAXDEVMOD'
        const seed = `${name}|${draft.birthDate}|${now.getTime()}`
        const cpf = draft.cpf.trim() || generateCpf(seed)
        const doc: CnhDocument = {
          fullName: name,
          birthDate: draft.birthDate.trim() || '15/06/1995',
          cpf,
          registro: generateRegistro(seed),
          category: draft.category || 'E',
          uf: (draft.uf || 'SP').toUpperCase(),
          city: (draft.city || 'SÃO PAULO').trim().toUpperCase(),
          issueDate: formatDateBr(now),
          expiryDate: formatDateBr(expiry),
          firstLicenseDate: formatDateBr(now),
          securityCode: makeSecurityCode(seed),
          ear: true,
          photoUrl: draft.photoUrl,
          photoCrop: draft.photoCrop ?? DEFAULT_PHOTO_CROP,
          signatureDataUrl: draft.signatureDataUrl,
          examScore: score,
          examTotal: total,
          issuedAt: now.getTime(),
        }
        set({
          status: 'approved',
          license: doc,
          draft: { ...draft, cpf },
        })
        // Automatically add the CNH item to the character's backpack upon approval!
        useBackpack.getState().giveItem('cnh')
        return doc
      },

      issueCrv: (doc) => {
        set({ crv: doc })
        // Automatically add the CRV item to the character's backpack!
        useBackpack.getState().giveItem('crv')
      },

      addPoliceFine: (fine) =>
        set((state) => ({
          policeFines: [fine, ...state.policeFines].slice(0, 50),
        })),

      setInspectionEnabled: (on) => set({ inspectionEnabled: on }),

      clearPoints: (untilTs) =>
        set((state) => ({
          pointsClearedAt: Math.max(state.pointsClearedAt, untilTs),
        })),

      clearFines: (untilTs) =>
        set((state) => ({
          finesClearedAt: Math.max(state.finesClearedAt, untilTs),
          pointsClearedAt: Math.max(state.pointsClearedAt, untilTs),
        })),

      continueWithoutCnh: () =>
        set((state) => ({
          status: state.license ? 'approved' : 'unlicensed',
        })),

      updateLicenseMedia: (patch) =>
        set((state) => {
          const nextDraft = {
            ...state.draft,
            ...(patch.photoUrl !== undefined ? { photoUrl: patch.photoUrl } : {}),
            ...(patch.photoCrop !== undefined ? { photoCrop: patch.photoCrop } : {}),
            ...(patch.signatureDataUrl !== undefined ? { signatureDataUrl: patch.signatureDataUrl } : {}),
            ...(patch.fullName !== undefined ? { fullName: patch.fullName } : {}),
            ...(patch.birthDate !== undefined ? { birthDate: patch.birthDate } : {}),
            ...(patch.city !== undefined ? { city: patch.city } : {}),
            ...(patch.uf !== undefined ? { uf: patch.uf } : {}),
          }
          if (!state.license) return { draft: nextDraft }
          return {
            draft: nextDraft,
            license: {
              ...state.license,
              ...patch,
              fullName: patch.fullName !== undefined ? patch.fullName.trim().toUpperCase() : state.license.fullName,
              city: patch.city !== undefined ? patch.city.trim().toUpperCase() : state.license.city,
              uf: patch.uf !== undefined ? patch.uf.trim().toUpperCase() : state.license.uf,
            },
          }
        }),

      resetCnh: () => {
        set({
          status: 'onboarding',
          license: null,
          attempts: 0,
          lastQuestionIds: [],
        })
        useBackpack.getState().removeAllOf('cnh')
      },
    }),
    {
      name: 'maxdev.cnh',
      version: 1,
      storage: createJSONStorage(() => localStorage),
    },
  ),
)
