/** The YouTube app's words on the phone/iPad in the game (and on the player's own phone), in English and Portuguese. */
export interface Words {
  home: string
  back: string
  search: string
  account: string
  signIn: string
  signingIn: string
  signOut: string
  tabHome: string
  tabSubs: string
  tabUpNext: string
  tabHistory: string
  recentSearches: string
  continueWatching: string
  signedOutHint: string
  emptyHistory: string
  emptyUpNext: string
  loading: string
  failed: string
  retry: string
  noResults: string
  loadMore: string
  closeVideo: string
  minimize: string
  expandVideo: string
  next: string
  play: string
  pause: string
  back10: string
  forward10: string
  mute: string
  unmute: string
  volume: string
  quality: string
  nowPlaying: string
  audioOutputTitle: string
  audioCabin: string
  audioPhone: string
  audioIpad: string
  chipAll: string
  liveResults: string
  live: string
  clearHistory: string
}

export const WORDS: Record<'en' | 'pt', Words> = {
  en: {
    home: 'Home',
    back: 'Back',
    search: 'Search YouTube',
    account: 'Account',
    signIn: 'Sign in',
    signingIn: 'Signing in…',
    signOut: 'Sign out',
    tabHome: 'Home',
    tabSubs: 'Subscriptions',
    tabUpNext: 'Up next',
    tabHistory: 'History',
    recentSearches: 'Recent searches',
    continueWatching: 'Continue watching',
    signedOutHint: 'Sign in for your feed, or search any video ad-free.',
    emptyHistory: 'No videos watched yet.',
    emptyUpNext: 'Looking for what comes next…',
    loading: 'Loading…',
    failed: 'Could not load YouTube right now.',
    retry: 'Try again',
    noResults: 'No videos found.',
    loadMore: 'Load more',
    closeVideo: 'Close video',
    minimize: 'Minimize video',
    expandVideo: 'Open video',
    next: 'Next video',
    play: 'Play',
    pause: 'Pause',
    back10: 'Back 10 seconds',
    forward10: 'Forward 10 seconds',
    mute: 'Mute',
    unmute: 'Unmute',
    volume: 'Volume',
    quality: 'Quality',
    nowPlaying: 'Playing',
    audioOutputTitle: 'Sound output (Cab speakers or Phone/iPad)',
    audioCabin: 'Cab',
    audioPhone: 'Phone',
    audioIpad: 'iPad',
    chipAll: 'All',
    liveResults: 'Videos',
    live: 'LIVE',
    clearHistory: 'Clear',
  },
  pt: {
    home: 'Início',
    back: 'Voltar',
    search: 'Pesquisar no YouTube',
    account: 'Conta',
    signIn: 'Entrar',
    signingIn: 'Entrando…',
    signOut: 'Sair',
    tabHome: 'Início',
    tabSubs: 'Inscrições',
    tabUpNext: 'A seguir',
    tabHistory: 'Histórico',
    recentSearches: 'Pesquisas recentes',
    continueWatching: 'Continuar assistindo',
    signedOutHint: 'Entre para ver seu feed ou pesquise qualquer vídeo sem anúncios.',
    emptyHistory: 'Nenhum vídeo assistido ainda.',
    emptyUpNext: 'Procurando o que vem a seguir…',
    loading: 'Carregando…',
    failed: 'Não foi possível carregar o YouTube agora.',
    retry: 'Tentar novamente',
    noResults: 'Nenhum vídeo encontrado.',
    loadMore: 'Carregar mais',
    closeVideo: 'Fechar vídeo',
    minimize: 'Minimizar vídeo',
    expandVideo: 'Abrir vídeo',
    next: 'Próximo vídeo',
    play: 'Tocar',
    pause: 'Pausar',
    back10: 'Voltar 10 segundos',
    forward10: 'Avançar 10 segundos',
    mute: 'Sem som',
    unmute: 'Com som',
    volume: 'Volume',
    quality: 'Qualidade',
    nowPlaying: 'Tocando',
    audioOutputTitle: 'Saída de som (Cabine ou Celular/iPad)',
    audioCabin: 'Cabine',
    audioPhone: 'Celular',
    audioIpad: 'iPad',
    chipAll: 'Tudo',
    liveResults: 'Vídeos',
    live: 'AO VIVO',
    clearHistory: 'Limpar',
  },
}

export interface CategoryChip {
  id: string
  label: string
  query: string
}

export const CATEGORY_CHIPS: Record<'en' | 'pt', CategoryChip[]> = {
  pt: [
    { id: 'music', label: 'Música', query: 'músicas mais tocadas Brasil' },
    { id: 'games', label: 'Jogos', query: 'gameplay jogos Brasil' },
    { id: 'ets2', label: 'Euro Truck Simulator 2', query: 'Euro Truck Simulator 2 Brasil' },
    { id: 'podcasts', label: 'Podcasts', query: 'podcast completo Brasil' },
    { id: 'mixes', label: 'Mixes', query: 'mix músicas estrada' },
    { id: 'forro', label: 'Forró', query: 'forró e piseiro 2026' },
    { id: 'sertanejo', label: 'Música sertaneja', query: 'modão sertanejo universitário' },
    { id: 'live', label: 'Ao vivo', query: 'ao vivo agora Brasil' },
    { id: 'hiphop', label: 'Hip hop brasileiro', query: 'rap trap hip hop brasileiro' },
    { id: 'trucks', label: 'Caminhões', query: 'caminhões qualificados estrada Brasil' },
  ],
  en: [
    { id: 'music', label: 'Music', query: 'top music hits playlist' },
    { id: 'games', label: 'Gaming', query: 'gaming highlights gameplay' },
    { id: 'ets2', label: 'Euro Truck Simulator 2', query: 'Euro Truck Simulator 2 gameplay' },
    { id: 'podcasts', label: 'Podcasts', query: 'full podcast episodes' },
    { id: 'mixes', label: 'Mixes', query: 'road trip music mix' },
    { id: 'country', label: 'Country', query: 'country highway trucking songs' },
    { id: 'live', label: 'Live', query: 'live streams right now' },
    { id: 'lofi', label: 'Lo-fi', query: 'lofi hip hop beats radio' },
    { id: 'trucks', label: 'Trucks', query: 'semi trucks highway convoy' },
  ],
}

export const QUICK_TOPICS: Record<'en' | 'pt', string[]> = {
  en: ['ETS2 Trucking', 'Lo-fi Radio', 'Trucker Country', 'Scania V8', 'Live News'],
  pt: ['ETS2 Brasil', 'Modão Sertanejo', 'Scania V8', 'Músicas para Estrada', 'Notícias ao vivo'],
}
