import { create } from 'zustand'
import { type GalleryPhoto, postToHost } from '../../shared/host'

/** A truck or trailer of the fleet, by its plate: who a photo is for. */
export interface PhotoFor {
  country: string
  plate: string
}

/**
 * The phone's Câmera and Fotos (owner 2026-12-06: "a camera app on the phone itself, and a gallery, so I can use a
 * photo I already have"), as the host last told: the phone's own photos and the game's screenshots, the one just
 * taken, and the last photo given to a truck or trailer.
 */
export interface GalleryState {
  photos: GalleryPhoto[]
  captures: GalleryPhoto[]
  /** Whether the host has answered at least once. */
  known: boolean
  /** The photo just taken (its id), shown by the Câmera until another is. */
  taken: string | null
  /** The Câmera now: aiming (the phone put away), the photo being made a JPG, or how the last ended. */
  camera: 'idle' | 'aiming' | 'developing' | 'cancelled' | 'failed'
  /** Who the next photo taken is for (the garage's "Tirar foto agora"), if anyone. */
  takingFor: PhotoFor | null
  /** The last photo given to a vehicle: its plate, the answer, a count so each is seen. */
  used: { plate: string; answer: 'ok' | 'failed'; count: number } | null
}

export const useGallery = create<GalleryState>()(() => ({
  photos: [],
  captures: [],
  known: false,
  taken: null,
  camera: 'idle',
  takingFor: null,
  used: null,
}))

/** Asks the host for the photos. */
export function askGallery(): void {
  postToHost({ type: 'galleryList' })
}

/** Puts the phone away for the player to frame the game's view and click (`forVehicle`: the photo is its). */
export function aimCamera(forVehicle: PhotoFor | null = null): void {
  useGallery.setState({ camera: 'aiming', takingFor: forVehicle })
  postToHost({ type: 'photoAim' })
}

export function deletePhoto(id: string): void {
  postToHost({ type: 'galleryDelete', id })
}

export function givePhotoTo(id: string, vehicle: PhotoFor): void {
  postToHost({ type: 'galleryUse', id, country: vehicle.country, plate: vehicle.plate })
}

export function forgetPhotoOf(vehicle: PhotoFor): void {
  postToHost({ type: 'galleryForget', country: vehicle.country, plate: vehicle.plate })
}

/** The host's answers (store.ts passes them here). */
export function receiveGallery(photos: GalleryPhoto[], captures: GalleryPhoto[], taken: string | null | undefined) {
  const state = useGallery.getState()
  if (taken) {
    const forVehicle = state.takingFor
    useGallery.setState({ photos, captures, known: true, taken, camera: 'idle', takingFor: null })
    if (forVehicle) givePhotoTo(taken, forVehicle)
  } else if (taken === null) {
    useGallery.setState({ photos, captures, known: true, camera: 'failed', takingFor: null })
  } else {
    useGallery.setState({ photos, captures, known: true })
  }
}

export function receivePhotoTaken(outcome: 'developing' | 'cancelled' | 'failed'): void {
  useGallery.setState((state) => ({
    camera: outcome,
    takingFor: outcome === 'developing' ? state.takingFor : null,
  }))
}

export function receiveGalleryUsed(plate: string, answer: 'ok' | 'failed'): void {
  useGallery.setState((state) => ({ used: { plate, answer, count: (state.used?.count ?? 0) + 1 } }))
}

/** A photo's date and time as the phone says it. */
export function photoTime(at: number, language: 'pt' | 'en'): string {
  const date = new Date(at * 1000)
  return date.toLocaleString(language === 'pt' ? 'pt-BR' : 'en-US', {
    day: '2-digit',
    month: 'short',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })
}
