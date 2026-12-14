import { type PointerEvent, useEffect, useRef, useState } from 'react'
import { CheckRow, Group, Page, SwitchRow, VolumeGlyph } from '../apps/settings/SettingsApp'
import { languageOf } from '../state/strings'
import { useLive } from '../state/store'
import { currentRadars, onRadars } from './radars'
import { RADAR_DISTANCES, RADAR_MODES, RADAR_VOLUMES, useRadarSettings } from './settings'
import { onVoices, playChime, say, shortVoiceName, voicesFor } from './sound'
import { RADAR_WORDS } from './words'

/**
 * Settings › Radar (owner 2026-12-02): the warnings on or off; with the voice and chime, the chime only or only on
 * the screen; how loud (a sample at each step), and an example to hear; how far ahead; only over the limit, again
 * when still too fast, the music turned down, the cameras on the map; and which of Windows' voices.
 */
export function RadarPage() {
  const words = RADAR_WORDS[languageOf(useLive((state) => state.gameLanguage))]
  const settings = useRadarSettings()
  const { set } = settings
  const count = useRadarCount()
  const voices = useVoices(words.voiceLanguages)
  const example = () => {
    const volume = RADAR_VOLUMES[settings.volume] ?? 1
    if (settings.mode === 'screen') return
    const chimeMs = playChime('warn', volume)
    if (settings.mode !== 'voice') return
    setTimeout(() => say(words.sayWarn(60), words.voiceLanguages, settings.voice, volume, () => {}), chimeMs * 0.6)
  }
  return (
    <Page title={words.title}>
      <Group footer={count > 0 ? `${words.onNote} ${words.count(count)}.` : `${words.onNote} ${words.noRadars}`}>
        <SwitchRow label={words.on} on={settings.on} onToggle={(on) => set({ on })} />
      </Group>
      {settings.on && (
        <>
          <Group header={words.mode} footer={words.modeNote}>
            {RADAR_MODES.map((mode) => (
              <CheckRow key={mode} label={words.modes[mode]} on={settings.mode === mode} onPick={() => set({ mode })} />
            ))}
          </Group>
          {settings.mode !== 'screen' && (
            <Group header={words.volume}>
              <RadarVolumeSlider label={words.volume} />
              <button type="button" className="settings-row settings-action" onClick={example}>
                {words.test}
              </button>
            </Group>
          )}
          <Group header={words.distance} footer={words.distanceNote}>
            {RADAR_DISTANCES.map((distance) => (
              <CheckRow
                key={distance}
                label={words.distances(distance)}
                on={settings.distance === distance}
                onPick={() => set({ distance })}
              />
            ))}
          </Group>
          <Group>
            <SwitchRow label={words.onlyOver} on={settings.onlyOver} onToggle={(onlyOver) => set({ onlyOver })} />
            <SwitchRow label={words.urgeOver} on={settings.urgeOver} onToggle={(urgeOver) => set({ urgeOver })} />
            {settings.mode === 'voice' && (
              <SwitchRow label={words.duck} on={settings.duck} onToggle={(duck) => set({ duck })} />
            )}
            <SwitchRow label={words.onMap} on={settings.onMap} onToggle={(onMap) => set({ onMap })} />
          </Group>
          {settings.mode === 'voice' && words === RADAR_WORDS.pt && (
            <Group header={words.voice} footer="Gravada no mod, funciona sem internet (licença livre CC0).">
              <CheckRow label="Cadu (voz natural)" on onPick={() => {}} />
            </Group>
          )}
          {settings.mode === 'voice' && words !== RADAR_WORDS.pt && (
            <Group header={words.voice} footer={voices.length === 0 ? words.noVoice : undefined}>
              <CheckRow
                label={words.bestVoice}
                on={!voices.some((v) => v === settings.voice)}
                onPick={() => set({ voice: '' })}
              />
              {voices.map((name) => (
                <CheckRow
                  key={name}
                  label={shortVoiceName(name)}
                  on={settings.voice === name}
                  onPick={() => set({ voice: name })}
                />
              ))}
            </Group>
          )}
        </>
      )}
    </Page>
  )
}

/** The names of Windows' voices for the language, best first (they come a moment after the page starts). */
function useVoices(languages: readonly string[]): string[] {
  const key = languages.join()
  const [voices, setVoices] = useState({ key, names: voicesFor(languages).map((voice) => voice.name) })
  useEffect(
    () => onVoices(() => setVoices({ key, names: voicesFor(key.split(',')).map((voice) => voice.name) })),
    [key],
  )
  // Another language (the game's changed): its voices now.
  return voices.key === key ? voices.names : voicesFor(languages).map((voice) => voice.name)
}

/** How many radars the map shown has. */
function useRadarCount(): number {
  const [count, setCount] = useState(() => currentRadars().length)
  useEffect(() => onRadars((radars) => setCount(radars.length)), [])
  return count
}

/** The warnings' volume: the reversing beeps' slider (Text Size's), the chime played at each step. */
function RadarVolumeSlider({ label }: { label: string }) {
  const step = useRadarSettings((state) => state.volume)
  const set = useRadarSettings((state) => state.set)
  const track = useRef<HTMLDivElement>(null)
  const [held, setHeld] = useState<number | null>(null)
  const last = RADAR_VOLUMES.length - 1
  const choose = (next: number) => {
    if (next === step) return
    set({ volume: next })
    playChime('passed', RADAR_VOLUMES[next])
  }
  const follow = (event: PointerEvent) => {
    const box = track.current?.getBoundingClientRect()
    if (!box || box.width === 0) return
    const along = Math.max(0, Math.min(1, (event.clientX - box.left) / box.width))
    setHeld(along)
    choose(Math.round(along * last))
  }
  const at = (index: number) => `${(index / last) * 100}%`
  return (
    <div className="text-size-row beep-volume-row">
      <span className="text-size-a small" aria-hidden>
        <VolumeGlyph loud={false} />
      </span>
      <div
        ref={track}
        className={held === null ? 'text-size-track' : 'text-size-track dragging'}
        data-own-drag
        role="slider"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={last}
        aria-valuenow={step}
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId)
          follow(event)
        }}
        onPointerMove={(event) => held !== null && follow(event)}
        onPointerUp={() => setHeld(null)}
        onPointerCancel={() => setHeld(null)}
      >
        <span className="text-size-line" />
        {RADAR_VOLUMES.map((_, index) => (
          <span key={index} className="text-size-tick" style={{ left: at(index) }} />
        ))}
        <span className="text-size-thumb" style={{ left: held === null ? at(step) : `${held * 100}%` }} />
      </div>
      <span className="text-size-a large" aria-hidden>
        <VolumeGlyph loud />
      </span>
    </div>
  )
}
