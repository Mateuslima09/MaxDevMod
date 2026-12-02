import { isInHost } from '../../shared/host'
import { useLive } from '../state/store'
import { useRadarAlert } from './follow'

/**
 * A plain browser's `?radar` (development, screenshots): the warning card on the screen without a truck, counting
 * down from 500 m to a 60 km/h radar; `?radar=over` the same with the truck too fast. `&lang=pt_br`: in that
 * language.
 */
export function startRadarPreview(): () => void {
  if (isInHost()) return () => {}
  const wanted = new URLSearchParams(location.search).get('radar')
  if (wanted === null) return () => {}
  const over = wanted === 'over'
  const language = new URLSearchParams(location.search).get('lang')
  if (language) useLive.setState({ gameLanguage: language })
  let distance = 500
  useRadarAlert.setState({ shown: { id: 'preview', limit: 60, distance, from: 500, over, passed: false } })
  const timer = setInterval(() => {
    distance = distance <= 60 ? 500 : distance - 20
    useRadarAlert.setState((s) => (s.shown ? { shown: { ...s.shown, distance } } : s))
  }, 400)
  return () => clearInterval(timer)
}
