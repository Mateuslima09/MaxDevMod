/** A recorded clip's file name from its words: plain letters, underscores ("Radar à frente." → "radar_a_frente"). */
export function clipName(words: string): string {
  return words
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '_')
    .replace(/^_|_$/g, '')
}
