import { computed, ref, watch } from 'vue'
import type { Key } from '../bridge'
import { matchesKey } from './useOpenRings'

const pageSize = 36

// Management and assignment share matching rules, never their search state.
// Querying a key must not affect the choices already accepted by the engine.
export function useKeySearch(keys: () => readonly Key[]) {
  const term = ref('')
  const limit = ref(pageSize)
  const searchable = computed(() => keys().length > 5 || !!term.value)
  const matches = computed(() => {
    const query = term.value.trim().toLocaleLowerCase()
    return query ? keys().filter((key) => matchesKey(key, query)) : keys()
  })
  const visible = computed(() => matches.value.slice(0, limit.value))
  const remaining = computed(() => matches.value.length - visible.value.length)
  function more() {
    limit.value += pageSize
  }
  watch(term, () => {
    limit.value = pageSize
  })
  return { term, searchable, matches, visible, remaining, more }
}
