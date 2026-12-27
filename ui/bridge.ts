import { onMounted, onBeforeUnmount, ref, shallowRef, computed } from 'vue'
export type Op =
  | 'init'
  | 'tpmAccess'
  | 'openDesktop'
  | 'newDesktop'
  | 'profileRemove'
  | 'libraryPreview'
  | 'libraryAdd'
  | 'libraryRelink'
  | 'profileNew'
  | 'profileOpen'
  | 'profileRename'
  | 'profileBackup'
  | 'profileImport'
  | 'profilePattern'
  | 'librarySave'
  | 'libraryForget'
  | 'libraryLoad'
  | 'libraryLink'
  | 'libraryMove'
  | 'groupNew'
  | 'groupRename'
  | 'groupRemove'
  | 'lock'
  | 'new'
  | 'open'
  | 'session'
  | 'generate'
  | 'rename'
  | 'delete'
  | 'import'
  | 'export'
  | 'select'
  | 'add'
  | 'clear'
  | 'remove'
  | 'copy'
  | 'replace'
  | 'restore'
  | 'preview'
  | 'cancel'
export type KeySize = 32 | 64
export function shortId(id: string) {
  return (
    id
      .slice(-12)
      .toUpperCase()
      .match(/.{1,4}/g)
      ?.join(' ') ?? ''
  )
}
export interface Key {
  id: string
  name: string
  bytes: KeySize
  saved: boolean
}
interface F {
  id: string
  name: string
  size: number
  encrypted: boolean
  status: string
  detail: string
}
export interface Library {
  id: string
  name: string
  groups: { id: string; name: string }[]
  files: { id: string; group: string; name: string; size: number; encrypted: boolean; linked: boolean }[]
}
export interface State {
  profile: Library | null
  profiles: string[]
  desktopRings: string[]
  tpmStatus: 'ready' | 'permission' | 'absent' | 'hidden' | 'busy' | 'error' | 'checking'
  kind: 'state'
  tpm: boolean
  swap: boolean
  landlock: number
  workers: number
  key: string
  ring: null | { id: string; name: string; desktop: boolean; keys: Key[] }
  rings: string[]
  files: F[]
  message: string
  error: boolean
}
interface Progress {
  kind: 'progress'
  id: string
  done: number
  total: number
  phase: string
  ms: number
}
interface NetworkReport {
  level: 'checking' | 'isolated' | 'partial' | 'unavailable'
  label: string
  lines: string[]
  scope: string
}
type Event =
  | { kind: 'network'; report: NetworkReport }
  | State
  | Progress
  | { kind: 'busy'; op: Op }
  | { kind: 'locking' }
  | { kind: 'notice' | 'fatal'; message: string; error?: boolean }
  | { kind: 'item'; id: string; detail: string; status: string }
declare global {
  interface Window {
    webkit?: {
      messageHandlers?: {
        genCypherDesktop?: { postMessage: (json: string) => void }
        navigation?: { postMessage: (tab: number) => void }
      }
    }
    genCypherDesktopNavigate?: (tab: number) => void
    genCypherDesktopReceive?: (event: Event) => void
  }
}
export function bytes(n: number) {
  const u = ['o', 'Kio', 'Mio', 'Gio', 'Tio']
  let i = 0
  while (n >= 1024 && i < u.length - 1) {
    n /= 1024
    i++
  }
  return n.toLocaleString('fr-FR', { maximumFractionDigits: 1 }) + ' ' + u[i]
}
export function useEngine() {
  const initial: State = {
    kind: 'state',
    tpm: false,
    tpmStatus: 'checking',
    desktopRings: [],
    profile: null,
    profiles: [],
    swap: false,
    landlock: 0,
    workers: 0,
    key: '',
    ring: null,
    rings: [],
    files: [],
    message: '',
    error: false,
  }
  // Only the native shell can attest a policy. Browser previews remain neutral.
  const network = shallowRef<NetworkReport>({
    level: 'checking',
    label: 'Traitement local',
    lines: [],
    scope: window.webkit?.messageHandlers?.genCypherDesktop
      ? 'Vérification des protections réseau en cours.'
      : 'Prévisualisation web. La vérification réseau nécessite l’application Linux.',
  })
  const state = shallowRef(initial),
    busy = ref<Op | ''>(''),
    progress = ref<Progress | null>(null)
  const notice = ref(''),
    error = ref(false),
    fatal = ref(false)
  const key = computed(() => state.value.ring?.keys.find((k) => k.id === state.value.key))
  const temporary = computed(() => state.value.ring?.id === 'temp')
  type Pending = { op: 'generate' | 'import'; name: string; keyBytes?: KeySize }
  let afterSession: Pending | undefined
  let timer: number | undefined
  function message(text: string, issue = false) {
    window.clearTimeout(timer)
    notice.value = text
    error.value = issue
    if (!issue) timer = window.setTimeout(() => (notice.value = ''), 3400)
  }
  function send(op: Op, id = '', name = '', keyBytes?: KeySize, ids?: string[]) {
    if (fatal.value || (busy.value && op !== 'cancel' && op !== 'lock')) return
    const engine = window.webkit?.messageHandlers?.genCypherDesktop
    if (!engine) {
      if (op !== 'init')
        message('Ouvrez Gen-Cypher Desktop sur votre bureau Linux pour utiliser cette commande.', true)
      return
    }
    if (op === 'generate' && keyBytes !== 32 && keyBytes !== 64) {
      message('Choisissez une taille de clé.', true)
      return
    }
    if (!state.value.ring && (op === 'import' || op === 'generate')) {
      if (afterSession) return
      afterSession = { op, name, keyBytes }
      op = 'session'
      name = ''
      keyBytes = undefined
    }
    message('')
    const scoped = /^(library|group|profile)/.test(op)
    const profile = scoped ? state.value.profile?.id : undefined
    engine.postMessage(JSON.stringify({ op, id, name, keyBytes, ids, profile }))
  }
  onMounted(() => {
    window.genCypherDesktopReceive = (e) => {
      switch (e.kind) {
        case 'network':
          if (!fatal.value) network.value = e.report
          break
        case 'locking':
          state.value = { ...initial }
          afterSession = undefined
          progress.value = null
          message('')
          busy.value = 'lock'
          break
        case 'busy':
          busy.value = e.op
          break
        case 'progress':
          progress.value = e
          break
        case 'item':
          state.value = {
            ...state.value,
            files: state.value.files.map((f) =>
              f.id === e.id ? { ...f, status: e.status, detail: e.detail } : f,
            ),
          }
          break
        case 'fatal':
          afterSession = undefined
          state.value = { ...initial }
          progress.value = null
          busy.value = ''
          fatal.value = true
          if (network.value.level !== 'unavailable') {
            network.value = {
              level: 'unavailable',
              label: 'Isolation indisponible',
              lines: [],
              scope: 'Le moteur ne répond plus. La protection réseau ne peut plus être confirmée.',
            }
          }
          message(e.message, true)
          break
        case 'notice':
          afterSession = undefined
          message(e.message, e.error)
          break
        case 'state': {
          state.value = { ...initial, ...e }
          busy.value = ''
          progress.value = null
          message(e.message, e.error)
          const next = afterSession
          afterSession = undefined
          if (next && e.ring?.id === 'temp' && !e.error) send(next.op, '', next.name, next.keyBytes)
          break
        }
      }
    }
    send('init')
  })
  onBeforeUnmount(() => {
    delete window.genCypherDesktopReceive
    window.clearTimeout(timer)
  })
  return { state, network, send, progress, busy, key, temporary, notice, error, fatal, message }
}
