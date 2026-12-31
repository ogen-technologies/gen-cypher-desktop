import { onMounted, onBeforeUnmount, ref, shallowRef, computed } from 'vue'
import { encode, type Intent, type Op } from './commands'
import { emptyWork, type State, type NetworkReport, type Progress, type Event } from './events'
function hasPrivateWorkspace(e: State) {
  const w = e.work
  return !!(
    e.ring || e.otherRings?.length || e.clipboardMs || e.profile || e.files.length || e.key || e.backupTest ||
    w?.epoch || w?.summary || w?.common?.length || w?.added?.length ||
    [w?.matches, w?.results, w?.overrides, w?.savedIds].some((map) => map && Object.keys(map).length)
  )
}

export function useEngine() {
  const initial: State = {
    kind: 'state',
    tpm: false,
    tpmStatus: 'checking',
    desktopRings: [],
    ringColors: [],
    profile: null,
    profiles: [],
    swap: false,
    landlock: 0,
    revision: 0,
    idleSeconds: 300,
    key: '',
    ring: null,
    otherRings: [],
    rings: [],
    files: [],
    work: emptyWork,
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
  // The external authorization can finish during a lock or another operation.
  // Only an engine snapshot can establish access, never the polkit exit status.
  const tpmRequest = ref<'pending' | 'queued' | 'refresh' | ''>('')
  const tpmStatus = computed(() => {
    if (tpmRequest.value === 'pending') return 'authorizing'
    if (tpmRequest.value) return 'checking'
    return state.value.tpmStatus
  })
  function refreshTpm() {
    tpmRequest.value = busy.value ? 'queued' : 'refresh'
    if (!busy.value) send({ op: 'init' })
  }
  const notice = ref(''),
    error = ref(false),
    fatal = ref(false)
  const key = computed(() => state.value.ring?.keys.find((k) => k.id === state.value.key))
  const temporary = computed(() => state.value.ring?.id === 'temp')
  let afterSession: Intent | undefined
  // Covers the window before GTK reports busy, including native dialogs.
  let pending = ''
  let serial = 0
  let locking = false
  let timer: number | undefined
  let clipboardTimer: number | undefined
  function retireCopy(revision: number) {
    if (revision !== state.value.revision || !state.value.clipboardMs) return
    window.clearTimeout(clipboardTimer)
    state.value = { ...state.value, clipboardMs: 0 }
  }
  function message(text: string, issue = false, persistent = false) {
    window.clearTimeout(timer)
    notice.value = text
    error.value = issue
    if (!issue && !persistent) timer = window.setTimeout(() => (notice.value = ''), 3400)
  }
  function send(intent: Intent) {
    if (state.value.sessionPhase === 'suspended' && !['init', 'resume', 'lock'].includes(intent.op)) return
    if (fatal.value || (locking && intent.op !== 'lock') || (busy.value && intent.op !== 'cancel' && intent.op !== 'lock')) return
    const engine = window.webkit?.messageHandlers?.genCypherDesktop
    if (!engine) {
      if (intent.op !== 'init')
        message('Ouvrez Gen-Cypher Desktop sur votre bureau Linux pour utiliser cette commande.', true)
      return
    }
    if (!state.value.ring && (intent.op === 'import' || intent.op === 'generate')) {
      if (afterSession) return
      afterSession = intent
      intent = { op: 'session' }
    }
    const signature = JSON.stringify(intent)
    if (intent.op !== 'lock' && intent.op !== 'cancel') {
      if (pending === signature) return
      pending = signature
    }
    message('')
    if (intent.op === 'assignKeys') busy.value = intent.op
    const s = state.value
    engine.postMessage(encode(intent, ++serial, s.revision, s.work.epoch, s.profile?.id))
  }
  onMounted(() => {
    window.genCypherDesktopReceive = (e) => {
      if (fatal.value) return
      if (
        locking &&
        e.kind !== 'fatal' &&
        e.kind !== 'network' &&
        e.kind !== 'tpmRequest' &&
        !(e.kind === 'state' && e.lockAck)
      )
        return
      if (e.kind === 'state') {
        if (e.sessionPhase === 'suspended' &&
          (e.rings?.length || e.desktopRings?.length || e.ringColors?.length || e.profiles?.length)) return
        if (state.value.revision > 0 && !(e.revision > state.value.revision)) return
        if (
          (e.lockAck || e.sessionPhase === 'suspended') &&
          (e.sessionPhase === 'unlocked' || e.resumeReady || hasPrivateWorkspace(e))
        )
          return
      }
      if (['locking', 'state', 'notice', 'fatal', 'tpmRequest'].includes(e.kind)) pending = ''
      switch (e.kind) {
        case 'tpmRequest':
          if (fatal.value) break
          if (e.step === 'pending') tpmRequest.value = 'pending'
          else if (e.step === 'refresh') refreshTpm()
          else {
            tpmRequest.value = ''
            message(
              'Autorisation annulée, refusée ou indisponible. Vérifiez le service polkit si le problème persiste.',
              true,
            )
          }
          break
        case 'network':
          if (!fatal.value) network.value = e.report
          break
        case 'clipboardCleared':
          retireCopy(e.revision)
          break
        case 'locking':
          window.clearTimeout(clipboardTimer)
          locking = true
          state.value = { ...initial, revision: state.value.revision }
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
          window.clearTimeout(clipboardTimer)
          tpmRequest.value = ''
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
          state.value = { ...state.value, fault: e.fault, backupTest: null }
          if (busy.value === 'assignKeys') busy.value = ''
          if (tpmRequest.value === 'refresh' && !busy.value) tpmRequest.value = ''
          afterSession = undefined
          message(e.message, e.error)
          break
        case 'state': {
          const hasReport =
            e.work?.summary && ['replace', 'copy', 'restore', 'executeBatch'].includes(busy.value)
          locking = false
          state.value = { ...initial, ...e, work: e.lockAck ? emptyWork : (e.work ?? emptyWork) }
          // A long operation can delay the owner's withdrawal event.
          // Only a new engine snapshot can extend the displayed lifetime.
          window.clearTimeout(clipboardTimer)
          if (e.clipboardMs && e.clipboardMs > 0) {
            const revision = state.value.revision
            clipboardTimer = window.setTimeout(() => retireCopy(revision), e.clipboardMs)
          }
          if (tpmRequest.value === 'refresh') tpmRequest.value = ''
          busy.value = ''
          progress.value = null
          message(hasReport && !e.error ? '' : e.message, e.error, e.lockAck && e.sessionPhase === 'locked')
          const next = afterSession
          afterSession = undefined
          if (next && !e.lockAck && e.ring?.id === 'temp' && !e.error) send(next)
          else if (tpmRequest.value === 'queued') refreshTpm()
          break
        }
      }
    }
    send({ op: 'init' })
  })
  onBeforeUnmount(() => {
    delete window.genCypherDesktopReceive
    window.clearTimeout(clipboardTimer)
    window.clearTimeout(timer)
  })
  return { state, network, tpmStatus, send, progress, busy, key, temporary, notice, error, fatal, message }
}
