import { memo, useCallback, useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from 'react'
import { useShallow } from 'zustand/react/shallow'
import type { AudioOutput, YouTubeVideo } from '../../shared/host'
import { formatClock } from '../../cabin/apps/youtube/time'
import {
  command,
  positionNow,
  seekBy,
  setQuality,
  setVolume,
  toggleMute,
  useYouTube,
} from '../../cabin/apps/youtube/youtube'
import {
  ChevronDownIcon,
  CloseIcon,
  NextIcon,
  PauseIcon,
  PhoneIcon,
  PlayIcon,
  SkipIcon,
  SpeakerIcon,
  TruckIcon,
} from './icons'
import { lightThumb, qualitiesFromKey, qualitiesKey } from './logic'
import type { Words } from './words'

/** How long the controls stay over the video after the last touch, while it plays. */
const CONTROLS_HIDE_MS = 3500

/**
 * The video at the top of the YouTube app. In the game the page is cut open here (transparent) and YouTube's own
 * player shows through, from under the page (the host places it where this tells: `show`); on the player's own
 * phone (`remote`) there's nothing under the page, so the video's picture stands in.
 *
 * What makes it light on the game (2026-12-06): each part listens only to what it shows (the time runs in
 * `Progress` alone, and only while the controls show), so a report of YouTube's player that changes nothing seen
 * changes nothing on the page, and the game is sent no new picture of it.
 */
export const VideoStage = memo(function VideoStage({
  video,
  audioOutput,
  audioLabel,
  onToggleAudioOutput,
  remote,
  words,
  onNext,
  onMinimize,
  onStop,
  compact = false,
}: {
  video: YouTubeVideo
  audioOutput: AudioOutput
  audioLabel: string
  onToggleAudioOutput: () => void
  remote: boolean
  words: Words
  onNext: () => void
  onMinimize: () => void
  onStop: () => void
  /** A search is typed: the panel under the video steps aside, for the suggestions above the keyboard. */
  compact?: boolean
}) {
  const holeRef = useRef<HTMLDivElement>(null)
  const [showControls, setShowControls] = useState(true)
  const [qualityOpen, setQualityOpen] = useState(false)
  const hideTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)

  const player = useYouTube(
    useShallow((s) => {
      const st = s.state
      const mine = st !== null && st.video === video.video
      return {
        mine,
        playing: mine && st.state === 1,
        buffering: !mine || st.state === -1 || st.state === 3,
        live: mine ? st.live : video.live,
        duration: mine ? st.duration : 0,
        qualityLabel: mine ? st.qualityLabel : '',
        qualities: mine ? qualitiesKey(st.qualities) : '',
      }
    }),
  )
  const { playing, buffering } = player

  // Hides the controls a few seconds after the last touch, while the video plays.
  const bumpControls = useCallback(() => {
    setShowControls(true)
    clearTimeout(hideTimer.current)
    hideTimer.current = setTimeout(() => {
      setQualityOpen(false)
      setShowControls(false)
    }, CONTROLS_HIDE_MS)
  }, [])

  useEffect(() => {
    if (!playing) {
      clearTimeout(hideTimer.current)
      setShowControls(true)
    } else {
      bumpControls()
    }
    return () => clearTimeout(hideTimer.current)
  }, [playing, video.video, bumpControls])

  // Tells the host the exact pixels of the hole (phone_layers), again only when they change.
  useLayoutEffect(() => {
    if (remote) return
    const el = holeRef.current
    if (!el) return
    let last = ''
    const sendPlace = () => {
      const box = el.getBoundingClientRect()
      const w = Math.round(box.width)
      const h = Math.round(box.height)
      if (w < 80 || h < 60) return
      const cmd = {
        action: 'show' as const,
        x: Math.round(box.left),
        y: Math.round(box.top),
        width: w,
        height: h,
        crop: false,
      }
      const key = `${cmd.x},${cmd.y},${cmd.width},${cmd.height}`
      if (key === last) return
      last = key
      command(cmd)
    }
    sendPlace()
    const obs = new ResizeObserver(sendPlace)
    obs.observe(el)
    const settle = setTimeout(sendPlace, 180)
    return () => {
      clearTimeout(settle)
      obs.disconnect()
    }
  }, [remote])

  const togglePlay = () => {
    command({ action: playing ? 'pause' : 'play' })
    bumpControls()
  }

  const press = (action: () => void) => (e: { stopPropagation: () => void }) => {
    e.stopPropagation()
    action()
    bumpControls()
  }

  const qualities = qualitiesFromKey(player.qualities)
  const poster = lightThumb(video.thumbnail, true)

  return (
    <div className="yt-stage">
      <div
        ref={holeRef}
        className={`yt-hole${remote ? ' is-remote' : ''}`}
        onClick={() => {
          if (showControls && playing) {
            setQualityOpen(false)
            setShowControls(false)
            clearTimeout(hideTimer.current)
          } else {
            bumpControls()
          }
        }}
      >
        {(remote || buffering) && poster && <img className="yt-poster" src={poster} alt="" decoding="async" />}
        {buffering && !remote && !showControls && <span className="yt-buffering" aria-hidden />}

        <div className={`yt-overlay${showControls ? '' : ' is-hidden'}`} aria-hidden={!showControls}>
          <div className="yt-overlay-top">
            <button
              type="button"
              className="yt-round-btn is-small"
              onClick={press(onMinimize)}
              aria-label={words.minimize}
            >
              <ChevronDownIcon />
            </button>
            <span className="yt-overlay-title">{video.title}</span>
            <button
              type="button"
              className="yt-round-btn is-small"
              onClick={press(onStop)}
              aria-label={words.closeVideo}
            >
              <CloseIcon />
            </button>
          </div>

          <div className="yt-overlay-mid">
            <button type="button" className="yt-round-btn" onClick={press(() => seekBy(-10))} aria-label={words.back10}>
              <SkipIcon forward={false} />
            </button>
            <button
              type="button"
              className="yt-round-btn is-main"
              onClick={(e) => {
                e.stopPropagation()
                togglePlay()
              }}
              aria-label={playing ? words.pause : words.play}
            >
              {playing ? <PauseIcon /> : <PlayIcon />}
            </button>
            <button
              type="button"
              className="yt-round-btn"
              onClick={press(() => seekBy(10))}
              aria-label={words.forward10}
            >
              <SkipIcon forward />
            </button>
            <button type="button" className="yt-round-btn" onClick={press(onNext)} aria-label={words.next}>
              <NextIcon />
            </button>
          </div>

          <div className="yt-overlay-bot" onClick={(e) => e.stopPropagation()}>
            <Progress
              videoId={video.video}
              visible={showControls}
              running={showControls && playing}
              live={player.live}
              duration={player.duration}
              liveLabel={words.live}
              onSeek={bumpControls}
            />
            {qualities.length > 0 && (
              <div className="yt-qual-wrap">
                <button
                  type="button"
                  className="yt-chip-btn"
                  aria-label={words.quality}
                  onClick={() => {
                    setQualityOpen((q) => !q)
                    clearTimeout(hideTimer.current)
                  }}
                >
                  {player.qualityLabel || 'Auto'}
                </button>
                {qualityOpen && (
                  <QualityMenu
                    qualities={qualities}
                    onPick={(q) => {
                      setQuality(q)
                      setQualityOpen(false)
                      bumpControls()
                    }}
                  />
                )}
              </div>
            )}
          </div>
        </div>
      </div>

      {!compact && (
        <NowPanel
          video={video}
          playing={playing}
          onTogglePlay={togglePlay}
          onMinimize={onMinimize}
          audioOutput={audioOutput}
          audioLabel={audioLabel}
          onToggleAudioOutput={onToggleAudioOutput}
          words={words}
        />
      )}
    </div>
  )
})

