import '@fontsource-variable/roboto'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react'
import { useShallow } from 'zustand/react/shallow'
import {
  postToHost,
  type AudioOutput,
  type YouTubeChannel,
  type YouTubePlaylist,
  type YouTubeVideo,
} from '../../shared/host'
import { useCharacterSwitches } from '../../cabin/state/store'
import { useKeyboard } from '../../cabin/keyboard/store'
import { TextField } from '../../cabin/keyboard/TextField'
import {
  ask,
  clearWatched,
  command,
  comingUp,
  nextVideo,
  play,
  rememberSearch,
  setLanguage,
  signIn,
  signOut,
  stopVideo,
  useYouTube,
} from '../../cabin/apps/youtube/youtube'
import { usePrefs } from '../prefs'
import { AlertIcon, ChevronLeftIcon, HistoryIcon, PhoneIcon, SearchIcon, TruckIcon, YouTubeMark } from './icons'
import { mergeVideos, questionFor, watchedFraction, type BrowseView, type Tab } from './logic'
import { MiniPlayer, type MiniRect } from './MiniPlayer'
import { SkeletonGrid, SkeletonRows, VideoGrid, VideoRows } from './VideoList'
import { VideoStage } from './VideoStage'
import { CATEGORY_CHIPS, QUICK_TOPICS, WORDS, type CategoryChip, type Words } from './words'
import './youtube.css'
import './lists.css'

const FIELD_ID = 'ipad-youtube-search'
/** How far before the end of the list the next page is asked for, px (as the list scrolls). */
const MORE_AHEAD_PX = 700

interface Results {
  videos: YouTubeVideo[]
  channels: YouTubeChannel[]
  playlists: YouTubePlaylist[]
  more: string | null
  loading: boolean
  failed: boolean
}

const NO_RESULTS: Results = { videos: [], channels: [], playlists: [], more: null, loading: false, failed: false }

/** Rounded-rectangle cutout mask over `.yt-body-wrap` so the live video under the page shines through `MiniPlayer`. */
function miniHoleMask(x: number, y: number, width: number, height: number, radius = 12): CSSProperties {
  const shape = `<svg xmlns='http://www.w3.org/2000/svg' width='${width}' height='${height}'><rect width='${width}' height='${height}' rx='${radius}'/></svg>`
  return {
    maskImage: `linear-gradient(#000 0 0), url("data:image/svg+xml,${encodeURIComponent(shape)}")`,
    maskPosition: `0 0, ${x}px ${y}px`,
    maskSize: `100% 100%, ${width}px ${height}px`,
    maskRepeat: 'no-repeat',
    maskComposite: 'exclude',
  }
}

/**
 * YouTube on the phone and iPad in the game (and on the player's own phone, `remote`): YouTube's look (its chips,
 * cards, watch screen, floating corner miniplayer), light or dark as the phone is. Rewritten 2026-12-06 to be light
 * on the game: each part listens only to what it shows (the store's player reports reach the video's own controls,
 * not the lists), the cards are drawn again only when theirs changes, small thumbnails, nothing moving on the page
 * that doesn't have to.
 */
