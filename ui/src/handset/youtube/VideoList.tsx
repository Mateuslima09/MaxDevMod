import { memo, type SyntheticEvent } from 'react'
import type { YouTubeVideo } from '../../shared/host'
import { lightThumb } from './logic'

/**
 * The YouTube app's lists of videos: a grid of cards (Home, search, a channel's, a playlist's) and rows (Up next,
 * History, the videos as a search is typed). Each card is drawn again only when its own video or whether it's the
 * one playing changes (`memo`): before 2026-12-06 every report of YouTube's player (one a second while it plays)
 * drew every card again, measured 12 of 12 a second with a page of 12 videos.
 */

/** Shown as it arrives (a quick fade, in CSS), not set from React: no card is drawn again for it. */
function shown(event: SyntheticEvent<HTMLImageElement>) {
  event.currentTarget.dataset.loaded = '1'
}

/** A picture that didn't come: its place stays the plain placeholder. */
function missing(event: SyntheticEvent<HTMLImageElement>) {
  event.currentTarget.style.visibility = 'hidden'
}

interface Labels {
  live: string
  nowPlaying: string
}

const Thumb = memo(function Thumb({
  video,
  sharp,
  active,
  progress,
  labels,
}: {
  video: YouTubeVideo
  sharp: boolean
  active: boolean
  progress?: number
  labels: Labels
}) {
  const src = lightThumb(video.thumbnail, sharp)
  return (
    <div className="yt-thumb">
      {src && (
        <img src={src} alt="" loading="lazy" decoding="async" draggable={false} onLoad={shown} onError={missing} />
      )}
      {active ? (
        <span className="yt-badge is-playing">
          <i aria-hidden className="yt-eq">
            <b />
            <b />
            <b />
          </i>
          {labels.nowPlaying}
        </span>
      ) : video.live ? (
        <span className="yt-badge is-live">{labels.live}</span>
      ) : video.duration ? (
        <span className="yt-badge">{video.duration}</span>
      ) : null}
      {progress !== undefined && progress > 0 && (
        <span className="yt-thumb-progress" aria-hidden>
          <span style={{ transform: `scaleX(${progress})` }} />
        </span>
      )}
    </div>
  )
})

const VideoCard = memo(function VideoCard({
  video,
  active,
  sharp,
  labels,
  onPick,
}: {
  video: YouTubeVideo
  active: boolean
  sharp: boolean
  labels: Labels
  onPick: (video: YouTubeVideo) => void
}) {
  const meta = [video.views, video.age].filter(Boolean).join(' · ')
  return (
    <button type="button" className={`yt-card${active ? ' is-playing' : ''}`} onClick={() => onPick(video)}>
      <Thumb video={video} sharp={sharp} active={active} labels={labels} />
      <span className="yt-card-info">
        {video.avatar ? (
          <img className="yt-avatar" src={video.avatar} alt="" loading="lazy" decoding="async" onError={missing} />
        ) : (
          <span className="yt-avatar is-letter" aria-hidden>
            {(video.channel || 'Y').slice(0, 1).toUpperCase()}
          </span>
        )}
        <span className="yt-card-text">
          <span className="yt-card-title">{video.title}</span>
          <span className="yt-card-meta">
            {video.channel}
            {meta && video.channel ? ' · ' : ''}
            {meta}
          </span>
        </span>
      </span>
    </button>
  )
})

/** Cards, one a row on the phone, two on the iPad (CSS). */
export const VideoGrid = memo(function VideoGrid({
  videos,
  activeId,
  sharp,
  labels,
  onPick,
}: {
  videos: readonly YouTubeVideo[]
  activeId: string | undefined
  sharp: boolean
  labels: Labels
  onPick: (video: YouTubeVideo) => void
}) {
  return (
    <div className="yt-grid">
      {videos.map((v) => (
        <VideoCard
          key={v.video}
          video={v}
          active={activeId === v.video}
          sharp={sharp}
          labels={labels}
          onPick={onPick}
        />
      ))}
    </div>
  )
})

const VideoRow = memo(function VideoRow({
  video,
  active,
  progress,
  sharp,
  labels,
  onPick,
}: {
  video: YouTubeVideo
  active: boolean
  progress?: number
  sharp: boolean
  labels: Labels
  onPick: (video: YouTubeVideo) => void
}) {
  const meta = [video.channel, video.views].filter(Boolean).join(' · ')
  return (
    <button type="button" className={`yt-row${active ? ' is-playing' : ''}`} onClick={() => onPick(video)}>
      <Thumb video={video} sharp={sharp} active={active} progress={progress} labels={labels} />
      <span className="yt-row-text">
        <span className="yt-card-title">{video.title}</span>
        <span className="yt-card-meta">{meta}</span>
      </span>
    </button>
  )
})

/** Rows: a small picture and the title beside it (`progress`: how far each was watched, 0-1, by its id). */
export const VideoRows = memo(function VideoRows({
  videos,
  activeId,
  progress,
  sharp,
  labels,
  onPick,
}: {
  videos: readonly YouTubeVideo[]
  activeId: string | undefined
  progress?: ReadonlyMap<string, number>
  sharp: boolean
  labels: Labels
  onPick: (video: YouTubeVideo) => void
}) {
  return (
    <div className="yt-rows">
      {videos.map((v) => (
        <VideoRow
          key={v.video}
          video={v}
          active={activeId === v.video}
          progress={progress?.get(v.video)}
          sharp={sharp}
          labels={labels}
          onPick={onPick}
        />
      ))}
    </div>
  )
})

/** The shapes of the cards coming, while YouTube answers: still (no shimmer), as anything moving on the page is a
 * picture the game is sent again, every frame. */
export function SkeletonGrid({ count = 4 }: { count?: number }) {
  return (
    <div className="yt-grid" aria-hidden>
      {Array.from({ length: count }, (_, i) => (
        <div key={i} className="yt-card is-skeleton">
          <div className="yt-thumb" />
          <div className="yt-card-info">
            <span className="yt-avatar" />
            <span className="yt-card-text">
              <span className="yt-sk-line" />
              <span className="yt-sk-line is-short" />
            </span>
          </div>
        </div>
      ))}
    </div>
  )
}

export function SkeletonRows({ count = 3 }: { count?: number }) {
  return (
    <div className="yt-rows" aria-hidden>
      {Array.from({ length: count }, (_, i) => (
        <div key={i} className="yt-row is-skeleton">
          <div className="yt-thumb" />
          <span className="yt-row-text">
            <span className="yt-sk-line" />
            <span className="yt-sk-line is-short" />
          </span>
        </div>
      ))}
    </div>
  )
}