/** The bar and the time: the only part drawn again as the video plays, once a second while the controls show. */
function Progress({
  videoId,
  visible,
  running,
  live,
  duration,
  liveLabel,
  onSeek,
}: {
  videoId: string
  /** The controls show: hidden, nothing here changes (no new picture for the game). */
  visible: boolean
  running: boolean
  live: boolean
  duration: number
  liveLabel: string
  onSeek: () => void
}) {
  // A report from YouTube's player sets the time again (as a seek does), while it shows.
  useYouTube((s) => (visible && s.state?.video === videoId ? s.stateAt : 0))
  const [, setTick] = useState(0)
  const [drag, setDrag] = useState<number | null>(null)
  useEffect(() => {
    if (!running) return
    const id = setInterval(() => setTick((t) => t + 1), 1000)
    return () => clearInterval(id)
  }, [running])

  if (live) {
    return (
      <div className="yt-progress-row">
        <span className="yt-live-dot">{liveLabel}</span>
      </div>
    )
  }
  if (duration <= 0) return <div className="yt-progress-row" />

  const pos = Math.min(duration, positionNow())
  const fraction = drag ?? pos / duration
  const at = (e: PointerEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect()
    return Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width))
  }
  return (
    <div className="yt-progress-row">
      <div
        className={`yt-scrub${drag !== null ? ' is-dragging' : ''}${running ? ' is-running' : ''}`}
        onPointerDown={(e) => {
          e.stopPropagation()
          e.currentTarget.setPointerCapture(e.pointerId)
          setDrag(at(e))
          onSeek()
        }}
        onPointerMove={(e) => {
          if (drag !== null) setDrag(at(e))
        }}
        onPointerUp={(e) => {
          if (drag === null) return
          command({ action: 'seek', seconds: at(e) * duration })
          setDrag(null)
          onSeek()
        }}
        onPointerCancel={() => setDrag(null)}
      >
        <div className="yt-scrub-track">
          <div className="yt-scrub-fill" style={{ transform: `scaleX(${Math.min(1, Math.max(0, fraction))})` }} />
        </div>
        <div className="yt-scrub-knob" style={{ left: `${Math.min(100, Math.max(0, fraction * 100))}%` }} />
      </div>
      <span className="yt-time">
        {formatClock(drag !== null ? drag * duration : pos)} / {formatClock(duration)}
      </span>
    </div>
  )
}

