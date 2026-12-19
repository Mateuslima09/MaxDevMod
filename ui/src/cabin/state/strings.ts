import type { Sky } from '../../shared/host'
import type { ReturnKind } from '../keyboard/layouts'
import type { TurnKind } from '../maps/guidance'
import type { DestinationKind } from '../maps/places'
import type { AppId } from './apps'

/**
 * The cabin's own words, in English, Portuguese (Brazil) and Turkish for now (every one of the game's 43
 * languages later): Portuguese or Turkish when the game plays in it, English otherwise. Place names on the
 * map come from the game's own text in its language (crates/mapdata locale.rs), not from here.
 */

export type Language = 'en' | 'pt' | 'tr'

export interface Strings {
  /** The decimal separator: "9.4 km", "9,4 km". */
  decimal: string
  /** The trip pill: "15:40 arrival · 12 min · 9.4 km". */
  arrival: string
  /** Over the map without a map of the player's (a protected map mod), while the game's GPS has no route. */
  noMap: string
  minutes: (minutes: number) => string
  hours: (hours: number, minutes: string) => string
  speedLimit: (limit: number) => string
  /** Turn-by-turn. */
  now: string
  then: string
  arrive: string
  turns: Record<Exclude<TurnKind, 'roundabout'>, string>
  roundabout: (exit: number) => string
  /** Maps. */
  recentre: string
  /** The compass: turns the map north up, seen from above. */
  northUp: string
  zoomIn: string
  zoomOut: string
  /** Maps' search: its button, and the field's hint. */
  search: string
  searchPlaces: string
  close: string
  /** Destinations (Maps' search): its sections, what places are (one, and the nearby lists'), the place
   * card's buttons, and how the game answered. */
  destinations: {
    favourites: string
    headquarters: string
    yourGarage: string
    findNearby: string
    /** "Find nearby" on a route: the places offered are along it. */
    alongRoute: string
    recents: string
    kinds: Record<DestinationKind, string>
    nearby: Partial<Record<DestinationKind, string>>
    straightLine: (distance: string) => string
    /** How far along the route a place is. */
    alongTheRoute: (distance: string) => string
    /** A stop added: how much longer the route is with it (the game's distance and time). */
    stopAdds: (distance: string, time: string) => string
    /** A stop added, but the game's new route doesn't pass it. */
    notOnRoute: string
    /** The routes offered before Go (Directions), by what each is planned for; while they're found. */
    plans: Record<'fastest' | 'shortest' | 'smallRoads' | 'other', string>
    finding: string
    /** Go: the route is set, but the game takes its own way there, not the one picked. */
    ownWay: string
    go: string
    addStop: string
    endRoute: string
    back: string
    noResults: string
    loading: string
    noPlaces: string
    done: Record<'go' | 'addStop' | 'end', string>
    alreadyThere: string
    full: string
    onJob: string
    noAnswer: string
    /** The game runs as administrator: MaxDevMod can't see its route. */
    elevated: string
    unsupported: string
    failed: string
  }
  /** The keyboard: its keys (named for screen readers where they show a symbol), and a field's clear button. */
  keyboard: {
    space: string
    returnKey: Record<ReturnKind, string>
    shift: string
    capsLock: string
    delete: string
    nextKeyboard: string
    hide: string
    clear: string
    /** Whether the player's own keyboard types into the field. */
    typingWithKeyboard: string
    pausedWhileDriving: string
    selectToType: string
  }
  /** Music. */
  nowPlaying: string
  sources: string
  previous: string
  play: string
  pause: string
  next: string
  shuffle: string
  repeat: string
  notPlaying: string
  openMusicApp: string
  nothingLoaded: string
  playing: string
  /** The Dashboard's destination widget: the job's pickup or delivery, or where the route ends. */
  delivery: string
  pickup: string
  destination: string
  mapPoint: string
  arriveBy: (time: string) => string
  late: string
  /** Days of the week, short, from Monday (the game's day 0). */
  days: readonly string[]
  /** The Dashboard's weather widget: the weather, and the weather it's turning to. */
  weather: Record<Sky, string>
  weatherTurning: Record<Sky, string>
  /** The YouTube app: the search field's hint, Home's sections and chips (each a search), what a list says
   * when it's empty or YouTube didn't answer, the live badge, and the player's words. */
  youtube: {
    search: string
    continueWatching: string
    recentSearches: string
    chips: readonly { label: string; query: string }[]
    start: string
    noResults: string
    failed: string
    tryAgain: string
    live: string
    upNext: string
    nowPlaying: string
    back: string
    volume: string
    forget: string
    fill: string
    clear: string
    fullScreen: string
    signIn: string
    signOut: string
    /** A search's results: all of them, or channels only. */
    all: string
    channels: string
    subscribe: string
    subscribed: string
    /** Playlists: a search's filter, the word under one found, and its page's button. */
    playlists: string
    playlist: string
    playAll: string
    /** The player's captions and quality, and their choices for none and YouTube's own. */
    captions: string
    off: string
    quality: string
    auto: string
    /** The player's gear: its settings, and in them the speed (and its 1×), the audio track (dubbed ones),
     * YouTube's Stable volume and Voice boost. */
    settings: string
    playbackSpeed: string
    normal: string
    audioTrack: string
    stableVolume: string
    voiceBoost: string
    home: string
    subscriptions: string
    /** While Google's sign-in window is open on the PC. */
    finishOnPc: string
    /** Double-tapping a side of the player: "10 seconds". */
    seconds: (seconds: number) => string
  }
  /** The Spotify app, in Spotify's own words: while its sign-in window is open on the PC; its tabs and the
   * search pill's hint; Home's filters; what things are ("Playlist • Spotify"); the pages' words; Now
   * Playing's; and the toasts of adding to Liked Songs or Your Library. */
  spotify: {
    finishOnPc: string
    whatToPlay: string
    home: string
    library: string
    browse: string
    back: string
    filters: { all: string; music: string; podcasts: string }
    showAll: string
    browseAll: string
    recentSearches: string
    clearRecent: string
    forget: string
    noResults: (query: string) => string
    noResultsHint: string
    topResult: string
    songs: string
    artists: string
    playlists: string
    albums: string
    podcasts: string
    kinds: { playlist: string; album: string; artist: string; show: string; liked: string; song: string }
    songCount: (count: number) => string
    /** A playlist's length: "2 hr 45 min", "38 min 12 sec". */
    length: (seconds: number) => string
    recents: string
    gridView: string
    listView: string
    verified: string
    follow: string
    following: string
    monthlyListeners: (count: string) => string
    popular: string
    discography: string
    playingFrom: { playlist: string; album: string; artist: string; show: string; liked: string }
    nowPlaying: string
    queue: string
    nextFrom: (name: string) => string
    nextUp: string
    /** Now Playing's words for the song (Spotify's Lyrics): none, not timed yet, and where they're from. */
    lyrics: string
    noLyrics: string
    notSynced: string
    lyricsFrom: (provider: string) => string
    /** Now Playing's volume. */
    volume: string
    mute: string
    unmute: string
    /** Spotify didn't play what was asked for. */
    cantPlay: string
    /** Spotify didn't answer. */
    failed: string
    tryAgain: string
    next: string
    previous: string
    shuffle: string
    repeat: string
    close: string
    more: string
    download: string
    addToLiked: string
    addToLibrary: string
    added: string
    removed: string
    addedToLibrary: string
    removedFromLibrary: string
    /** Signing in (Spotify's "Log in"), up and out; the account's button. */
    logIn: string
    signUp: string
    logOut: string
    account: string
    /** Signed out, at the foot: Spotify's banner for its preview. */
    previewTitle: string
    previewText: string
    signUpFree: string
    /** The log-in prompt, by what the player tried: to play, to save, to make a playlist. */
    prompts: {
      play: { title: string; text: string }
      save: { title: string; text: string }
      playlist: { title: string; text: string }
    }
    haveAccount: string
    notNow: string
    /** Your Library, signed out: Spotify's two first steps. */
    firstPlaylist: { title: string; text: string; button: string }
    firstPodcasts: { title: string; text: string; button: string }
    /** The "E" of an explicit song. */
    explicit: string
  }
  /** The Music app (Apple Music), in Apple's own words: its tabs and search field; its pages' and sections'
   * words; what things are ("Album · Tarkan"); its buttons, Now Playing's and Up Next's; its sign-in, and the
   * toasts of favouriting and adding to the Library. */
  appleMusic: {
    tabs: { home: string; new: string; radio: string; library: string; search: string }
    searchHint: string
    browseCategories: string
    recentlySearched: string
    clear: string
    topResults: string
    songs: string
    artists: string
    albums: string
    playlists: string
    stations: string
    noResults: string
    noResultsHint: string
    seeAll: string
    recentlyPlayed: string
    recentlyAdded: string
    kinds: {
      album: string
      playlist: string
      artist: string
      station: string
      song: string
      curator: string
      folder: string
    }
    /** "11 songs, 43 minutes" */
    length: (songs: number, seconds: number) => string
    topSongs: string
    play: string
    shuffle: string
    live: string
    explicit: string
    preview: string
    upNext: string
    /** Now Playing's words for the song (Apple Music's Lyrics), none, and who wrote them. */
    lyrics: string
    noLyrics: string
    writtenBy: (names: string) => string
    /** "From Blue Hour" (Up Next, the songs to come from where it plays). */
    from: (name: string) => string
    favorite: string
    favorited: string
    unfavorited: string
    addToLibrary: string
    added: string
    signIn: string
    signOut: string
    /** The account's button (its picture). */
    account: string
    /** A Library list's controls: the filter and More, their choices, and its search field's hint. */
    filter: string
    more: string
    all: { playlists: string; albums: string; songs: string }
    favorites: string
    grid: string
    list: string
    find: string
    /** The playlists' sorts (the other lists' are Apple Music's own words). */
    sorts: { name: string; '-dateAdded': string; '-lastPlayed': string; '-updated': string; type: string }
    /** While Apple Music's sign-in window is open on the PC. */
    finishOnPc: string
    /** Home, signed out. */
    homePitch: { title: string; text: string }
    /** The Library, signed out. */
    libraryPitch: { title: string; text: string }
    /** The sign-in prompt, and why. */
    promptTitle: string
    promptFor: { library: string; favorite: string }
    notNow: string
    /** The banner while songs play as their previews. */
    previewBanner: { title: string; text: string }
    empty: string
    cantPlay: string
    failed: string
    tryAgain: string
    back: string
    close: string
    nowPlaying: string
    next: string
    previous: string
    repeat: string
    volume: string
    mute: string
    unmute: string
  }
  /** YouTube Music: MaxDevMod's own app, in the look of YouTube Music's tablet app. */
  youtubeMusic: {
    tabs: { home: string; explore: string; library: string; search: string }
    searchHint: string
    remove: string
    more: string
    play: string
    shuffle: string
    radio: string
    save: string
    saved: string
    removed: string
    inLibrary: string
    like: string
    dislike: string
    /** The Song/Video switch. */
    song: string
    video: string
    upNext: string
    lyrics: string
    related: string
    playingFrom: string
    noLyrics: string
    shelves: {
      playlists: string
      songs: string
      albums: string
      artists: string
      subscriptions: string
      history: string
    }
    topResult: string
    /** "1.2M subscribers" */
    subscribers: (count: string) => string
    signIn: string
    signOut: string
    account: string
    /** While Google's sign-in window is open on the PC. */
    finishOnPc: string
    /** The Library, signed out. */
    libraryPitch: { title: string; text: string }
    /** The sign-in prompt, and why. */
    promptTitle: string
    promptFor: { library: string; like: string; save: string }
    notNow: string
    empty: string
    noResults: string
    cantPlay: string
    failed: string
    tryAgain: string
    back: string
    close: string
    nowPlaying: string
    pause: string
    next: string
    previous: string
    repeat: string
    /** An ad playing (YouTube Music's own, if one ever comes through). */
    ad: string
    /** A song's ⋮ and its choices, and what's said as they're made. */
    moreActions: string
    startRadio: string
    playNext: string
    addToQueue: string
    goToAlbum: string
    goToArtist: string
    willPlayNext: string
    addedToQueue: string
    volume: string
  }
  /** The Weather app: where the truck is, the game's next change of weather and the roads. */
  weatherApp: {
    myLocation: string
    nextChange: string
    /** "In about 1:42 hrs" */
    inAbout: (time: string) => string
    roads: string
    roadStates: { dry: string; damp: string; wet: string }
    roadTrends: { drying: string; gettingWet: string }
    /** No game, or one whose weather MaxDevMod can't read. */
    unavailable: string
  }
  /** The Settings app: its pages, rows and the words under them. */
  /** The reversing camera (cabin/reversing), and its page in Settings. */
  reversing: {
    /** The camera's own name, over its picture and in Settings. */
    title: string
    /** Under the picture, as on a real one. */
    checkSurroundings: string
    /** The nearest thing the sensors see, metres. */
    distance: (metres: string) => string
    /** Right up against it. */
    stop: string
    /** On the trailer, or the truck alone. */
    onTrailer: string
    onTruck: string
    /** The sensors' sound: off, and on again (the button over the picture). */
    mute: string
    unmute: string
    /** Settings. */
    showCamera: string
    showCameraNote: string
    beeps: string
    beepVolume: string
    guides: string
    /** The game's virtual mirrors on all the time in the cab (owner 2026-12-19), and what it costs. */
    mirrorsAlways: string
    mirrorsAlwaysNote: string
    /** Moving the camera by hand, on its screen (owner 2026-11-20), kept for this truck or trailer. */
    adjust: string
    adjustBack: string
    adjustForward: string
    adjustUp: string
    adjustDown: string
    adjustLeft: string
    adjustRight: string
    adjustRollLeft: string
    adjustRollRight: string
    adjustReset: string
    adjustDone: string
    adjustNote: string
    /** A bitrem or rodotrem: the camera over the cab, without sensors (owner 2026-12-06). */
    cargoTitle: string
    cargoNote: string
    /** The sensors moved by hand (owner 2026-12-06: on some trailers they always saw something). */
    adjustSensors: string
    sensorsNote: string
  }
  settings: {
    appearance: string
    light: string
    dark: string
    automatic: string
    automaticFooter: string
    /** Screen brightness slider in Settings › Appearance (owner 2026-11-22). */
    brightness: string
    /** The truck's information bar beside MaxDevMod (the DAF's, the Scania Smart Dash's), and what it is. */
    vehicleBar: string
    vehicleBarFooter: string
    textSize: string
    /** Text Size's own text, shown at the size chosen (iOS's). */
    textSizeAbout: string
    /** Adjust Screen (state/screenFit.ts): the player's own fit of MaxDevMod on this vehicle's screen. */
    screenFit: string
    screenFitFooter: string
    screenFitNone: string
    edges: string
    edgeTop: string
    edgeBottom: string
    edgeLeft: string
    edgeRight: string
    proportion: string
    proportionFooter: string
    fitSize: string
    resolution: {
      title: string
      footer: string
      high: string
      ultra: string
      standard: string
      gameDefault: string
    }
    keepScreenOn: string
    keepScreenOnFooter: string
    fitPresets: {
      title: string
      footer: string
      auto: string
      widescreen: string
      sixteenTen: string
      classic: string
      ultrawide: string
      bandCenter: string
    }
    restoreFit: string
    wallpaper: string
    dashboard: string
    widgets: string
    gameMap: string
    gameMapFooter: string
    showAlbumArt: string
    /** Sound, and in it the Equalizer: the speakers as tuned (Recommended) or the player's own tone (Custom), what
     * it does, its three bands under the graph, and the curve set back. */
    sound: string
    equalizer: string
    recommended: string
    custom: string
    equalizerFooter: string
    low: string
    mid: string
    high: string
    resetEqualizer: string
    /** Placing the truck's speakers in the cab itself (crates/plugin speaker_place.rs): to start, to finish, and
     * what it does. */
    placeSpeakers: string
    finishPlacing: string
    placeSpeakersFooter: string
    back: string
    /** The list's own layout (MaxDevMod's look): its sections' names, and under each item what it holds. */
    hub: {
      look: string
      media: string
      vehicle: string
      screen: string
      appearanceHint: string
      wallpaperHint: string
      dashboardHint: string
      nowPlayingHint: string
      soundHint: string
      reversingHint: string
      screenFitHint: string
    }
  }
  /** Apps. */
  apps: Record<AppId, string>
  notBuiltYet: string
}

