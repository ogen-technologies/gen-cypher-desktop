import { computed, type Ref } from 'vue'
import { ringCode, type Key, type OpenRing, type State } from '../bridge'

export function ringIdentity(ring: OpenRing) {
  return (ring.desktop ? 'linux/' : 'device/') + ring.id
}
export function sourceLabel(key?: Key) {
  return key?.origins?.map((o) => o.label).join(' · ') ?? ''
}
export function matchesKey(key: Key, query: string) {
  const code = query.replace(/\s/g, '')
  return (
    key.name.toLocaleLowerCase().includes(query) ||
    key.id.includes(code) ||
    key.origins?.some(
      (o) => (o.label + ' ' + o.alias).toLocaleLowerCase().includes(query) || o.code.includes(code),
    )
  )
}

// Key identity survives a rename, changes of management focus and reimport.
// Neither the ring name nor a key alias is written into the file trace.
export function useOpenRings(state: Readonly<Ref<State>>) {
  const opened = computed<OpenRing[]>((previous) => {
    const { ring, otherRings } = state.value
    const ordered = ring ? [ring, ...otherRings].sort((a, b) => (a.order ?? 0) - (b.order ?? 0)) : []
    // A clipboard or progress event keeps the same ring objects and key index.
    return previous && previous.length === ordered.length && ordered.every((r, i) => r === previous[i])
      ? previous
      : ordered
  })
  const temporaryRing = computed(() => opened.value.find((r) => r.id === 'temp'))
  const workshopKeys = computed(() => {
    const byId = new Map<string, Key>()
    const names = new Map<string, number>()
    for (const ring of opened.value) names.set(ring.name, (names.get(ring.name) ?? 0) + 1)
    for (const ring of opened.value) {
      const suffix = ring.id === 'temp' ? 'Mémoire' : (ring.desktop ? 'Linux ' : 'TPM ') + ringCode(ring.id)
      const label = names.get(ring.name) === 1 ? ring.name : ring.name + ' · ' + suffix
      for (const key of ring.keys) {
        const origin = { label, alias: key.name, code: ring.id }
        const existing = byId.get(key.id)
        if (existing) {
          existing.origins?.push(origin)
          existing.saved ||= key.saved
          existing.tracked ||= key.tracked
          existing.covered ||= key.covered
        } else byId.set(key.id, { ...key, origins: [origin] })
      }
    }
    return [...byId.values()]
  })
  const closed = computed(() => {
    const live = new Set(opened.value.map(ringIdentity))
    return {
      linux: state.value.desktopRings.filter((id) => !live.has('linux/' + id)),
      tpm: state.value.rings.filter((id) => !live.has('device/' + id)),
    }
  })
  return { opened, temporaryRing, workshopKeys, closed }
}

// Counts explain the engine's decision. Only resumeReady can enable suspension.
export function useResumeScope(rings: () => readonly OpenRing[]) {
  const local = computed(() => rings().filter((r) => r.id !== 'temp'))
  const temporary = computed(() => rings().some((r) => r.id === 'temp'))
  const approved = computed(() => local.value.filter((r) => r.resumeApproved).length)
  const pending = computed(() => local.value.length === 1 && !approved.value ? local.value[0] : undefined)
  const restricted = computed(() => local.value.some((r) => r.confirmationRequired))
  return { local, temporary, approved, pending, restricted }
}