export function IpadYouTubeApp({
  language = 'pt',
  remote = false,
  onHome,
  onHoleChange,
}: {
  language?: 'en' | 'pt'
  remote?: boolean
  onHome: () => void
  /** Tells `HandsetApp` whether a live video hole is open right now (opaque otherwise, preventing first-open flash). */
  onHoleChange?: (open: boolean) => void
}) {
  const words = WORDS[language]
  const labels = useMemo(() => ({ live: words.live, nowPlaying: words.nowPlaying }), [words])
  const current = useYouTube((s) => s.current)
  const { signedIn, avatar, signingIn } = useYouTube(
    useShallow((s) => ({ signedIn: !!s.account?.signedIn, avatar: s.account?.avatar ?? null, signingIn: s.signingIn })),
  )
  const audioOutput = useCharacterSwitches((s) => s.audioOutput)
  const deviceKind = usePrefs().device
  const toggleAudioOutput = useCallback(() => {
    const next: AudioOutput = useCharacterSwitches.getState().audioOutput === 'device' ? 'cabin' : 'device'
    useCharacterSwitches.setState({ audioOutput: next })
    postToHost({ type: 'audioOutput', which: next })
  }, [])
  const deviceLabel = deviceKind === 'ipad' ? words.audioIpad : words.audioPhone
  const audioLabel = audioOutput === 'device' ? deviceLabel : words.audioCabin

  const [query, setQuery] = useState('')
  const [tab, setTab] = useState<Tab>('home')
  const [view, setView] = useState<BrowseView>({ kind: 'tabs' })
  const [activeChip, setActiveChip] = useState<string | null>(null)
  const [results, setResults] = useState<Results>(NO_RESULTS)
  const [loadingMore, setLoadingMore] = useState(false)
  const [accountMenu, setAccountMenu] = useState(false)
  const [watchOpen, setWatchOpen] = useState(false)
  const [miniRect, setMiniRect] = useState<MiniRect | null>(null)
  const typing = useKeyboard((s) => s.field?.id === FIELD_ID)
  const reqSeq = useRef(0)
  const bodyWrapRef = useRef<HTMLDivElement>(null)
  const bodyRef = useRef<HTMLDivElement>(null)
  const sentinelRef = useRef<HTMLDivElement>(null)

  const showWatch = current !== null && watchOpen && !typing
  const showMini = current !== null && !watchOpen && !typing
  const hasActiveHole = !remote && (showWatch || showMini)

  useEffect(() => {
    if (!current) setWatchOpen(false)
  }, [current])

  // Tells HandsetApp whether a live video hole is open right now (keeps the phone opaque until a video is shown).
  useLayoutEffect(() => {
    onHoleChange?.(hasActiveHole)
  }, [hasActiveHole, onHoleChange])

  // Hides the host video only when no hole is open (switching between Watch and MiniPlayer keeps it visible smoothly).
  useEffect(() => {
    if (!remote && !hasActiveHole) command({ action: 'hide' })
  }, [remote, hasActiveHole])

  // YouTube in the cab's language; the video hidden again on leaving the app.
  useEffect(() => {
    setLanguage(language)
    return () => {
      onHoleChange?.(false)
      if (!remote) command({ action: 'hide' })
    }
  }, [language, remote, onHoleChange])

  // A page's videos, asked for as the page or tab changes (the answer to an older ask is dropped).
  const loadContent = useCallback(
    async (targetView: BrowseView, targetTab: Tab) => {
      const question = questionFor(targetView, targetTab, signedIn)
      const seq = ++reqSeq.current
      setLoadingMore(false)
      if (!question) {
        setResults(NO_RESULTS)
        return
      }
      setResults({ ...NO_RESULTS, loading: true })
      const ans = await ask(question)
      if (reqSeq.current !== seq) return
      if (ans.failed) {
        setResults({ ...NO_RESULTS, failed: true })
        return
      }
      setResults({
        videos: ans.videos ?? [],
        channels: ans.channels ?? [],
        playlists: ans.playlists ?? [],
        more: ans.more ?? null,
        loading: false,
        failed: false,
      })
    },
    [signedIn],
  )

  useEffect(() => {
    void loadContent(view, tab)
  }, [view, tab, loadContent])

  // A new page starts at its top.
  useLayoutEffect(() => {
    bodyRef.current?.scrollTo({ top: 0 })
  }, [view, tab])

  // The latest of what the list's callbacks need, so the callbacks themselves never change (and no card with them).
  const latest = useRef({ view, tab, results, loadingMore, signedIn })
  useLayoutEffect(() => {
    latest.current = { view, tab, results, loadingMore, signedIn }
  })

  const loadMore = useCallback(async () => {
    const { view: v, tab: t, results: r, loadingMore: busy, signedIn: s } = latest.current
    if (!r.more || busy || r.loading) return
    const question = questionFor(v, t, s, r.more)
    if (!question) return
    const seq = reqSeq.current
    setLoadingMore(true)
    const ans = await ask(question)
    if (reqSeq.current !== seq) return
    setLoadingMore(false)
    if (ans.failed) return
    setResults((prev) => ({ ...prev, videos: mergeVideos(prev.videos, ans.videos ?? []), more: ans.more ?? null }))
  }, [])

  // The next page asked for as the list nears its end (the button stays for when that doesn't work).
  const hasMore = !!results.more && !results.loading
  useEffect(() => {
    const root = bodyRef.current
    const target = sentinelRef.current
    if (!hasMore || !root || !target || typeof IntersectionObserver === 'undefined') return
    const watch = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) void loadMore()
      },
      { root, rootMargin: `0px 0px ${MORE_AHEAD_PX}px 0px` },
    )
    watch.observe(target)
    return () => watch.disconnect()
  }, [hasMore, loadMore, results.videos.length])

  const submitSearch = useCallback((text: string) => {
    const trimmed = text.trim()
    if (!trimmed) return
    rememberSearch(trimmed)
    setQuery(trimmed)
    setActiveChip(null)
    useKeyboard.getState().detach(FIELD_ID)
    setView({ kind: 'search', query: trimmed })
  }, [])

  const pickCategoryChip = (chip: CategoryChip | null) => {
    useKeyboard.getState().detach(FIELD_ID)
    setTab('home')
    if (!chip) {
      setActiveChip(null)
      setView({ kind: 'tabs' })
      return
    }
    setActiveChip(chip.id)
    setView({ kind: 'search', query: chip.query })
  }

  const pickTab = (next: Tab) => {
    useKeyboard.getState().detach(FIELD_ID)
    setActiveChip(null)
    setView({ kind: 'tabs' })
    setTab(next)
  }

  const pickVideo = useCallback((video: YouTubeVideo) => {
    useKeyboard.getState().detach(FIELD_ID)
    const { view: v, results: r } = latest.current
    if (v.kind === 'playlist') {
      play(video, false, { playlist: v.playlist.playlist, title: v.playlist.title, videos: r.videos, more: r.more })
    } else {
      play(video, false)
    }
    setWatchOpen(true)
  }, [])

  const handleBack = () => {
    useKeyboard.getState().detach(FIELD_ID)
    if (watchOpen) {
      setWatchOpen(false)
      return
    }
    if (view.kind !== 'tabs') {
      setActiveChip(null)
      setView({ kind: 'tabs' })
      return
    }
    onHome()
  }

  const onNext = useCallback(() => {
    const next = nextVideo()
    if (next) play(next, false)
  }, [])
  const onMinimize = useCallback(() => setWatchOpen(false), [])
  const onExpand = useCallback(() => setWatchOpen(true), [])
  const onStop = useCallback(() => {
    stopVideo()
    setWatchOpen(false)
    if (!remote) command({ action: 'hide' })
  }, [remote])

  const miniMaskStyle = useMemo<CSSProperties>(() => {
    if (!showMini || remote || !miniRect || !bodyWrapRef.current) return {}
    const wrap = bodyWrapRef.current.getBoundingClientRect()
    return miniHoleMask(
      Math.round(miniRect.left - wrap.left),
      Math.round(miniRect.top - wrap.top),
      miniRect.width,
      miniRect.height,
    )
  }, [showMini, remote, miniRect])

  const hasVideo = current !== null
  const activeId = current?.video
  const showRail = view.kind === 'tabs' || activeChip !== null
  const pageKey = view.kind === 'tabs' ? `tab-${tab}` : `${view.kind}-${activeChip ?? ''}-${JSON.stringify(view)}`
  const { videos, channels, playlists, more, loading, failed } = results

  return (
    <div className="yt-app">
      <header className="yt-header" hidden={showWatch}>
        <button
          type="button"
          className="yt-back"
          onClick={handleBack}
          aria-label={view.kind === 'tabs' ? words.home : words.back}
        >
          <ChevronLeftIcon />
        </button>
        <span className="yt-logo" aria-label="YouTube">
          <YouTubeMark />
          <b>YouTube</b>
        </span>

        <div className="yt-search">
          {remote ? (
            <label className="yt-search-native">
              <SearchIcon />
              <input
                type="search"
                placeholder={words.search}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') submitSearch(query)
                }}
              />
            </label>
          ) : (
            <TextField
              id={FIELD_ID}
              value={query}
              onChange={setQuery}
              onSubmit={() => submitSearch(query)}
              returnKind="search"
              hint={words.search}
              label={words.search}
              icon={<SearchIcon />}
            />
          )}
        </div>

        <button
          type="button"
          className={`yt-out-btn${audioOutput === 'device' ? ' is-device' : ''}`}
          onClick={toggleAudioOutput}
          title={words.audioOutputTitle}
          aria-label={`${words.audioOutputTitle}: ${audioLabel}`}
        >
          {audioOutput === 'device' ? <PhoneIcon /> : <TruckIcon />}
          <span>{audioLabel}</span>
        </button>

        <div className="yt-account">
          {signedIn ? (
            <button
              type="button"
              className="yt-avatar-btn"
              onClick={() => setAccountMenu((v) => !v)}
              aria-label={words.account}
            >
              {avatar ? <img src={avatar} alt="" /> : <span>YT</span>}
            </button>
          ) : (
            <button type="button" className="yt-signin" onClick={() => signIn()} disabled={signingIn}>
              {signingIn ? words.signingIn : words.signIn}
            </button>
          )}
          {accountMenu && signedIn && (
            <>
              <div className="yt-menu-scrim" onClick={() => setAccountMenu(false)} />
              <div className="yt-menu">
                <button
                  type="button"
                  onClick={() => {
                    setAccountMenu(false)
                    signOut()
                  }}
                >
                  {words.signOut}
                </button>
              </div>
            </>
          )}
        </div>
      </header>

      {showWatch && current && (
        <div className="yt-watch">
          <VideoStage
            video={current}
            audioOutput={audioOutput}
            audioLabel={audioLabel}
            onToggleAudioOutput={toggleAudioOutput}
            remote={remote}
            words={words}
            onNext={onNext}
            onMinimize={onMinimize}
            onStop={onStop}
          />
          <div className="yt-watch-next">
            <div className="yt-section-title">{words.tabUpNext}</div>
            <UpNextList words={words} labels={labels} sharp={remote} onPick={pickVideo} />
          </div>
        </div>
      )}

      <div className="yt-body-wrap" ref={bodyWrapRef} hidden={showWatch} style={miniMaskStyle}>
        <div className={`yt-body${showMini ? ' has-mini' : ''}`} ref={bodyRef}>
        {typing && (
          <SearchPanel
            query={query}
            words={words}
            labels={labels}
            activeId={activeId}
            sharp={remote}
            onSubmit={submitSearch}
            onPick={pickVideo}
          />
        )}

        {/* Kept while the search is typed (hidden), so the list and where it was scrolled are there after. */}
        <div className="yt-page" hidden={typing}>
          {showRail ? (
            <nav className="yt-rail" aria-label={words.tabHome}>
              <button
                type="button"
                className={`yt-chip${tab === 'home' && activeChip === null && view.kind === 'tabs' ? ' active' : ''}`}
                onClick={() => pickCategoryChip(null)}
              >
                {words.chipAll}
              </button>
              {signedIn && (
                <button
                  type="button"
                  className={`yt-chip${tab === 'subscriptions' && view.kind === 'tabs' ? ' active' : ''}`}
                  onClick={() => pickTab('subscriptions')}
                >
                  {words.tabSubs}
                </button>
              )}
              {hasVideo && (
                <button
                  type="button"
                  className={`yt-chip${tab === 'upNext' && view.kind === 'tabs' ? ' active' : ''}`}
                  onClick={() => pickTab('upNext')}
                >
                  {words.tabUpNext}
                </button>
              )}
              <button
                type="button"
                className={`yt-chip${tab === 'history' && view.kind === 'tabs' ? ' active' : ''}`}
                onClick={() => pickTab('history')}
              >
                <HistoryIcon />
                {words.tabHistory}
              </button>
              <span className="yt-rail-sep" aria-hidden />
              {CATEGORY_CHIPS[language].map((chip) => (
                <button
                  key={chip.id}
                  type="button"
                  className={`yt-chip${activeChip === chip.id ? ' active' : ''}`}
                  onClick={() => pickCategoryChip(chip)}
                >
                  {chip.label}
                </button>
              ))}
            </nav>
          ) : (
            <div className="yt-subhead">
              <span className="yt-subhead-title">
                {view.kind === 'search'
                  ? `“${view.query}”`
                  : view.kind === 'channel'
                    ? view.channel.name
                    : view.playlist.title}
              </span>
              <button type="button" className="yt-chip" onClick={() => pickTab('home')}>
                {words.tabHome}
              </button>
            </div>
          )}

          <div className="yt-content" key={pageKey}>
            {view.kind === 'tabs' && tab === 'upNext' && (
              <UpNextList words={words} labels={labels} sharp={remote} onPick={pickVideo} />
            )}

            {view.kind === 'tabs' && tab === 'history' && (
              <WatchedList words={words} labels={labels} sharp={remote} activeId={activeId} onPick={pickVideo} />
            )}

            {view.kind === 'tabs' && tab === 'home' && !signedIn && (
              <>
                <div className="yt-welcome">
                  <span className="yt-welcome-mark">
                    <YouTubeMark />
                  </span>
                  <div className="yt-welcome-copy">
                    <strong>YouTube</strong>
                    <span>{words.signedOutHint}</span>
                  </div>
                  <button type="button" className="yt-signin is-solid" onClick={() => signIn()} disabled={signingIn}>
                    {signingIn ? words.signingIn : words.signIn}
                  </button>
                </div>
                <div className="yt-topics">
                  {QUICK_TOPICS[language].map((topic) => (
                    <button
                      key={topic}
                      type="button"
                      className="yt-chip is-outline"
                      onClick={() => submitSearch(topic)}
                    >
                      <SearchIcon />
                      {topic}
                    </button>
                  ))}
                </div>
                <WatchedList
                  words={words}
                  labels={labels}
                  sharp={remote}
                  activeId={activeId}
                  onPick={pickVideo}
                  title={words.continueWatching}
                  limit={6}
                  quiet
                />
              </>
            )}

            {(view.kind !== 'tabs' || (signedIn && (tab === 'home' || tab === 'subscriptions'))) && (
              <>
                {loading && <SkeletonGrid count={4} />}
                {!loading && failed && (
                  <div className="yt-empty">
                    <AlertIcon />
                    <p>{words.failed}</p>
                    <button type="button" className="yt-pill-btn" onClick={() => void loadContent(view, tab)}>
                      {words.retry}
                    </button>
                  </div>
                )}

                {!loading && !failed && (channels.length > 0 || playlists.length > 0) && (
                  <div className="yt-shelf">
                    {channels.slice(0, 3).map((ch) => (
                      <button
                        key={ch.channel}
                        type="button"
                        className="yt-shelf-item"
                        onClick={() => setView({ kind: 'channel', channel: ch })}
                      >
                        {ch.avatar ? (
                          <img src={ch.avatar} alt="" loading="lazy" decoding="async" />
                        ) : (
                          <span className="yt-avatar is-letter">{ch.name.slice(0, 1)}</span>
                        )}
                        <span className="yt-shelf-meta">
                          <strong>{ch.name}</strong>
                          {ch.subscribers && <span>{ch.subscribers}</span>}
                        </span>
                      </button>
                    ))}
                    {playlists.slice(0, 2).map((pl) => (
                      <button
                        key={pl.playlist}
                        type="button"
                        className="yt-shelf-item"
                        onClick={() => setView({ kind: 'playlist', playlist: pl })}
                      >
                        {pl.thumbnail && (
                          <img src={pl.thumbnail} alt="" className="is-pl" loading="lazy" decoding="async" />
                        )}
                        <span className="yt-shelf-meta">
                          <strong>{pl.title}</strong>
                          <span>{pl.count || pl.channel}</span>
                        </span>
                      </button>
                    ))}
                  </div>
                )}

                {!loading && !failed && videos.length > 0 && (
                  <VideoGrid videos={videos} activeId={activeId} sharp={remote} labels={labels} onPick={pickVideo} />
                )}

                {!loading && !failed && videos.length === 0 && channels.length === 0 && (
                  <div className="yt-empty">
                    <SearchIcon />
                    <p>{words.noResults}</p>
                  </div>
                )}

                {!loading && more && (
                  <>
                    <div ref={sentinelRef} className="yt-sentinel" aria-hidden />
                    {loadingMore ? (
                      <SkeletonGrid count={2} />
                    ) : (
                      <button type="button" className="yt-pill-btn is-more" onClick={() => void loadMore()}>
                        {words.loadMore}
                      </button>
                    )}
                  </>
                )}
              </>
            )}
          </div>
        </div>
      </div>
      </div>

      {showMini && current && (
        <MiniPlayer
          video={current}
          remote={remote}
          words={words}
          onExpand={onExpand}
          onStop={onStop}
          onRectChange={setMiniRect}
        />
      )}
    </div>
  )
}