function QualityMenu({
  qualities,
  onPick,
}: {
  qualities: { quality: string; label: string }[]
  onPick: (quality: string) => void
}) {
  const quality = useYouTube((s) => s.quality)
  return (
    <div className="yt-qual-menu" role="menu">
      <button type="button" className={quality === 'auto' ? 'active' : ''} onClick={() => onPick('auto')}>
        Auto
      </button>
      {qualities.slice(0, 6).map((q) => (
        <button
          key={q.quality}
          type="button"
          className={quality === q.quality ? 'active' : ''}
          onClick={() => onPick(q.quality)}
        >
          {q.label || q.quality}
        </button>
      ))}
    </div>
  )
}

/** Under the video: its title and channel, minimize, play/pause, where the sound comes out and its volume. */
function NowPanel({
  video,
  playing,
  onTogglePlay,
  onMinimize,
  audioOutput,
  audioLabel,
  onToggleAudioOutput,
  words,
}: {
  video: YouTubeVideo
  playing: boolean
  onTogglePlay: () => void
  onMinimize: () => void
  audioOutput: AudioOutput
  audioLabel: string
  onToggleAudioOutput: () => void
  words: Words
}) {
  const { muted, volume } = useYouTube(useShallow((s) => ({ muted: s.muted, volume: s.volume })))
  const heard = muted ? 0 : volume
  const level: 0 | 1 | 2 = heard === 0 ? 0 : heard < 50 ? 1 : 2
  return (
    <div className="yt-now">
      <div className="yt-now-head">
        <button
          type="button"
          className="yt-now-min"
          onClick={onMinimize}
          aria-label={words.minimize}
          title={words.minimize}
        >
          <ChevronDownIcon />
        </button>
        <div className="yt-now-copy">
          <strong>{video.title}</strong>
          <span>{video.channel}</span>
        </div>
        <button
          type="button"
          className="yt-now-play"
          onClick={onTogglePlay}
          aria-label={playing ? words.pause : words.play}
        >
          {playing ? <PauseIcon /> : <PlayIcon />}
        </button>
      </div>
      <div className="yt-now-controls">
        <button
          type="button"
          className={`yt-out-pill${audioOutput === 'device' ? ' is-device' : ''}`}
          onClick={onToggleAudioOutput}
          title={words.audioOutputTitle}
        >
          {audioOutput === 'device' ? <PhoneIcon /> : <TruckIcon />}
          <span>{audioLabel}</span>
        </button>
        <div className="yt-volume">
          <button
            type="button"
            className="yt-vol-btn"
            onClick={toggleMute}
            aria-label={heard === 0 ? words.unmute : words.mute}
          >
            <SpeakerIcon level={level} />
          </button>
          <button
            type="button"
            className="yt-vol-step"
            onClick={() => setVolume(heard - 10)}
            aria-label={`${words.volume} −`}
          >
            −
          </button>
          <input
            type="range"
            min={0}
            max={100}
            step={5}
            value={heard}
            className="yt-vol-slider"
            style={{ ['--yt-vol' as string]: `${heard}%` }}
            aria-label={words.volume}
            onChange={(e) => setVolume(Number(e.target.value))}
          />
          <button
            type="button"
            className="yt-vol-step"
            onClick={() => setVolume(heard + 10)}
            aria-label={`${words.volume} +`}
          >
            +
          </button>
          <span className="yt-vol-pct">{heard}%</span>
        </div>
      </div>
    </div>
  )
}
