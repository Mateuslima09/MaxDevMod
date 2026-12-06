import { describe, expect, it } from 'vitest'
import type { YouTubeVideo } from '../../shared/host'
import { lightThumb, mergeVideos, qualitiesFromKey, qualitiesKey, questionFor, watchedFraction } from './logic'

const video = (id: string): YouTubeVideo => ({
  video: id,
  title: id,
  channel: 'c',
  avatar: null,
  thumbnail: null,
  duration: '1:00',
  views: '',
  age: '',
  live: false,
})

describe('questionFor', () => {
  it('asks the page shown, with the token for more', () => {
    expect(questionFor({ kind: 'search', query: 'scania' }, 'home', false)).toEqual({
      action: 'search',
      query: 'scania',
    })
    expect(questionFor({ kind: 'channel', channel: { channel: 'UC1', name: 'x' } }, 'home', true, 't')).toEqual({
      action: 'channel',
      channel: 'UC1',
      more: 't',
    })
    expect(questionFor({ kind: 'playlist', playlist: { playlist: 'PL1', title: 'x' } }, 'history', false)).toEqual({
      action: 'playlist',
      playlist: 'PL1',
    })
  })

  it('asks for the feed only signed in, and nothing for the lists kept here', () => {
    expect(questionFor({ kind: 'tabs' }, 'home', false)).toBeNull()
    expect(questionFor({ kind: 'tabs' }, 'history', true)).toBeNull()
    expect(questionFor({ kind: 'tabs' }, 'upNext', true)).toBeNull()
    expect(questionFor({ kind: 'tabs' }, 'subscriptions', true)).toEqual({ action: 'feed', which: 'subscriptions' })
  })
})

describe('mergeVideos', () => {
  it('adds only new videos, once each', () => {
    const merged = mergeVideos([video('a'), video('b')], [video('b'), video('c'), video('c')])
    expect(merged.map((v) => v.video)).toEqual(['a', 'b', 'c'])
  })

  it('keeps the same list when nothing is new (no re-render of its cards)', () => {
    const prev = [video('a')]
    expect(mergeVideos(prev, [video('a')])).toBe(prev)
  })
})

describe('lightThumb', () => {
  it('takes YouTube’s small thumbnail in the game and the 480 one on a sharp screen', () => {
    const url = 'https://i.ytimg.com/vi/dQw4w9WgXcQ/hq720.jpg?sqp=abc&rs=xyz'
    expect(lightThumb(url)).toBe('https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg')
    expect(lightThumb(url, true)).toBe('https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg')
    expect(lightThumb('https://i9.ytimg.com/vi_webp/dQw4w9WgXcQ/maxresdefault.webp')).toBe(
      'https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg',
    )
  })

  it('leaves other pictures alone', () => {
    expect(lightThumb('https://yt3.ggpht.com/abc=s88')).toBe('https://yt3.ggpht.com/abc=s88')
    expect(lightThumb('https://i.ytimg.com/an_webp/dQw4w9WgXcQ/mqdefault_6s.webp')).toBe(
      'https://i.ytimg.com/an_webp/dQw4w9WgXcQ/mqdefault_6s.webp',
    )
    expect(lightThumb(null)).toBeNull()
  })
})

describe('watchedFraction', () => {
  it('is how far, from a few seconds on', () => {
    expect(watchedFraction(3, 100)).toBe(0)
    expect(watchedFraction(50, 100)).toBe(0.5)
    expect(watchedFraction(150, 100)).toBe(1)
    expect(watchedFraction(50, 0)).toBe(0)
  })
})

describe('qualitiesKey', () => {
  it('goes there and back', () => {
    const qualities = [
      { quality: 'hd1080', label: '1080p' },
      { quality: 'hd720', label: '720p' },
    ]
    expect(qualitiesFromKey(qualitiesKey(qualities))).toEqual(qualities)
    expect(qualitiesFromKey(qualitiesKey([]))).toEqual([])
  })
})