/** As the search is typed: YouTube's suggestions, the searches made, and the first videos found (a moment after the
 * typing stops: each is a search of YouTube's). */
function SearchPanel({
  query,
  words,
  labels,
  activeId,
  sharp,
  onSubmit,
  onPick,
}: {
  query: string
  words: Words
  labels: { live: string; nowPlaying: string }
  activeId: string | undefined
  sharp: boolean
  onSubmit: (text: string) => void
  onPick: (video: YouTubeVideo) => void
}) {
  const searches = useYouTube((s) => s.searches)
  const [suggestions, setSuggestions] = useState<string[]>([])
  const [liveVideos, setLiveVideos] = useState<YouTubeVideo[]>([])
  const [liveLoading, setLiveLoading] = useState(false)
  const trimmed = query.trim()

  useEffect(() => {
    if (!trimmed) {
      setSuggestions([])
      setLiveVideos([])
      setLiveLoading(false)
      return
    }
    let cancelled = false
    const sugTimer = setTimeout(() => {
      ask({ action: 'suggest', query: trimmed }).then((ans) => {
        if (!cancelled) setSuggestions((ans.suggestions ?? []).slice(0, 5))
      })
    }, 180)
    // The videos only from two letters on, and after a pause: a search is heavier than a suggestion.
    const vidTimer =
      trimmed.length >= 2
        ? setTimeout(() => {
            setLiveLoading(true)
            ask({ action: 'search', query: trimmed }).then((ans) => {
              if (cancelled) return
              setLiveLoading(false)
              if (!ans.failed) setLiveVideos((ans.videos ?? []).slice(0, 6))
            })
          }, 450)
        : undefined
    return () => {
      cancelled = true
      clearTimeout(sugTimer)
      clearTimeout(vidTimer)
    }
  }, [trimmed])

  return (
    <div className="yt-suggest">
      {trimmed && (
        <button type="button" className="yt-sug-row is-primary" onClick={() => onSubmit(trimmed)}>
          <SearchIcon />
          <span>{trimmed}</span>
        </button>
      )}
      {suggestions
        .filter((s) => s.toLocaleLowerCase() !== trimmed.toLocaleLowerCase())
        .map((s) => (
          <button key={s} type="button" className="yt-sug-row" onClick={() => onSubmit(s)}>
            <SearchIcon />
            <span>{s}</span>
          </button>
        ))}
      {!trimmed && searches.length > 0 && (
        <>
          <div className="yt-section-title">{words.recentSearches}</div>
          {searches.map((s) => (
            <button key={s} type="button" className="yt-sug-row" onClick={() => onSubmit(s)}>
              <HistoryIcon />
              <span>{s}</span>
            </button>
          ))}
        </>
      )}
      {trimmed && (liveLoading || liveVideos.length > 0) && (
        <>
          <div className="yt-section-title">{words.liveResults}</div>
          {liveVideos.length > 0 ? (
            <VideoRows videos={liveVideos} activeId={activeId} sharp={sharp} labels={labels} onPick={onPick} />
          ) : (
            <SkeletonRows count={3} />
          )}
        </>
      )}
    </div>
  )
}