const ENGLISH_ORDINALS = ['first', 'second', 'third', 'fourth', 'fifth', 'sixth', 'seventh', 'eighth']

export const STRINGS: Record<Language, Strings> = {
  en: {
    decimal: '.',
    arrival: 'arrival',
    noMap: 'No map for this profile: set the destination on the game’s map (M)',
    minutes: (minutes) => `${minutes} min`,
    hours: (hours, minutes) => `${hours}:${minutes} hrs`,
    speedLimit: (limit) => `Speed limit ${limit}`,
    now: 'Now',
    then: 'Then',
    arrive: 'Arrive at destination',
    turns: {
      'slight-left': 'Bear left',
      left: 'Turn left',
      'sharp-left': 'Turn sharp left',
      'slight-right': 'Bear right',
      right: 'Turn right',
      'sharp-right': 'Turn sharp right',
      'u-turn': 'Make a U-turn',
      'keep-left': 'Keep left',
      'keep-right': 'Keep right',
      'exit-left': 'Take the exit on the left',
      'exit-right': 'Take the exit on the right',
    },
    roundabout: (exit) => `At the roundabout, take the ${ENGLISH_ORDINALS[exit - 1] ?? `${exit}th`} exit`,
    recentre: 'Recentre',
    northUp: 'North up',
    zoomIn: 'Zoom in',
    zoomOut: 'Zoom out',
    search: 'Search',
    searchPlaces: 'Search places and cities',
    close: 'Close',
    destinations: {
      favourites: 'Favourites',
      headquarters: 'Headquarters',
      yourGarage: 'Your garage',
      findNearby: 'Find nearby',
      alongRoute: 'Along the route',
      recents: 'Recents',
      kinds: {
        fuel: 'Fuel',
        service: 'Service',
        garage: 'Garage',
        dealer: 'Truck dealer',
        company: 'Company',
        parking: 'Rest area',
        hotel: 'Hotel',
        recruitment: 'Recruitment agency',
        weigh: 'Weigh station',
        ferry: 'Ferry',
        train: 'Train',
        city: 'City',
      },
      nearby: {
        fuel: 'Fuel',
        parking: 'Rest areas',
        service: 'Service',
        hotel: 'Hotels',
        company: 'Companies',
        dealer: 'Dealers',
        ferry: 'Ferries',
        city: 'Cities',
      },
      straightLine: (distance) => `${distance} away`,
      alongTheRoute: (distance) => `${distance} along the route`,
      stopAdds: (distance, time) => `Stop added · adds ${distance} and ${time}`,
      notOnRoute: 'Stop added, but the game’s route doesn’t pass it',
      plans: { fastest: 'Fastest', shortest: 'Shortest', smallRoads: 'Small roads', other: 'Another way' },
      finding: 'Finding routes',
      ownWay: 'Route set: the game takes its own way there',
      go: 'Go',
      addStop: 'Add stop',
      endRoute: 'End route',
      back: 'Back',
      noResults: 'No results',
      loading: 'Loading places',
      noPlaces: 'No places on this map yet',
      done: { go: 'Route set', addStop: 'Stop added', end: 'Route ended' },
      alreadyThere: 'Already a stop on the route',
      full: 'The route has 10 stops, the most the game allows',
      onJob: 'On a job, the destination is the job’s',
      noAnswer: 'The game didn’t answer',
      elevated: 'The game is running as administrator, so MaxDevMod can’t see its route. Start it normally',
      unsupported: 'This version of the game isn’t supported yet',
      failed: 'The game couldn’t route there',
    },
    keyboard: {
      space: 'space',
      returnKey: { search: 'Search', go: 'Go', done: 'Done' },
      shift: 'Shift',
      capsLock: 'Caps lock',
      delete: 'Delete',
      nextKeyboard: 'Next keyboard',
      hide: 'Hide keyboard',
      clear: 'Clear text',
      typingWithKeyboard: 'Typing with your keyboard',
      pausedWhileDriving: 'Keyboard paused while driving',
      selectToType: 'Select the field to type with your keyboard',
    },
    nowPlaying: 'Now Playing',
    sources: 'Sources',
    previous: 'Previous',
    play: 'Play',
    pause: 'Pause',
    next: 'Next',
    shuffle: 'Shuffle',
    repeat: 'Repeat',
    notPlaying: 'Not Playing',
    openMusicApp: 'Open Apple Music, Spotify or YouTube Music on your PC.',
    nothingLoaded: 'Nothing loaded',
    playing: 'Playing',
    delivery: 'Delivery',
    pickup: 'Pickup',
    destination: 'Destination',
    mapPoint: 'Map point',
    arriveBy: (time) => `Arrive by ${time}`,
    late: 'Late',
    days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'],
    weather: { clear: 'Clear', rain: 'Rain' },
    weatherTurning: { clear: 'Clearing up', rain: 'Rain starting' },
    youtube: {
      search: 'Search YouTube',
      continueWatching: 'Continue watching',
      recentSearches: 'Recent searches',
      chips: [
        { label: 'Trucking', query: 'trucking' },
        { label: 'Music', query: 'music' },
        { label: 'Podcasts', query: 'podcast' },
        { label: 'Gaming', query: 'gaming' },
        { label: 'Live', query: 'live' },
      ],
      start: 'What would you like to watch? Search, or pick one above.',
      noResults: 'No results',
      failed: "YouTube didn't answer.",
      tryAgain: 'Try again',
      live: 'LIVE',
      upNext: 'Up next',
      nowPlaying: 'Now playing',
      back: 'Back',
      volume: 'Volume',
      forget: 'Remove',
      fill: 'Put in the box',
      clear: 'Clear',
      fullScreen: 'Full screen',
      signIn: 'Sign in',
      signOut: 'Sign out',
      all: 'All',
      channels: 'Channels',
      subscribe: 'Subscribe',
      subscribed: 'Subscribed',
      playlists: 'Playlists',
      playlist: 'Playlist',
      playAll: 'Play all',
      captions: 'Captions',
      off: 'Off',
      quality: 'Quality',
      auto: 'Auto',
      settings: 'Settings',
      playbackSpeed: 'Playback speed',
      normal: 'Normal',
      audioTrack: 'Audio track',
      stableVolume: 'Stable volume',
      voiceBoost: 'Voice boost',
      home: 'Home',
      subscriptions: 'Subscriptions',
      finishOnPc: 'Finish signing in on your PC: Google’s sign-in is open in a window on your desktop.',
      seconds: (seconds) => `${seconds} seconds`,
    },
    spotify: {
      finishOnPc: 'Finish signing in on your PC: Spotify’s sign-in is open in a window on your desktop.',
      whatToPlay: 'What do you want to play?',
      home: 'Home',
      library: 'Your Library',
      browse: 'Browse',
      back: 'Back',
      filters: { all: 'All', music: 'Music', podcasts: 'Podcasts' },
      showAll: 'Show all',
      browseAll: 'Browse all',
      recentSearches: 'Recent searches',
      clearRecent: 'Clear recent searches',
      forget: 'Remove',
      noResults: (query) => `No results found for “${query}”`,
      noResultsHint: 'Check the spelling, or try fewer or different words.',
      topResult: 'Top result',
      songs: 'Songs',
      artists: 'Artists',
      playlists: 'Playlists',
      albums: 'Albums',
      podcasts: 'Podcasts & Shows',
      kinds: {
        playlist: 'Playlist',
        album: 'Album',
        artist: 'Artist',
        show: 'Podcast',
        liked: 'Playlist',
        song: 'Song',
      },
      songCount: (count) => (count === 1 ? '1 song' : `${count} songs`),
      length: (seconds) => {
        const hours = Math.floor(seconds / 3600)
        const minutes = Math.floor((seconds % 3600) / 60)
        return hours > 0 ? `${hours} hr ${minutes} min` : `${minutes} min ${Math.floor(seconds % 60)} sec`
      },
      recents: 'Recents',
      gridView: 'Grid view',
      listView: 'List view',
      verified: 'Verified Artist',
      follow: 'Follow',
      following: 'Following',
      monthlyListeners: (count) => `${count} monthly listeners`,
      popular: 'Popular',
      discography: 'Discography',
      playingFrom: {
        playlist: 'Playing from playlist',
        album: 'Playing from album',
        artist: 'Playing from artist',
        show: 'Playing from podcast',
        liked: 'Playing from your library',
      },
      nowPlaying: 'Now playing',
      queue: 'Queue',
      nextFrom: (name) => `Next from: ${name}`,
      nextUp: 'Next up',
      lyrics: 'Lyrics',
      noLyrics: 'Looks like we don’t have the lyrics for this song.',
      notSynced: 'These lyrics aren’t synced to the song yet.',
      lyricsFrom: (provider) => `Lyrics provided by ${provider}`,
      volume: 'Volume',
      mute: 'Mute',
      unmute: 'Unmute',
      cantPlay: 'Spotify can’t play this right now.',
      failed: 'Something went wrong',
      tryAgain: 'Try again',
      next: 'Next',
      previous: 'Previous',
      shuffle: 'Shuffle',
      repeat: 'Repeat',
      close: 'Close',
      more: 'More options',
      download: 'Download',
      addToLiked: 'Add to Liked Songs',
      addToLibrary: 'Add to Your Library',
      added: 'Added to Liked Songs.',
      removed: 'Removed from Liked Songs.',
      addedToLibrary: 'Added to Your Library.',
      removedFromLibrary: 'Removed from Your Library.',
      logIn: 'Log in',
      signUp: 'Sign up',
      logOut: 'Log out',
      account: 'Account',
      previewTitle: 'Preview of Spotify',
      previewText: 'Sign up to get unlimited songs and podcasts with occasional ads. No credit card needed.',
      signUpFree: 'Sign up free',
      prompts: {
        play: { title: 'Start listening with a free Spotify account', text: '' },
        save: { title: 'Save to Your Library', text: 'Log in to save songs, albums, playlists and artists.' },
        playlist: { title: 'Create a playlist', text: 'Log in to create and share playlists.' },
      },
      haveAccount: 'Already have an account?',
      notNow: 'Not now',
      firstPlaylist: {
        title: 'Create your first playlist',
        text: 'It’s easy, we’ll help you',
        button: 'Create playlist',
      },
      firstPodcasts: {
        title: 'Let’s find some podcasts to follow',
        text: 'We’ll keep you updated on new episodes',
        button: 'Browse podcasts',
      },
      explicit: 'E',
    },
    appleMusic: {
      tabs: { home: 'Home', new: 'New', radio: 'Radio', library: 'Library', search: 'Search' },
      searchHint: 'Artists, Songs, Albums and More',
      browseCategories: 'Browse Categories',
      recentlySearched: 'Recently Searched',
      clear: 'Clear',
      topResults: 'Top Results',
      songs: 'Songs',
      artists: 'Artists',
      albums: 'Albums',
      playlists: 'Playlists',
      stations: 'Stations',
      noResults: 'No Results',
      noResultsHint: 'Try a new search.',
      seeAll: 'See All',
      recentlyPlayed: 'Recently Played',
      recentlyAdded: 'Recently Added',
      kinds: {
        album: 'Album',
        playlist: 'Playlist',
        artist: 'Artist',
        station: 'Station',
        song: 'Song',
        curator: 'Category',
        folder: 'Folder',
      },
      length: (songs, seconds) => {
        const minutes = Math.round(seconds / 60)
        const count = songs === 1 ? '1 song' : `${songs} songs`
        if (minutes < 60) return `${count}, ${minutes === 1 ? '1 minute' : `${minutes} minutes`}`
        const hours = Math.floor(minutes / 60)
        const rest = minutes % 60
        return `${count}, ${hours === 1 ? '1 hour' : `${hours} hours`}${rest ? ` ${rest} minutes` : ''}`
      },
      topSongs: 'Top Songs',
      play: 'Play',
      shuffle: 'Shuffle',
      live: 'LIVE',
      explicit: 'Explicit',
      preview: 'Preview',
      upNext: 'Up Next',
      lyrics: 'Lyrics',
      noLyrics: 'Lyrics aren’t available for this song.',
      writtenBy: (names) => `Written By: ${names}`,
      from: (name) => `From ${name}`,
      favorite: 'Favourite',
      favorited: 'Added to Favourites',
      unfavorited: 'Removed from Favourites',
      addToLibrary: 'Add to Library',
      added: 'Added to Library',
      signIn: 'Sign In',
      signOut: 'Sign Out',
      account: 'Account',
      filter: 'Filter',
      more: 'More',
      all: { playlists: 'All Playlists', albums: 'All Albums', songs: 'All Songs' },
      favorites: 'Favourites',
      grid: 'Grid',
      list: 'List',
      find: 'Search',
      sorts: {
        name: 'Title',
        '-dateAdded': 'Date Added',
        '-lastPlayed': 'Last Played Date',
        '-updated': 'Updated Date',
        type: 'Playlist Type',
      },
      finishOnPc: 'Finish signing in on your PC: Apple Music’s sign-in is open in a window on your desktop.',
      homePitch: {
        title: 'Get more from Apple Music',
        text: 'Sign in for picks made for you, what you played lately and your Library.',
      },
      libraryPitch: { title: 'Your Library', text: 'Sign in to see the music you’ve added.' },
      promptTitle: 'Sign in to Apple Music',
      promptFor: {
        library: 'Sign in to add music to your Library.',
        favorite: 'Sign in to favourite songs.',
      },
      notNow: 'Not Now',
      previewBanner: { title: 'Listen to full songs', text: 'Sign in to play every song in full, not its preview.' },
      empty: 'Nothing here yet.',
      cantPlay: 'Apple Music can’t play this right now.',
      failed: 'Couldn’t load this.',
      tryAgain: 'Try Again',
      back: 'Back',
      close: 'Close',
      nowPlaying: 'Now Playing',
      next: 'Next',
      previous: 'Previous',
      repeat: 'Repeat',
      volume: 'Volume',
      mute: 'Mute',
      unmute: 'Unmute',
    },
    youtubeMusic: {
      tabs: { home: 'Home', explore: 'Explore', library: 'Library', search: 'Search' },
      searchHint: 'Search songs, artists, podcasts',
      remove: 'Remove',
      more: 'More',
      play: 'Play',
      shuffle: 'Shuffle',
      radio: 'Radio',
      save: 'Save to library',
      saved: 'Saved to library',
      removed: 'Removed from library',
      inLibrary: 'Saved',
      like: 'Like',
      dislike: 'Dislike',
      song: 'Song',
      video: 'Video',
      upNext: 'Up next',
      lyrics: 'Lyrics',
      related: 'Related',
      playingFrom: 'Playing from',
      noLyrics: 'Lyrics aren’t available for this song.',
      shelves: {
        playlists: 'Playlists',
        songs: 'Songs',
        albums: 'Albums',
        artists: 'Artists',
        subscriptions: 'Subscriptions',
        history: 'History',
      },
      topResult: 'Top result',
      subscribers: (count) => `${count} subscribers`,
      signIn: 'Sign in',
      signOut: 'Sign out',
      account: 'Account',
      finishOnPc: 'Finish signing in on your PC.',
      libraryPitch: {
        title: 'Enjoy your favourite music',
        text: 'Sign in to see your playlists, liked songs and albums. Your YouTube sign-in works here too.',
      },
      promptTitle: 'Sign in to YouTube Music',
      promptFor: {
        library: 'Your playlists, songs and albums are in your library.',
        like: 'Songs you like go to your Liked music.',
        save: 'Albums and playlists you save go to your library.',
      },
      notNow: 'Not now',
      empty: 'Nothing here yet.',
      noResults: 'No results',
      cantPlay: 'YouTube Music can’t play this right now.',
      failed: 'Couldn’t load this.',
      tryAgain: 'Try again',
      back: 'Back',
      close: 'Close',
      nowPlaying: 'Now playing',
      pause: 'Pause',
      next: 'Next',
      previous: 'Previous',
      repeat: 'Repeat',
      ad: 'Ad',
      moreActions: 'More actions',
      startRadio: 'Start radio',
      playNext: 'Play next',
      addToQueue: 'Add to queue',
      goToAlbum: 'Go to album',
      goToArtist: 'Go to artist',
      willPlayNext: 'Song will play next',
      addedToQueue: 'Song added to queue',
      volume: 'Volume',
    },
    weatherApp: {
      myLocation: 'My Location',
      nextChange: 'Next change',
      inAbout: (time) => `In about ${time}`,
      roads: 'Roads',
      roadStates: { dry: 'Dry', damp: 'Damp', wet: 'Wet' },
      roadTrends: { drying: 'Drying', gettingWet: 'Getting wetter' },
      unavailable: 'The weather shows while the game runs.',
    },
    reversing: {
      title: 'Reversing Camera',
      checkSurroundings: 'Check your surroundings',
      distance: (metres) => `${metres} m`,
      stop: 'STOP',
      onTrailer: 'Trailer',
      onTruck: 'Truck',
      mute: 'Mute the sensors',
      unmute: 'Sensors’ sound on',
      showCamera: 'Show When Reversing',
      showCameraNote:
        'The camera’s picture is drawn from your game’s map: its roads and buildings. The sensors hear the buildings and other players’ trucks.',
      beeps: 'Sensors’ Beeps',
      beepVolume: 'Beep Volume',
      guides: 'Guide Lines',
      mirrorsAlways: 'Virtual Mirrors All the Time',
      mirrorsAlwaysNote:
        'Off (recommended): the game’s virtual mirrors come on only while reversing, for the camera. On: they stay on all the time in the cab, the chosen one on the screen, and LOWER YOUR FPS: the graphics card draws every mirror on every frame, even the hidden ones.',
      adjust: 'Adjust the camera',
      adjustBack: 'Further back',
      adjustForward: 'Further forward',
      adjustUp: 'Higher',
      adjustDown: 'Lower',
      adjustLeft: 'Left',
      adjustRight: 'Right',
      adjustRollLeft: 'Tilt left',
      adjustRollRight: 'Tilt right',
      adjustReset: 'Default',
      adjustDone: 'Done',
      adjustNote: 'Kept for this truck or trailer.',
      cargoTitle: 'Load Camera',
      cargoNote: 'B-double / road train: no sensors',
      adjustSensors: 'Sensors',
      sensorsNote: 'Move them if they always see something.',
    },
    settings: {
      appearance: 'Appearance',
      light: 'Light',
      dark: 'Dark',
      automatic: 'Automatic',
      automaticFooter: 'Dark at night and whenever the headlights are on, the way the truck’s light sensor does it.',
      brightness: 'Brightness',
      vehicleBar: 'Vehicle Bar',
      vehicleBarFooter: 'The truck’s information bar beside MaxDevMod. Turned off, MaxDevMod fills the whole screen.',
      textSize: 'Text Size',
      textSizeAbout: 'MaxDevMod’s apps will adjust to your preferred reading size below.',
      screenFit: 'Adjust Screen',
      screenFitFooter: 'For this vehicle only. The screen changes as you adjust it.',
      screenFitNone: 'Get in a vehicle with MaxDevMod on its screen to adjust it.',
      edges: 'Edges',
      edgeTop: 'Top',
      edgeBottom: 'Bottom',
      edgeLeft: 'Left',
      edgeRight: 'Right',
      proportion: 'Proportion',
      proportionFooter: 'Narrower if the picture looks stretched, wider if it looks squeezed.',
      fitSize: 'Size',
      resolution: {
        title: 'Screen Resolution (Live)',
        footer:
          'Recommended: Game Default (Original) for best stability. High/Ultra sharpen small screens, but may cause dashboard flickering on some trucks/mods.',
        high: 'High · HD (1280×720)',
        ultra: 'Ultra · Max Sharpness (1280×720+)',
        standard: 'Standard · Balanced (640×360)',
        gameDefault: 'Game Default (Original · Recommended)',
      },
      keepScreenOn: 'Keep Screen On (Truck Off)',
      keepScreenOnFooter:
        'Allows the multimedia screen to stay powered on and interactive even when the truck is turned off.',
      fitPresets: {
        title: 'Screen Format (Quick Presets)',
        footer:
          'Pick a preset for modded trucks or fine-tune each edge (negative expands outward, positive crops inward).',
        auto: 'Automatic (Detected)',
        widescreen: 'Widescreen 16:9',
        sixteenTen: 'Medium 16:10',
        classic: 'Classic 4:3',
        ultrawide: 'Ultrawide 21:9',
        bandCenter: 'Mod Square Band (Center)',
      },
      restoreFit: 'Restore Default',
      wallpaper: 'Wallpaper',
      dashboard: 'Dashboard',
      widgets: 'Widgets',
      gameMap: 'Original Game Map',
      gameMapFooter: 'Show the truck’s original GPS map in the Dashboard instead of MaxDevMod’s map.',
      showAlbumArt: 'Show Album Art',
      sound: 'Sound',
      equalizer: 'Equalizer',
      recommended: 'Recommended',
      custom: 'Custom',
      equalizerFooter:
        'MaxDevMod plays your music through each truck’s own speakers, tuned for its cab. If you prefer a different sound, you can customise how every music app sounds, in every truck.',
      low: 'Low',
      mid: 'Mid',
      high: 'High',
      resetEqualizer: 'Reset',
      placeSpeakers: 'Position speakers in the cab',
      finishPlacing: 'Finish positioning',
      placeSpeakersFooter:
        'Put the speakers where you want in this truck: blue dots the bass, green the mids, red the tweeters. Look where you want one and press 1, 2 or 3; click to pick one up or drop it, the wheel for its distance or its volume; Enter when you’re done.',
      back: 'Back',
      hub: {
        look: 'Look',
        media: 'Media',
        vehicle: 'Vehicle',
        screen: 'Screen',
        appearanceHint: 'Theme, brightness and text',
        wallpaperHint: "The screen's background",
        dashboardHint: 'Widgets and map',
        nowPlayingHint: 'Album art',
        soundHint: 'Equalizer',
        reversingHint: 'Beeps and guide lines',
        screenFitHint: 'Edges, shape and resolution',
      },
    },
    apps: {
      maps: 'Maps',
      music: 'Music',
      spotify: 'Spotify',
      youtube: 'YouTube',
      youtubeMusic: 'YouTube Music',
      podcasts: 'Podcasts',
      phone: 'Phone',
      messages: 'Messages',
      weather: 'Weather',
      settings: 'Settings',
    },
    notBuiltYet: 'Not built yet',
  },
  pt: {
    decimal: ',',
    arrival: 'chegada',
    noMap: 'Sem mapa deste perfil: marque o destino no mapa do jogo (M)',
    minutes: (minutes) => `${minutes} min`,
    hours: (hours, minutes) => `${hours}h${minutes}`,
    speedLimit: (limit) => `Limite de velocidade ${limit}`,
    now: 'Agora',
    then: 'Depois',
    arrive: 'Chegue ao destino',
    turns: {
      'slight-left': 'Mantenha-se à esquerda',
      left: 'Vire à esquerda',
      'sharp-left': 'Vire acentuadamente à esquerda',
      'slight-right': 'Mantenha-se à direita',
      right: 'Vire à direita',
      'sharp-right': 'Vire acentuadamente à direita',
      'u-turn': 'Faça o retorno',
      'keep-left': 'Siga pela esquerda',
      'keep-right': 'Siga pela direita',
      'exit-left': 'Pegue a saída à esquerda',
      'exit-right': 'Pegue a saída à direita',
    },
    roundabout: (exit) => `Na rotatória, pegue a ${exit}ª saída`,
    recentre: 'Centralizar',
    northUp: 'Norte para cima',
    zoomIn: 'Aproximar',
    zoomOut: 'Afastar',
    search: 'Buscar',
    searchPlaces: 'Buscar lugares e cidades',
    close: 'Fechar',
    destinations: {
      favourites: 'Favoritos',
      headquarters: 'Sede',
      yourGarage: 'Sua garagem',
      findNearby: 'Buscar por perto',
      alongRoute: 'Ao longo da rota',
      recents: 'Recentes',
      kinds: {
        fuel: 'Posto de combustível',
        service: 'Oficina',
        garage: 'Garagem',
        dealer: 'Concessionária',
        company: 'Empresa',
        parking: 'Área de descanso',
        hotel: 'Hotel',
        recruitment: 'Agência de recrutamento',
        weigh: 'Balança',
        ferry: 'Balsa',
        train: 'Trem',
        city: 'Cidade',
      },
      nearby: {
        fuel: 'Postos',
        parking: 'Áreas de descanso',
        service: 'Oficinas',
        hotel: 'Hotéis',
        company: 'Empresas',
        dealer: 'Concessionárias',
        ferry: 'Balsas',
        city: 'Cidades',
      },
      straightLine: (distance) => `a ${distance}`,
      alongTheRoute: (distance) => `${distance} pela rota`,
      stopAdds: (distance, time) => `Parada adicionada · mais ${distance} e ${time}`,
      notOnRoute: 'Parada adicionada, mas a rota do jogo não passa por ela',
      plans: { fastest: 'Mais rápida', shortest: 'Mais curta', smallRoads: 'Estradas menores', other: 'Outro caminho' },
      finding: 'Buscando rotas',
      ownWay: 'Rota definida: o jogo escolhe o próprio caminho',
      go: 'Ir',
      addStop: 'Adicionar parada',
      endRoute: 'Encerrar rota',
      back: 'Voltar',
      noResults: 'Nenhum resultado',
      loading: 'Carregando lugares',
      noPlaces: 'Ainda não há lugares neste mapa',
      done: { go: 'Rota definida', addStop: 'Parada adicionada', end: 'Rota encerrada' },
      alreadyThere: 'Já é uma parada da rota',
      full: 'A rota já tem 10 paradas, o máximo que o jogo permite',
      onJob: 'Durante uma entrega, o destino é o da carga',
      noAnswer: 'O jogo não respondeu',
      elevated: 'O jogo está rodando como administrador, então o MaxDevMod não vê a rota. Abra o jogo normalmente',
      unsupported: 'Esta versão do jogo ainda não é suportada',
      failed: 'O jogo não conseguiu traçar rota até lá',
    },
    keyboard: {
      space: 'espaço',
      returnKey: { search: 'Buscar', go: 'Ir', done: 'OK' },
      shift: 'Shift',
      capsLock: 'Caps lock',
      delete: 'Apagar',
      nextKeyboard: 'Próximo teclado',
      hide: 'Ocultar teclado',
      clear: 'Limpar texto',
      typingWithKeyboard: 'Digitando pelo seu teclado',
      pausedWhileDriving: 'Teclado pausado enquanto dirige',
      selectToType: 'Selecione o campo para digitar pelo seu teclado',
    },
    nowPlaying: 'Tocando agora',
    sources: 'Fontes',
    previous: 'Anterior',
    play: 'Tocar',
    pause: 'Pausar',
    next: 'Próxima',
    shuffle: 'Aleatório',
    repeat: 'Repetir',
    notPlaying: 'Nada tocando',
    openMusicApp: 'Abra o Apple Music, Spotify ou YouTube Music no seu PC.',
    nothingLoaded: 'Nada carregado',
    playing: 'Tocando',
    delivery: 'Entrega',
    pickup: 'Coleta',
    destination: 'Destino',
    mapPoint: 'Ponto no mapa',
    arriveBy: (time) => `Chegar até ${time}`,
    late: 'Atrasado',
    days: ['Seg', 'Ter', 'Qua', 'Qui', 'Sex', 'Sáb', 'Dom'],
    weather: { clear: 'Céu limpo', rain: 'Chuva' },
    weatherTurning: { clear: 'Abrindo o tempo', rain: 'Começando a chover' },
    youtube: {
      search: 'Pesquisar no YouTube',
      continueWatching: 'Continuar assistindo',
      recentSearches: 'Pesquisas recentes',
      chips: [
        { label: 'Caminhões', query: 'caminhão' },
        { label: 'Música', query: 'música' },
        { label: 'Podcasts', query: 'podcast' },
        { label: 'Jogos', query: 'jogos' },
        { label: 'Ao vivo', query: 'ao vivo' },
      ],
      start: 'O que você quer assistir? Pesquise ou escolha uma opção acima.',
      noResults: 'Nenhum resultado',
      failed: 'O YouTube não respondeu.',
      tryAgain: 'Tentar novamente',
      live: 'AO VIVO',
      upNext: 'A seguir',
      nowPlaying: 'Reproduzindo',
      back: 'Voltar',
      volume: 'Volume',
      forget: 'Remover',
      fill: 'Colocar na caixa',
      clear: 'Limpar',
      fullScreen: 'Tela cheia',
      signIn: 'Fazer login',
      signOut: 'Sair',
      all: 'Tudo',
      channels: 'Canais',
      subscribe: 'Inscrever-se',
      subscribed: 'Inscrito',
      playlists: 'Playlists',
      playlist: 'Playlist',
      playAll: 'Reproduzir tudo',
      captions: 'Legendas',
      off: 'Desativadas',
      quality: 'Qualidade',
      auto: 'Automática',
      settings: 'Configurações',
      playbackSpeed: 'Velocidade',
      normal: 'Normal',
      audioTrack: 'Faixa de áudio',
      stableVolume: 'Volume estável',
      voiceBoost: 'Realce de voz',
      home: 'Início',
      subscriptions: 'Inscrições',
      finishOnPc: 'Termine o login no seu PC: o login do Google está aberto numa janela na sua área de trabalho.',
      seconds: (seconds) => `${seconds} segundos`,
    },
    spotify: {
      finishOnPc: 'Termine o login no seu PC: o login do Spotify está aberto numa janela na sua área de trabalho.',
      whatToPlay: 'O que você quer ouvir?',
      home: 'Início',
      library: 'Sua Biblioteca',
      browse: 'Navegar',
      back: 'Voltar',
      filters: { all: 'Tudo', music: 'Música', podcasts: 'Podcasts' },
      showAll: 'Mostrar tudo',
      browseAll: 'Navegar por tudo',
      recentSearches: 'Pesquisas recentes',
      clearRecent: 'Limpar pesquisas recentes',
      forget: 'Remover',
      noResults: (query) => `Nenhum resultado encontrado para “${query}”`,
      noResultsHint: 'Confira a ortografia ou tente outras palavras.',
      topResult: 'Melhor resultado',
      songs: 'Músicas',
      artists: 'Artistas',
      playlists: 'Playlists',
      albums: 'Álbuns',
      podcasts: 'Podcasts e programas',
      kinds: {
        playlist: 'Playlist',
        album: 'Álbum',
        artist: 'Artista',
        show: 'Podcast',
        liked: 'Playlist',
        song: 'Música',
      },
      songCount: (count) => (count === 1 ? '1 música' : `${count} músicas`),
      length: (seconds) => {
        const hours = Math.floor(seconds / 3600)
        const minutes = Math.floor((seconds % 3600) / 60)
        return hours > 0 ? `${hours} h ${minutes} min` : `${minutes} min ${Math.floor(seconds % 60)} s`
      },
      recents: 'Recentes',
      gridView: 'Grade',
      listView: 'Lista',
      verified: 'Artista verificado',
      follow: 'Seguir',
      following: 'Seguindo',
      monthlyListeners: (count) => `${count} ouvintes mensais`,
      popular: 'Populares',
      discography: 'Discografia',
      playingFrom: {
        playlist: 'Tocando da playlist',
        album: 'Tocando do álbum',
        artist: 'Tocando do artista',
        show: 'Tocando do podcast',
        liked: 'Tocando da sua biblioteca',
      },
      nowPlaying: 'Tocando agora',
      queue: 'Fila',
      nextFrom: (name) => `A seguir de: ${name}`,
      nextUp: 'A seguir',
      lyrics: 'Letra',
      noLyrics: 'Parece que não temos a letra desta música.',
      notSynced: 'Esta letra ainda não está sincronizada com a música.',
      lyricsFrom: (provider) => `Letra fornecida por ${provider}`,
      volume: 'Volume',
      mute: 'Silenciar',
      unmute: 'Ativar som',
      cantPlay: 'O Spotify não consegue tocar isso agora.',
      failed: 'Algo deu errado',
      tryAgain: 'Tentar novamente',
      next: 'Próxima',
      previous: 'Anterior',
      shuffle: 'Aleatório',
      repeat: 'Repetir',
      close: 'Fechar',
      more: 'Mais opções',
      download: 'Baixar',
      addToLiked: 'Adicionar às Músicas Curtidas',
      addToLibrary: 'Adicionar à Sua Biblioteca',
      added: 'Adicionada às Músicas Curtidas.',
      removed: 'Removida das Músicas Curtidas.',
      addedToLibrary: 'Adicionado à Sua Biblioteca.',
      removedFromLibrary: 'Removido da Sua Biblioteca.',
      logIn: 'Entrar',
      signUp: 'Inscrever-se',
      logOut: 'Sair',
      account: 'Conta',
      previewTitle: 'Prévia do Spotify',
      previewText: 'Inscreva-se para ouvir músicas e podcasts ilimitados com alguns anúncios. Sem cartão de crédito.',
      signUpFree: 'Inscreva-se grátis',
      prompts: {
        play: { title: 'Comece a ouvir com uma conta grátis do Spotify', text: '' },
        save: { title: 'Salvar na Sua Biblioteca', text: 'Entre para salvar músicas, álbuns, playlists e artistas.' },
        playlist: { title: 'Criar uma playlist', text: 'Entre para criar e compartilhar playlists.' },
      },
      haveAccount: 'Já tem uma conta?',
      notNow: 'Agora não',
      firstPlaylist: {
        title: 'Crie sua primeira playlist',
        text: 'É fácil, vamos te ajudar',
        button: 'Criar playlist',
      },
      firstPodcasts: {
        title: 'Vamos encontrar podcasts para você seguir',
        text: 'Avisaremos sobre novos episódios',
        button: 'Explorar podcasts',
      },
      explicit: 'E',
    },
    appleMusic: {
      tabs: { home: 'Início', new: 'Novidades', radio: 'Rádio', library: 'Biblioteca', search: 'Buscar' },
      searchHint: 'Artistas, Músicas, Álbuns e Mais',
      browseCategories: 'Explorar Categorias',
      recentlySearched: 'Buscas Recentes',
      clear: 'Limpar',
      topResults: 'Principais Resultados',
      songs: 'Músicas',
      artists: 'Artistas',
      albums: 'Álbuns',
      playlists: 'Playlists',
      stations: 'Estações',
      noResults: 'Nenhum Resultado',
      noResultsHint: 'Tente uma nova busca.',
      seeAll: 'Ver Tudo',
      recentlyPlayed: 'Tocados Recentemente',
      recentlyAdded: 'Adicionados Recentemente',
      kinds: {
        album: 'Álbum',
        playlist: 'Playlist',
        artist: 'Artista',
        station: 'Estação',
        song: 'Música',
        curator: 'Categoria',
        folder: 'Pasta',
      },
      length: (songs, seconds) => {
        const minutes = Math.round(seconds / 60)
        const count = songs === 1 ? '1 música' : `${songs} músicas`
        if (minutes < 60) return `${count}, ${minutes === 1 ? '1 minuto' : `${minutes} minutos`}`
        const hours = Math.floor(minutes / 60)
        const rest = minutes % 60
        return `${count}, ${hours === 1 ? '1 hora' : `${hours} horas`}${rest ? ` ${rest} minutos` : ''}`
      },
      topSongs: 'Músicas Principais',
      play: 'Tocar',
      shuffle: 'Aleatório',
      live: 'AO VIVO',
      explicit: 'Explícito',
      preview: 'Prévia',
      upNext: 'A Seguir',
      lyrics: 'Letra',
      noLyrics: 'A letra desta música não está disponível.',
      writtenBy: (names) => `Composição: ${names}`,
      from: (name) => `De ${name}`,
      favorite: 'Favoritar',
      favorited: 'Adicionado aos Favoritos',
      unfavorited: 'Removido dos Favoritos',
      addToLibrary: 'Adicionar à Biblioteca',
      added: 'Adicionado à Biblioteca',
      signIn: 'Iniciar Sessão',
      signOut: 'Encerrar Sessão',
      account: 'Conta',
      filter: 'Filtrar',
      more: 'Mais',
      all: { playlists: 'Todas as Playlists', albums: 'Todos os Álbuns', songs: 'Todas as Músicas' },
      favorites: 'Favoritos',
      grid: 'Grade',
      list: 'Lista',
      find: 'Buscar',
      sorts: {
        name: 'Título',
        '-dateAdded': 'Data de Adição',
        '-lastPlayed': 'Última Reprodução',
        '-updated': 'Data de Atualização',
        type: 'Tipo de Playlist',
      },
      finishOnPc: 'Termine o login no seu PC: o login do Apple Music está aberto numa janela na sua área de trabalho.',
      homePitch: {
        title: 'Aproveite mais o Apple Music',
        text: 'Inicie sessão para ver sugestões para você, o que ouviu recentemente e sua Biblioteca.',
      },
      libraryPitch: { title: 'Sua Biblioteca', text: 'Inicie sessão para ver as músicas que você adicionou.' },
      promptTitle: 'Iniciar sessão no Apple Music',
      promptFor: {
        library: 'Inicie sessão para adicionar músicas à sua Biblioteca.',
        favorite: 'Inicie sessão para favoritar músicas.',
      },
      notNow: 'Agora Não',
      previewBanner: {
        title: 'Ouça músicas completas',
        text: 'Inicie sessão para tocar cada música inteira, não só a prévia.',
      },
      empty: 'Nada aqui ainda.',
      cantPlay: 'O Apple Music não consegue tocar isso agora.',
      failed: 'Não foi possível carregar.',
      tryAgain: 'Tentar Novamente',
      back: 'Voltar',
      close: 'Fechar',
      nowPlaying: 'Tocando Agora',
      next: 'Próxima',
      previous: 'Anterior',
      repeat: 'Repetir',
      volume: 'Volume',
      mute: 'Silenciar',
      unmute: 'Ativar Som',
    },
    youtubeMusic: {
      tabs: { home: 'Início', explore: 'Explorar', library: 'Biblioteca', search: 'Pesquisar' },
      searchHint: 'Pesquise músicas, artistas, podcasts',
      remove: 'Remover',
      more: 'Mais',
      play: 'Tocar',
      shuffle: 'Aleatório',
      radio: 'Rádio',
      save: 'Salvar na biblioteca',
      saved: 'Salvo na biblioteca',
      removed: 'Removido da biblioteca',
      inLibrary: 'Salvo',
      like: 'Gostei',
      dislike: 'Não gostei',
      song: 'Música',
      video: 'Vídeo',
      upNext: 'A seguir',
      lyrics: 'Letra',
      related: 'Relacionados',
      playingFrom: 'Tocando de',
      noLyrics: 'A letra desta música não está disponível.',
      shelves: {
        playlists: 'Playlists',
        songs: 'Músicas',
        albums: 'Álbuns',
        artists: 'Artistas',
        subscriptions: 'Inscrições',
        history: 'Histórico',
      },
      topResult: 'Melhor resultado',
      subscribers: (count) => `${count} inscritos`,
      signIn: 'Fazer login',
      signOut: 'Sair',
      account: 'Conta',
      finishOnPc: 'Termine o login no seu PC.',
      libraryPitch: {
        title: 'Curta suas músicas favoritas',
        text: 'Faça login para ver suas playlists, músicas curtidas e álbuns. Seu login do YouTube também vale aqui.',
      },
      promptTitle: 'Fazer login no YouTube Music',
      promptFor: {
        library: 'Suas playlists, músicas e álbuns ficam na sua biblioteca.',
        like: 'As músicas que você curte vão para Músicas curtidas.',
        save: 'Os álbuns e playlists que você salva vão para a sua biblioteca.',
      },
      notNow: 'Agora não',
      empty: 'Nada aqui ainda.',
      noResults: 'Nenhum resultado',
      cantPlay: 'O YouTube Music não consegue tocar isso agora.',
      failed: 'Não foi possível carregar.',
      tryAgain: 'Tentar novamente',
      back: 'Voltar',
      close: 'Fechar',
      nowPlaying: 'Tocando agora',
      pause: 'Pausar',
      next: 'Próxima',
      previous: 'Anterior',
      repeat: 'Repetir',
      ad: 'Anúncio',
      moreActions: 'Mais ações',
      startRadio: 'Iniciar rádio',
      playNext: 'Tocar a seguir',
      addToQueue: 'Adicionar à fila',
      goToAlbum: 'Ir para o álbum',
      goToArtist: 'Ir para o artista',
      willPlayNext: 'A música vai tocar a seguir',
      addedToQueue: 'Música adicionada à fila',
      volume: 'Volume',
    },
    weatherApp: {
      myLocation: 'Minha Localização',
      nextChange: 'Próxima mudança',
      inAbout: (time) => `Em cerca de ${time}`,
      roads: 'Estradas',
      roadStates: { dry: 'Seca', damp: 'Úmida', wet: 'Molhada' },
      roadTrends: { drying: 'Secando', gettingWet: 'Ficando mais molhada' },
      unavailable: 'O clima aparece enquanto o jogo está aberto.',
    },
    reversing: {
      title: 'Câmera de Ré',
      checkSurroundings: 'Verifique os arredores',
      distance: (metres) => `${metres} m`,
      stop: 'PARE',
      onTrailer: 'Carreta',
      onTruck: 'Caminhão',
      mute: 'Silenciar os sensores',
      unmute: 'Som dos sensores',
      showCamera: 'Mostrar ao Engatar a Ré',
      showCameraNote:
        'A imagem da câmera é desenhada a partir do mapa do seu jogo: as ruas e os prédios. Os sensores percebem os prédios e os caminhões de outros jogadores.',
      beeps: 'Bipe dos Sensores',
      beepVolume: 'Volume do Bipe',
      guides: 'Linhas Guia',
      mirrorsAlways: 'Espelhos Virtuais o Tempo Todo',
      mirrorsAlwaysNote:
        'Desligado (recomendado): os espelhos virtuais do jogo só ligam na ré, para a câmera. Ligado: eles ficam ligados o tempo todo na cabine, com o escolhido na tela, e DERRUBAM O SEU FPS: a placa de vídeo desenha todos os espelhos em todo quadro, até os escondidos.',
      adjust: 'Ajustar a câmera',
      adjustBack: 'Mais para trás',
      adjustForward: 'Mais para frente',
      adjustUp: 'Subir',
      adjustDown: 'Descer',
      adjustLeft: 'Esquerda',
      adjustRight: 'Direita',
      adjustRollLeft: 'Inclinar esq.',
      adjustRollRight: 'Inclinar dir.',
      adjustReset: 'Padrão',
      adjustDone: 'Pronto',
      adjustNote: 'Fica guardado para este caminhão ou carreta.',
      cargoTitle: 'Câmera da Carga',
      cargoNote: 'Bitrem / rodotrem: sem sensor',
      adjustSensors: 'Sensores',
      sensorsNote: 'Mude de lugar se eles sempre veem alguma coisa.',
    },
    settings: {
      appearance: 'Aparência',
      light: 'Claro',
      dark: 'Escuro',
      automatic: 'Automático',
      automaticFooter: 'Escuro à noite e sempre que os faróis estiverem ligados, como o sensor de luz do caminhão.',
      brightness: 'Brilho',
      vehicleBar: 'Barra do Veículo',
      vehicleBarFooter:
        'A barra de informações do caminhão ao lado do MaxDevMod. Desligada, o MaxDevMod ocupa a tela toda.',
      textSize: 'Tamanho do Texto',
      textSizeAbout: 'Os apps do MaxDevMod vão se ajustar ao tamanho de leitura que você escolher abaixo.',
      screenFit: 'Ajustar Tela',
      screenFitFooter: 'Só para este veículo. A tela muda enquanto você ajusta.',
      screenFitNone: 'Entre num veículo com o MaxDevMod na tela para ajustá-la.',
      edges: 'Bordas',
      edgeTop: 'Cima',
      edgeBottom: 'Baixo',
      edgeLeft: 'Esquerda',
      edgeRight: 'Direita',
      proportion: 'Proporção',
      proportionFooter: 'Mais estreito se a imagem parece esticada, mais largo se parece achatada.',
      fitSize: 'Tamanho',
      resolution: {
        title: 'Resolução da Tela (Ao Vivo)',
        footer:
          'Recomendado: Padrão do Jogo (Original) para máxima estabilidade. Alta/Ultra melhoram a nitidez em telas pequenas, mas podem fazer o painel piscar em alguns caminhões/mods.',
        high: 'Alta · HD (1280×720)',
        ultra: 'Ultra · Nitidez Máxima (1280×720+)',
        standard: 'Padrão · Equilibrada (640×360)',
        gameDefault: 'Padrão do Jogo (Original · Recomendado)',
      },
      keepScreenOn: 'Tela Ligada (Caminhão Desligado)',
      keepScreenOnFooter: 'Mantém a central multimídia ligada e funcionando mesmo com o caminhão desligado.',
      fitPresets: {
        title: 'Formato da Tela (Manual)',
        footer:
          'Escolha um formato rápido para caminhões de mod ou ajuste cada borda (valores negativos expandem a tela, positivos recolhem).',
        auto: 'Automático (Detectado)',
        widescreen: 'Widescreen 16:9',
        sixteenTen: 'Médio 16:10',
        classic: 'Clássico 4:3',
        ultrawide: 'Ultrawide 21:9',
        bandCenter: 'Faixa Central (Mod 256×256)',
      },
      restoreFit: 'Restaurar Padrão',
      wallpaper: 'Papel de Parede',
      dashboard: 'Painel',
      widgets: 'Widgets',
      gameMap: 'Mapa original do jogo',
      gameMapFooter: 'Mostra o GPS original do caminhão no Painel no lugar do mapa do MaxDevMod.',
      showAlbumArt: 'Mostrar Capa do Álbum',
      sound: 'Som',
      equalizer: 'Equalizador',
      recommended: 'Recomendado',
      custom: 'Personalizado',
      equalizerFooter:
        'O MaxDevMod toca suas músicas pelos alto-falantes de cada caminhão, ajustados para a cabine. Se preferir outro som, você pode personalizar como cada app de música soa, em todos os caminhões.',
      low: 'Graves',
      mid: 'Médios',
      high: 'Agudos',
      resetEqualizer: 'Redefinir',
      placeSpeakers: 'Posicionar alto-falantes na cabine',
      finishPlacing: 'Terminar de posicionar',
      placeSpeakersFooter:
        'Coloque os alto-falantes onde quiser neste caminhão: bolinha azul é grave, verde é médio, vermelha é agudo. Olhe para onde quer um e aperte 1, 2 ou 3; clique para pegar ou soltar, a rodinha muda a distância ou o volume; Enter quando terminar.',
      back: 'Voltar',
      hub: {
        look: 'Visual',
        media: 'Mídia',
        vehicle: 'Veículo',
        screen: 'Tela',
        appearanceHint: 'Tema, brilho e texto',
        wallpaperHint: 'Fundo da tela',
        dashboardHint: 'Widgets e mapa',
        nowPlayingHint: 'Capa do álbum',
        soundHint: 'Equalizador',
        reversingHint: 'Bipes e linhas-guia',
        screenFitHint: 'Bordas, formato e resolução',
      },
    },
    apps: {
      maps: 'Mapas',
      music: 'Música',
      spotify: 'Spotify',
      youtube: 'YouTube',
      youtubeMusic: 'YouTube Music',
      podcasts: 'Podcasts',
      phone: 'Telefone',
      messages: 'Mensagens',
      weather: 'Clima',
      settings: 'Ajustes',
    },
    notBuiltYet: 'Ainda não disponível',
  },
  tr: {
    decimal: ',',
    arrival: 'varış',
    noMap: 'Bu profilin haritası yok: hedefi oyunun haritasında belirleyin (M)',
    minutes: (minutes) => `${minutes} dk`,
    hours: (hours, minutes) => `${hours}:${minutes} sa`,
    speedLimit: (limit) => `Hız sınırı ${limit}`,
    now: 'Şimdi',
    then: 'Sonra',
    arrive: 'Varış noktasına ulaşın',
    turns: {
      'slight-left': 'Hafif sola dönün',
      left: 'Sola dönün',
      'sharp-left': 'Keskin sola dönün',
      'slight-right': 'Hafif sağa dönün',
      right: 'Sağa dönün',
      'sharp-right': 'Keskin sağa dönün',
      'u-turn': 'U dönüşü yapın',
      'keep-left': 'Soldan devam edin',
      'keep-right': 'Sağdan devam edin',
      'exit-left': 'Soldaki çıkışa girin',
      'exit-right': 'Sağdaki çıkışa girin',
    },
    roundabout: (exit) => `Dönel kavşakta ${exit}. çıkıştan çıkın`,
    recentre: 'Ortala',
    northUp: 'Kuzey yukarı',
    zoomIn: 'Yakınlaştır',
    zoomOut: 'Uzaklaştır',
    search: 'Ara',
    searchPlaces: 'Yer ve şehir arayın',
    close: 'Kapat',
    destinations: {
      favourites: 'Favoriler',
      headquarters: 'Merkez',
      yourGarage: 'Garajınız',
      findNearby: 'Yakındakiler',
      alongRoute: 'Rota üzerinde',
      recents: 'Son kullanılanlar',
      kinds: {
        fuel: 'Akaryakıt',
        service: 'Servis',
        garage: 'Garaj',
        dealer: 'Tır bayisi',
        company: 'Şirket',
        parking: 'Mola yeri',
        hotel: 'Otel',
        recruitment: 'İş kurumu',
        weigh: 'Denetim istasyonu',
        ferry: 'Feribot',
        train: 'Tren',
        city: 'Şehir',
      },
      nearby: {
        fuel: 'Akaryakıt',
        parking: 'Mola yerleri',
        service: 'Servis',
        hotel: 'Oteller',
        company: 'Şirketler',
        dealer: 'Bayiler',
        ferry: 'Feribotlar',
        city: 'Şehirler',
      },
      straightLine: (distance) => `${distance} uzaklıkta`,
      alongTheRoute: (distance) => `Rotada ${distance} ileride`,
      stopAdds: (distance, time) => `Durak eklendi · ${distance} ve ${time} ekliyor`,
      notOnRoute: 'Durak eklendi, ama oyunun rotası oradan geçmiyor',
      plans: { fastest: 'En hızlı', shortest: 'En kısa', smallRoads: 'Küçük yollar', other: 'Başka bir yol' },
      finding: 'Rotalar bulunuyor',
      ownWay: 'Rota ayarlandı: oyun oraya kendi yolundan gidiyor',
      go: 'Git',
      addStop: 'Durak ekle',
      endRoute: 'Rotayı bitir',
      back: 'Geri',
      noResults: 'Sonuç yok',
      loading: 'Yerler yükleniyor',
      noPlaces: 'Bu haritada henüz yer yok',
      done: { go: 'Rota ayarlandı', addStop: 'Durak eklendi', end: 'Rota bitirildi' },
      alreadyThere: 'Zaten rotada bir durak',
      full: 'Rotada 10 durak var, oyunun izin verdiği en fazla',
      onJob: 'İşteyken varış noktası işin',
      noAnswer: 'Oyun yanıt vermedi',
      elevated: 'Oyun yönetici olarak çalışıyor, MaxDevMod rotasını göremiyor. Oyunu normal başlatın',
      unsupported: 'Oyunun bu sürümü henüz desteklenmiyor',
      failed: 'Oyun oraya rota çizemedi',
    },
    keyboard: {
      space: 'boşluk',
      returnKey: { search: 'Ara', go: 'Git', done: 'Bitti' },
      shift: 'Büyük harf',
      capsLock: 'Büyük harf kilidi',
      delete: 'Sil',
      nextKeyboard: 'Sonraki klavye',
      hide: 'Klavyeyi gizle',
      clear: 'Metni temizle',
      typingWithKeyboard: 'Klavyenizle yazıyorsunuz',
      pausedWhileDriving: 'Sürüş sırasında klavye duraklatıldı',
      selectToType: 'Klavyenizle yazmak için alanı seçin',
    },
    nowPlaying: 'Şimdi Çalıyor',
    sources: 'Kaynaklar',
    previous: 'Önceki',
    play: 'Oynat',
    pause: 'Duraklat',
    next: 'Sonraki',
    shuffle: 'Karıştır',
    repeat: 'Tekrarla',
    notPlaying: 'Çalmıyor',
    openMusicApp: 'Bilgisayarınızda Apple Music, Spotify veya YouTube Music’i açın.',
    nothingLoaded: 'Hiçbir şey yüklenmedi',
    playing: 'Çalıyor',
    delivery: 'Teslimat',
    pickup: 'Yükleme',
    destination: 'Hedef',
    mapPoint: 'Harita noktası',
    arriveBy: (time) => `Son varış ${time}`,
    late: 'Gecikti',
    days: ['Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt', 'Paz'],
    weather: { clear: 'Açık', rain: 'Yağmur' },
    weatherTurning: { clear: 'Açılıyor', rain: 'Yağmur başlıyor' },
    youtube: {
      search: 'YouTube’da ara',
      continueWatching: 'İzlemeye devam et',
      recentSearches: 'Son aramalar',
      chips: [
        { label: 'Tır', query: 'tır yolculuğu' },
        { label: 'Müzik', query: 'müzik' },
        { label: 'Podcast', query: 'podcast' },
        { label: 'Oyun', query: 'oyun' },
        { label: 'Canlı', query: 'canlı yayın' },
      ],
      start: 'Ne izlemek istersiniz? Arayın ya da yukarıdan seçin.',
      noResults: 'Sonuç yok',
      failed: 'YouTube yanıt vermedi.',
      tryAgain: 'Tekrar dene',
      live: 'CANLI',
      upNext: 'Sıradaki',
      nowPlaying: 'Şimdi oynatılıyor',
      back: 'Geri',
      volume: 'Ses',
      forget: 'Kaldır',
      fill: 'Kutuya koy',
      clear: 'Temizle',
      fullScreen: 'Tam ekran',
      signIn: 'Oturum aç',
      signOut: 'Oturumu kapat',
      all: 'Tümü',
      channels: 'Kanallar',
      subscribe: 'Abone ol',
      subscribed: 'Abone olundu',
      playlists: 'Oynatma listeleri',
      playlist: 'Oynatma listesi',
      playAll: 'Tümünü oynat',
      captions: 'Altyazılar',
      off: 'Kapalı',
      quality: 'Kalite',
      auto: 'Otomatik',
      settings: 'Ayarlar',
      playbackSpeed: 'Oynatma hızı',
      normal: 'Normal',
      audioTrack: 'Ses parçası',
      stableVolume: 'Sabit ses seviyesi',
      voiceBoost: 'Ses güçlendirme',
      home: 'Ana Sayfa',
      subscriptions: 'Abonelikler',
      finishOnPc: 'Oturum açmayı bilgisayarınızda tamamlayın: Google’ın oturum açma penceresi masaüstünüzde açık.',
      seconds: (seconds) => `${seconds} saniye`,
    },
    spotify: {
      finishOnPc: 'Oturum açmayı bilgisayarınızda tamamlayın: Spotify’ın oturum açma penceresi masaüstünüzde açık.',
      whatToPlay: 'Ne çalmak istiyorsun?',
      home: 'Ana sayfa',
      library: 'Kitaplığın',
      browse: 'Göz at',
      back: 'Geri',
      filters: { all: 'Tümü', music: 'Müzik', podcasts: 'Podcast’ler' },
      showAll: 'Tümünü göster',
      browseAll: 'Hepsine göz at',
      recentSearches: 'Son aramalar',
      clearRecent: 'Son aramaları temizle',
      forget: 'Kaldır',
      noResults: (query) => `“${query}” için sonuç bulunamadı`,
      noResultsHint: 'Yazımı kontrol et ya da daha az veya farklı kelimeler dene.',
      topResult: 'En iyi sonuç',
      songs: 'Şarkılar',
      artists: 'Sanatçılar',
      playlists: 'Çalma listeleri',
      albums: 'Albümler',
      podcasts: 'Podcast’ler ve Programlar',
      kinds: {
        playlist: 'Çalma listesi',
        album: 'Albüm',
        artist: 'Sanatçı',
        show: 'Podcast',
        liked: 'Çalma listesi',
        song: 'Şarkı',
      },
      songCount: (count) => `${count} şarkı`,
      length: (seconds) => {
        const hours = Math.floor(seconds / 3600)
        const minutes = Math.floor((seconds % 3600) / 60)
        return hours > 0 ? `${hours} sa. ${minutes} dk.` : `${minutes} dk. ${Math.floor(seconds % 60)} sn.`
      },
      recents: 'En son',
      gridView: 'Izgara görünümü',
      listView: 'Liste görünümü',
      verified: 'Onaylanmış Sanatçı',
      follow: 'Takip et',
      following: 'Takip ediliyor',
      monthlyListeners: (count) => `${count} aylık dinleyici`,
      popular: 'Popüler',
      discography: 'Diskografi',
      playingFrom: {
        playlist: 'Çalma listesinden çalınıyor',
        album: 'Albümden çalınıyor',
        artist: 'Sanatçıdan çalınıyor',
        show: 'Podcast’ten çalınıyor',
        liked: 'Kitaplığından çalınıyor',
      },
      nowPlaying: 'Şu anda çalan',
      queue: 'Sıra',
      nextFrom: (name) => `Sıradaki: ${name}`,
      nextUp: 'Sıradakiler',
      lyrics: 'Şarkı sözleri',
      noLyrics: 'Görünüşe göre bu şarkının sözleri bizde yok.',
      notSynced: 'Bu sözler henüz şarkıyla eşzamanlı değil.',
      lyricsFrom: (provider) => `Şarkı sözlerini sağlayan: ${provider}`,
      volume: 'Ses düzeyi',
      mute: 'Sesi kapat',
      unmute: 'Sesi aç',
      cantPlay: 'Spotify bunu şu anda çalamıyor.',
      failed: 'Bir şeyler ters gitti',
      tryAgain: 'Tekrar dene',
      next: 'Sonraki',
      previous: 'Önceki',
      shuffle: 'Karıştır',
      repeat: 'Tekrarla',
      close: 'Kapat',
      more: 'Diğer seçenekler',
      download: 'İndir',
      addToLiked: 'Beğenilen Şarkılar’a ekle',
      addToLibrary: 'Kitaplığına ekle',
      added: 'Beğenilen Şarkılar’a eklendi.',
      removed: 'Beğenilen Şarkılar’dan kaldırıldı.',
      addedToLibrary: 'Kitaplığına eklendi.',
      removedFromLibrary: 'Kitaplığından kaldırıldı.',
      logIn: 'Oturum aç',
      signUp: 'Kaydol',
      logOut: 'Oturumu kapat',
      account: 'Hesap',
      previewTitle: 'Spotify önizlemesi',
      previewText: 'Ara sıra reklamlarla sınırsız şarkı ve podcast dinlemek için kaydol. Kredi kartı gerekmez.',
      signUpFree: 'Ücretsiz kaydol',
      prompts: {
        play: { title: 'Ücretsiz bir Spotify hesabıyla dinlemeye başla', text: '' },
        save: {
          title: 'Kitaplığına kaydet',
          text: 'Şarkıları, albümleri, çalma listelerini ve sanatçıları kaydetmek için oturum aç.',
        },
        playlist: { title: 'Çalma listesi oluştur', text: 'Çalma listesi oluşturmak ve paylaşmak için oturum aç.' },
      },
      haveAccount: 'Zaten bir hesabın var mı?',
      notNow: 'Şimdi değil',
      firstPlaylist: {
        title: 'İlk çalma listeni oluştur',
        text: 'Çok kolay, sana yardım edeceğiz',
        button: 'Çalma listesi oluştur',
      },
      firstPodcasts: {
        title: 'Takip edeceğin podcast’leri bulalım',
        text: 'Yeni bölümlerden seni haberdar edeceğiz',
        button: 'Podcast’lere göz at',
      },
      explicit: 'E',
    },
    appleMusic: {
      tabs: { home: 'Ana Sayfa', new: 'Yeni', radio: 'Radyo', library: 'Kütüphane', search: 'Ara' },
      searchHint: 'Sanatçılar, Şarkılar, Albümler ve Daha Fazlası',
      browseCategories: 'Kategorilere Göz At',
      recentlySearched: 'Son Aramalar',
      clear: 'Temizle',
      topResults: 'En İyi Sonuçlar',
      songs: 'Şarkılar',
      artists: 'Sanatçılar',
      albums: 'Albümler',
      playlists: 'Çalma Listeleri',
      stations: 'İstasyonlar',
      noResults: 'Sonuç Yok',
      noResultsHint: 'Yeni bir arama deneyin.',
      seeAll: 'Tümünü Gör',
      recentlyPlayed: 'Son Çalınanlar',
      recentlyAdded: 'Son Eklenenler',
      kinds: {
        album: 'Albüm',
        playlist: 'Çalma Listesi',
        artist: 'Sanatçı',
        station: 'İstasyon',
        song: 'Şarkı',
        curator: 'Kategori',
        folder: 'Klasör',
      },
      length: (songs, seconds) => {
        const minutes = Math.round(seconds / 60)
        if (minutes < 60) return `${songs} şarkı, ${minutes} dakika`
        const rest = minutes % 60
        return `${songs} şarkı, ${Math.floor(minutes / 60)} saat${rest ? ` ${rest} dakika` : ''}`
      },
      topSongs: 'Popüler Şarkılar',
      play: 'Çal',
      shuffle: 'Karıştır',
      live: 'CANLI',
      explicit: 'Müstehcen',
      preview: 'Önizleme',
      upNext: 'Sıradakiler',
      lyrics: 'Sözler',
      noLyrics: 'Bu şarkının sözleri yok.',
      writtenBy: (names) => `Yazanlar: ${names}`,
      from: (name) => `Kaynak: ${name}`,
      favorite: 'Favori',
      favorited: 'Favorilere Eklendi',
      unfavorited: 'Favorilerden Kaldırıldı',
      addToLibrary: 'Kütüphaneye Ekle',
      added: 'Kütüphaneye Eklendi',
      signIn: 'Giriş Yap',
      signOut: 'Çıkış Yap',
      account: 'Hesap',
      filter: 'Filtre',
      more: 'Diğer',
      all: { playlists: 'Tüm Çalma Listeleri', albums: 'Tüm Albümler', songs: 'Tüm Şarkılar' },
      favorites: 'Favoriler',
      grid: 'Izgara',
      list: 'Liste',
      find: 'Ara',
      sorts: {
        name: 'Başlık',
        '-dateAdded': 'Eklenme Tarihi',
        '-lastPlayed': 'Son Çalınma Tarihi',
        '-updated': 'Güncellenme Tarihi',
        type: 'Çalma Listesi Türü',
      },
      finishOnPc: 'Girişi bilgisayarınızda tamamlayın: Apple Music’in giriş penceresi masaüstünüzde açık.',
      homePitch: {
        title: 'Apple Music’ten daha fazlası',
        text: 'Size özel seçimler, son dinledikleriniz ve Kütüphaneniz için giriş yapın.',
      },
      libraryPitch: { title: 'Kütüphaneniz', text: 'Eklediğiniz müziği görmek için giriş yapın.' },
      promptTitle: 'Apple Music’e Giriş Yapın',
      promptFor: {
        library: 'Kütüphanenize müzik eklemek için giriş yapın.',
        favorite: 'Şarkıları favorilere eklemek için giriş yapın.',
      },
      notNow: 'Şimdi Değil',
      previewBanner: {
        title: 'Şarkıların tamamını dinleyin',
        text: 'Her şarkıyı önizlemesi yerine tamamen çalmak için giriş yapın.',
      },
      empty: 'Burada henüz bir şey yok.',
      cantPlay: 'Apple Music bunu şu anda çalamıyor.',
      failed: 'Yüklenemedi.',
      tryAgain: 'Yeniden Dene',
      back: 'Geri',
      close: 'Kapat',
      nowPlaying: 'Şimdi Çalıyor',
      next: 'Sonraki',
      previous: 'Önceki',
      repeat: 'Tekrarla',
      volume: 'Ses',
      mute: 'Sesi Kapat',
      unmute: 'Sesi Aç',
    },
    youtubeMusic: {
      tabs: { home: 'Ana Sayfa', explore: 'Keşfet', library: 'Kitaplık', search: 'Ara' },
      searchHint: 'Şarkı, sanatçı, podcast ara',
      remove: 'Kaldır',
      more: 'Daha fazla',
      play: 'Oynat',
      shuffle: 'Karıştır',
      radio: 'Radyo',
      save: 'Kitaplığa kaydet',
      saved: 'Kitaplığa kaydedildi',
      removed: 'Kitaplıktan kaldırıldı',
      inLibrary: 'Kaydedildi',
      like: 'Beğen',
      dislike: 'Beğenme',
      song: 'Şarkı',
      video: 'Video',
      upNext: 'Sıradaki',
      lyrics: 'Şarkı sözleri',
      related: 'İlgili',
      playingFrom: 'Şuradan çalınıyor',
      noLyrics: 'Bu şarkının sözleri yok.',
      shelves: {
        playlists: 'Çalma listeleri',
        songs: 'Şarkılar',
        albums: 'Albümler',
        artists: 'Sanatçılar',
        subscriptions: 'Abonelikler',
        history: 'Geçmiş',
      },
      topResult: 'En iyi sonuç',
      subscribers: (count) => `${count} abone`,
      signIn: 'Oturum aç',
      signOut: 'Oturumu kapat',
      account: 'Hesap',
      finishOnPc: 'Oturum açmayı bilgisayarınızda tamamlayın.',
      libraryPitch: {
        title: 'Sevdiğiniz müziğin keyfini çıkarın',
        text: 'Çalma listelerinizi, beğendiğiniz şarkıları ve albümlerinizi görmek için oturum açın. YouTube oturumunuz burada da geçerli.',
      },
      promptTitle: 'YouTube Music’te oturum açın',
      promptFor: {
        library: 'Çalma listeleriniz, şarkılarınız ve albümleriniz kitaplığınızda.',
        like: 'Beğendiğiniz şarkılar Beğenilen müzikler listenize eklenir.',
        save: 'Kaydettiğiniz albümler ve çalma listeleri kitaplığınıza eklenir.',
      },
      notNow: 'Şimdi değil',
      empty: 'Burada henüz bir şey yok.',
      noResults: 'Sonuç yok',
      cantPlay: 'YouTube Music bunu şu anda çalamıyor.',
      failed: 'Yüklenemedi.',
      tryAgain: 'Tekrar dene',
      back: 'Geri',
      close: 'Kapat',
      nowPlaying: 'Şimdi çalıyor',
      pause: 'Duraklat',
      next: 'Sonraki',
      previous: 'Önceki',
      repeat: 'Tekrarla',
      ad: 'Reklam',
      moreActions: 'Diğer işlemler',
      startRadio: 'Radyoyu başlat',
      playNext: 'Sıradaki olarak çal',
      addToQueue: 'Sıraya ekle',
      goToAlbum: 'Albüme git',
      goToArtist: 'Sanatçıya git',
      willPlayNext: 'Şarkı sıradaki olarak çalınacak',
      addedToQueue: 'Şarkı sıraya eklendi',
      volume: 'Ses',
    },
    weatherApp: {
      myLocation: 'Konumum',
      nextChange: 'Sonraki değişim',
      inAbout: (time) => `Yaklaşık ${time} sonra`,
      roads: 'Yollar',
      roadStates: { dry: 'Kuru', damp: 'Nemli', wet: 'Islak' },
      roadTrends: { drying: 'Kuruyor', gettingWet: 'Islanıyor' },
      unavailable: 'Hava durumu oyun açıkken görünür.',
    },
    reversing: {
      title: 'Geri Görüş Kamerası',
      checkSurroundings: 'Çevrenizi kontrol edin',
      distance: (metres) => `${metres} m`,
      stop: 'DUR',
      onTrailer: 'Römork',
      onTruck: 'Çekici',
      mute: 'Sensörleri sustur',
      unmute: 'Sensör sesi açık',
      showCamera: 'Geri Viteste Göster',
      showCameraNote:
        'Kameranın görüntüsü oyununuzun haritasından çizilir: yolları ve binaları. Sensörler binaları ve diğer oyuncuların tırlarını algılar.',
      beeps: 'Sensör Sesleri',
      beepVolume: 'Sensör Ses Seviyesi',
      guides: 'Kılavuz Çizgiler',
      mirrorsAlways: 'Sanal Aynalar Her Zaman Açık',
      mirrorsAlwaysNote:
        'Kapalı (önerilen): oyunun sanal aynaları yalnızca geri viteste, kamera için açılır. Açık: kabinde her zaman açık kalırlar, seçilen ekranda görünür ve FPS’İNİZİ DÜŞÜRÜR: ekran kartı gizli olanlar dahil her aynayı her karede çizer.',
      adjust: 'Kamerayı ayarla',
      adjustBack: 'Daha geri',
      adjustForward: 'Daha ileri',
      adjustUp: 'Yukarı',
      adjustDown: 'Aşağı',
      adjustLeft: 'Sol',
      adjustRight: 'Sağ',
      adjustRollLeft: 'Sola eğ',
      adjustRollRight: 'Sağa eğ',
      adjustReset: 'Varsayılan',
      adjustDone: 'Tamam',
      adjustNote: 'Bu kamyon veya dorse için saklanır.',
      cargoTitle: 'Yük Kamerası',
      cargoNote: 'Çoklu dorse: sensör yok',
      adjustSensors: 'Sensörler',
      sensorsNote: 'Hep bir şey görüyorlarsa yerlerini değiştirin.',
    },
    settings: {
      appearance: 'Görünüm',
      light: 'Açık',
      dark: 'Koyu',
      automatic: 'Otomatik',
      automaticFooter: 'Geceleri ve farlar her yandığında koyu; tıpkı kamyonun ışık sensörü gibi.',
      brightness: 'Parlaklık',
      vehicleBar: 'Araç Çubuğu',
      vehicleBarFooter: 'MaxDevMod’in yanındaki kamyon bilgi çubuğu. Kapatırsan MaxDevMod tüm ekranı kaplar.',
      textSize: 'Metin Boyutu',
      textSizeAbout: 'MaxDevMod’in uygulamaları aşağıda seçtiğin okuma boyutuna göre ayarlanır.',
      screenFit: 'Ekranı Ayarla',
      screenFitFooter: 'Yalnızca bu araç için. Ayarladıkça ekran değişir.',
      screenFitNone: 'Ayarlamak için ekranında MaxDevMod olan bir araca bin.',
      edges: 'Kenarlar',
      edgeTop: 'Üst',
      edgeBottom: 'Alt',
      edgeLeft: 'Sol',
      edgeRight: 'Sağ',
      proportion: 'Oran',
      proportionFooter: 'Görüntü gerilmiş görünüyorsa daralt, basık görünüyorsa genişlet.',
      fitSize: 'Boyut',
      resolution: {
        title: 'Ekran Çözünürlüğü (Anlık)',
        footer: 'Oyunu yeniden başlatmadan anında kamyon ekranına uygulanır.',
        high: 'Yüksek · HD (1280×720)',
        ultra: 'Ultra · Maksimum Netlik (1280×720+)',
        standard: 'Standart · Dengeli (640×360)',
        gameDefault: 'Oyun Varsayılanı (Orijinal)',
      },
      keepScreenOn: 'Ekranı Açık Tut (Motor Kapalı)',
      keepScreenOnFooter: 'Kamyon kapalıyken bile multimedya ekranının açık kalmasını ve çalışmasını sağlar.',
      fitPresets: {
        title: 'Ekran Biçimi (Manuel)',
        footer: 'Mod araçlar için hızlı bir biçim seçin veya kenarları tek tek ayarlayın (eksi değerler dışa büyütür).',
        auto: 'Otomatik (Algılanan)',
        widescreen: 'Geniş Ekran 16:9',
        sixteenTen: 'Orta 16:10',
        classic: 'Klasik 4:3',
        ultrawide: 'Ultra Geniş 21:9',
        bandCenter: 'Mod Orta Şerit',
      },
      restoreFit: 'Varsayılana Döndür',
      wallpaper: 'Duvar Kâğıdı',
      dashboard: 'Gösterge Paneli',
      widgets: 'Widget’lar',
      gameMap: 'Orijinal Oyun Haritası',
      gameMapFooter: 'Panelde MaxDevMod haritası yerine kamyonun kendi GPS haritasını gösterir.',
      showAlbumArt: 'Albüm Kapağını Göster',
      sound: 'Ses',
      equalizer: 'Ekolayzır',
      recommended: 'Önerilen',
      custom: 'Özel',
      equalizerFooter:
        'MaxDevMod müziğini her kamyonun kendi hoparlörlerinden, kabinine göre ayarlanmış olarak çalar. Farklı bir ses istersen, her müzik uygulamasının her kamyonda nasıl çalacağını özelleştirebilirsin.',
      low: 'Düşük',
      mid: 'Orta',
      high: 'Yüksek',
      resetEqualizer: 'Sıfırla',
      placeSpeakers: 'Hoparlörleri kabine yerleştir',
      finishPlacing: 'Yerleştirmeyi bitir',
      placeSpeakersFooter:
        'Hoparlörleri bu kamyonda istediğin yere koy: mavi bas, yeşil orta, kırmızı tiz. Bakıp 1, 2 veya 3’e bas; almak ya da bırakmak için tıkla, tekerlek mesafeyi ya da sesi değiştirir; bitince Enter.',
      back: 'Geri',
      hub: {
        look: 'Görünüm',
        media: 'Medya',
        vehicle: 'Araç',
        screen: 'Ekran',
        appearanceHint: 'Tema, parlaklık ve metin',
        wallpaperHint: 'Ekran arka planı',
        dashboardHint: "Widget'lar ve harita",
        nowPlayingHint: 'Albüm kapağı',
        soundHint: 'Ekolayzır',
        reversingHint: 'Bip sesleri ve kılavuz çizgileri',
        screenFitHint: 'Kenarlar, biçim ve çözünürlük',
      },
    },
    apps: {
      maps: 'Haritalar',
      music: 'Müzik',
      spotify: 'Spotify',
      youtube: 'YouTube',
      youtubeMusic: 'YouTube Music',
      podcasts: 'Podcast’ler',
      phone: 'Telefon',
      messages: 'Mesajlar',
      weather: 'Hava Durumu',
      settings: 'Ayarlar',
    },
    notBuiltYet: 'Henüz hazır değil',
  },
}

/** The cabin's language for the game's (its `g_lang_init`, e.g. `tr_tr`; `null` until known). */
export function languageOf(gameLanguage: string | null): Language {
  const game = gameLanguage?.toLowerCase()
  return game?.startsWith('tr') ? 'tr' : game?.startsWith('pt') ? 'pt' : 'en'
}
