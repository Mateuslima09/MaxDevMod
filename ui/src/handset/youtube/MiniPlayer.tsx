import { memo, useLayoutEffect, useRef } from 'react'
import { useShallow } from 'zustand/react/shallow'
import type { YouTubeVideo } from '../../shared/host'
import { command, useYouTube } from '../../cabin/apps/youtube/youtube'
import { CloseIcon, PauseIcon, PlayIcon } from './icons'
import { lightThumb } from './logic'
import type { Words } from './words'

export interface MiniRect {
  left: number
  top: number
  width: number
  height: number
}

/**
 * Floating corner miniplayer (Picture-in-Picture), shown over the Browse/Home screen when the player minimizes a
 * video: the host places YouTube's live video under this rounded rectangle (`show`), while `YouTubeApp` punches a
 * matching rounded hole through `.yt-body-wrap` so the live video shines through cleanly.
 *
 * Kept light on the game: listens only to playing/buffering/live and a 2.5%-quantized progress step (no 1 Hz tick),
 * so minimizing a video sends almost zero extra frames of the handset UI to the game.
 */
export const MiniPlayer = memo(function MiniPlayer({
  video,
  remote,
  words,
  onExpand,
  onStop,
  onRectChange,
}: {
  video: YouTubeVideo
  remote: boolean
  words: Words
  onExpand: () => void
  onStop: () => void
  onRectChange: (rect: MiniRect | null) => void
}) {
  const boxRef = useRef<HTMLDivElement>(null)

  const player = useYouTube(
    useShallow((s) => {
      const st = s.state
      const mine = st !== null && st.video === video.video
      const duration = mine ? st.duration : 0
      const live = mine ? st.live : video.live
      // Quantized to 40 steps (2.5%): smooth enough for the 3px bar while avoiding 1 Hz repaints in-game.
      const step =
        !live && duration > 0 && mine ? Math.round(Math.min(1, Math.max(0, st.time / duration)) * 40) / 40 : 0
      return {
        playing: mine && st.state === 1,
        buffering: !mine || st.state === -1 || st.state === 3,
        live,
        step,
      }
    }),
  )

  useLayoutEffect(() => {
    const el = boxRef.current
    if (!el) return
    let last = ''
    const measure = () => {
      const box = el.getBoundingClientRect()
      const left = Math.round(box.left)
      const top = Math.round(box.top)
      const width = Math.round(box.width)
      const height = Math.round(box.height)
      if (width < 80 || height < 45) return
      const key = `${left},${top},${width},${height}`
      if (key === last) return
      last = key
      onRectChange({ left, top, width, height })
      if (!remote) {
        command({ action: 'show', x: left, y: top, width, height, crop: false })
      }
    }
    measure()
    const obs = new ResizeObserver(measure)
    obs.observe(el)
    const settle = setTimeout(measure, 160)
    return () => {
      clearTimeout(settle)
      obs.disconnect()
      onRectChange(null)
    }
  }, [remote, onRectChange])

  const poster = lightThumb(video.thumbnail, true)

  return (
    <div
      ref={boxRef}
      className={`yt-mini${remote ? ' is-remote' : ''}`}
      role="button"
      tabIndex={0}
      aria-label={`${words.expandVideo}: ${video.title}`}
      onClick={onExpand}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault()
          onExpand()
        }
      }}
    >
      {(remote || player.buffering) && poster && <img className="yt-mini-poster" src={poster} alt="" decoding="async" />}

      <div className="yt-mini-controls">
        <button
          type="button"
          className="yt-mini-btn"
          aria-label={player.playing ? words.pause : words.play}
          onClick={(e) => {
            e.stopPropagation()
            command({ action: player.playing ? 'pause' : 'play' })
          }}
        >
          {player.playing ? <PauseIcon /> : <PlayIcon />}
        </button>
        <button
          type="button"
          className="yt-mini-btn"
          aria-label={words.closeVideo}
          onClick={(e) => {
            e.stopPropagation()
            onStop()
          }}
        >
          <CloseIcon />
        </button>
      </div>

      <div className="yt-mini-bar" aria-hidden>
        <div
          className="yt-mini-bar-fill"
          style={{ transform: `scaleX(${player.live ? 1 : player.step})` }}
        />
      </div>
    </div>
  )
})