/** What plays after this video: the playlist's next, or YouTube's Up next. */
function UpNextList({
  words,
  labels,
  sharp,
  onPick,
}: {
  words: Words
  labels: { live: string; nowPlaying: string }
  sharp: boolean
  onPick: (video: YouTubeVideo) => void
}) {
  const { queue, upNext, current } = useYouTube(
    useShallow((s) => ({ queue: s.queue, upNext: s.upNext, current: s.current })),
  )
  const coming = useMemo(() => comingUp({ queue, upNext, current }), [queue, upNext, current])
  if (coming.length === 0) {
    return upNext === null && !queue ? <SkeletonRows count={4} /> : <p className="yt-note">{words.emptyUpNext}</p>
  }
  return <VideoRows videos={coming} activeId={current?.video} sharp={sharp} labels={labels} onPick={onPick} />
}

/** The videos watched here, newest first, each with how far (History, and Continue watching signed out). It alone
 * listens to how far (written down every few seconds as a video plays). */
function WatchedList({
  words,
  labels,
  sharp,
  activeId,
  onPick,
  title,
  limit,
  quiet = false,
}: {
  words: Words
  labels: { live: string; nowPlaying: string }
  sharp: boolean
  activeId: string | undefined
  onPick: (video: YouTubeVideo) => void
  title?: string
  limit?: number
  /** Nothing shown when there's nothing watched (no "nothing watched yet"). */
  quiet?: boolean
}) {
  const watched = useYouTube((s) => s.watched)
  const { videos, progress } = useMemo(() => {
    const kept = limit ? watched.slice(0, limit) : watched
    return {
      videos: kept.map((w) => w.video),
      progress: new Map(kept.map((w) => [w.video.video, watchedFraction(w.time, w.duration)])),
    }
  }, [watched, limit])
  if (videos.length === 0) return quiet ? null : <p className="yt-note">{words.emptyHistory}</p>
  return (
    <section className="yt-section">
      <div className="yt-section-head">
        <div className="yt-section-title">{title ?? words.tabHistory}</div>
        {!title && (
          <button type="button" className="yt-link-btn" onClick={clearWatched}>
            {words.clearHistory}
          </button>
        )}
      </div>
      <VideoRows
        videos={videos}
        activeId={activeId}
        progress={progress}
        sharp={sharp}
        labels={labels}
        onPick={onPick}
      />
    </section>
  )
}
