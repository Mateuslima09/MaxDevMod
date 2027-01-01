/** A night at the hotel, in the game's money (`westplay_shared::hotel_room::NIGHT`, a test there keeps them the same). */
export const NIGHT = 60

/** How long the room is theirs still, from the game's minutes. */
export function timeLeft(minutes: number): string {
  const [hours, rest] = [Math.floor(minutes / 60), minutes % 60]
  return hours === 0 ? `${rest} min` : rest === 0 ? `${hours} h` : `${hours} h ${rest} min`
}
