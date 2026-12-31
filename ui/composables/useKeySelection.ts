import { computed, type ComputedRef } from 'vue'
import { shortId, type Key, type WorkFile, type WorkState } from '../bridge'
import { sourceLabel } from './useOpenRings'

// A profile association may help find a key, but only the engine can mark a
// manifest as authenticated or the content as fully verified.
export function useKeySelection(keys: ComputedRef<Key[]>, work: ComputedRef<WorkState>) {
  const keyMap = computed(() => new Map(keys.value.map((k) => [k.id, k])))
  const label = (id: string) => {
    const key = keyMap.value.get(id)
    return [key?.name || 'Clé', shortId(id), sourceLabel(key)].filter(Boolean).join(' · ')
  }
  const choice = (id: string) => work.value.overrides[id] ?? work.value.common
  const match = (f: WorkFile) => work.value.matches[f.id]
  function assigned(f: WorkFile): string[] {
    if (!f.encrypted) return choice(f.id)
    const m = match(f)
    if (m?.state === 'ready') return m.found
    return [...new Set([...(f.recorded ?? []).map((k) => k.id), ...(m?.found ?? [])])]
  }
  function status(f: WorkFile) {
    if (f.recovery) return 'À examiner'
    if (f.linked === false) return 'À relier'
    if (match(f)?.changed) return 'Fichier modifié'
    if (!f.encrypted) {
      const n = choice(f.id).length
      return !n
        ? 'Choisir les clés'
        : n + ' clé' + (n > 1 ? 's' : '') + (work.value.overrides[f.id] ? ' · sur mesure' : '')
    }
    const m = match(f)
    if (m?.state === 'ready') return m.complete ? 'Contenu vérifié' : 'Clés authentifiées'
    if (m?.state === 'error') return 'Lecture impossible'
    if (m?.state === 'missing')
      return m.found.length + ' sur ' + m.required + ' détectée' + (m.found.length > 1 ? 's' : '')
    return f.recorded?.length ? 'Clés mémorisées' : 'À identifier'
  }
  return { keys, keyMap, label, choice, match, assigned, status }
}
