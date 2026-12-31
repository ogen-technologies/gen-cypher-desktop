import type { Op, KeySize, BatchMode, BadgeColor } from './commands'
export function ringCode(id: string) {
  return (
    id
      .slice(0, 12)
      .toUpperCase()
      .match(/.{1,4}/g)
      ?.join(' ') ?? ''
  )
}
export function shortId(id: string) {
  return (
    id
      .slice(-12)
      .toUpperCase()
      .match(/.{1,4}/g)
      ?.join(' ') ?? ''
  )
}
export interface KeyOrigin {
  label: string
  alias: string
  code: string
}
export interface OpenRing {
  resumeApproved?: boolean
  confirmationRequired?: boolean
  id: string
  name: string
  desktop: boolean
  order?: number
  checksMemoryOnly?: boolean
  color: BadgeColor
  keys: Key[]
}
export interface Key {
  origins?: KeyOrigin[]
  color: BadgeColor
  id: string
  name: string
  bytes: KeySize
  saved: boolean
  tracked?: boolean
  covered: boolean
}
export function needsBackup(key: Key) {
  return !key.covered && !key.saved && !key.tracked
}
export function backupStatus(key: Key) {
  if (key.covered) return 'Sauvegarde vérifiée'
  if (key.tracked) return 'Copie indisponible'
  return key.saved ? 'Déjà sauvegardée' : 'À sauvegarder'
}
export interface WorkFile {
  id: string
  name: string
  size: number
  encrypted: boolean
  copyable?: boolean
  status?: string
  detail?: string
  group?: string
  linked?: boolean
  recovery?: {
    name: string
    state: 'original' | 'both' | 'repair' | 'unavailable'
    keys: Pick<Key, 'id' | 'bytes'>[]
  } | null
  recorded?: Pick<Key, 'id' | 'bytes'>[] | null
}
export interface Library {
  id: string
  name: string
  groups: { id: string; name: string }[]
  files: WorkFile[]
}
export interface Fault {
  code: string
  category: string
  action: string
}
export interface Outcome {
  id: string
  status: 'waiting' | 'done' | 'error' | 'cancelled'
  detail: string
  retry: boolean
  fault: Fault | null
}
export interface Summary {
  mode: BatchMode
  size: number
  processed: number
  elapsed: number
  rows: Outcome[]
}
export interface WorkState {
  epoch: string
  common: string[]
  overrides: Record<string, string[]>
  added: string[]
  savedIds?: Record<string, string>
  matches: Record<
    string,
    {
      state: 'ready' | 'missing' | 'error'
      found: string[]
      required: number
      detail: string
      complete: boolean
      changed?: boolean
    }
  >
  results: Record<string, string>
  summary?: Summary | null
}
export const emptyWork: WorkState = {
  epoch: '',
  common: [],
  overrides: {},
  added: [],
  matches: {},
  results: {},
}
export interface State {
  sessionPhase?: 'locked' | 'unlocked' | 'suspended'
  resumeReady?: boolean
  resumeSeconds?: number
  resumeAttempts?: number
  lockAck?: boolean
  clipboardMs?: number
  revision: number
  fault?: Fault
  idleSeconds: number
  backupTest?: { recovered: number; matching: number; allOpen?: boolean } | null
  work: WorkState
  profile: Library | null
  profiles: string[]
  desktopRings: string[]
  ringColors: { id: string; desktop: boolean; color: BadgeColor }[]
  tpmStatus:
    | 'ready'
    | 'permission'
    | 'relogin'
    | 'blocked'
    | 'restricted'
    | 'absent'
    | 'hidden'
    | 'busy'
    | 'error'
    | 'checking'
  kind: 'state'
  tpm: boolean
  swap: boolean
  landlock: number
  key: string
  ring: OpenRing | null
  otherRings: OpenRing[]
  rings: string[]
  files: WorkFile[]
  message: string
  error: boolean
}
export interface Progress {
  kind: 'progress'
  id: string
  done: number
  total: number
  phase: string
  ms: number
  position: number
  count: number
  processed: number
  size: number
  elapsed: number
}
export interface NetworkReport {
  webkit?: boolean
  engine?: boolean
  viewer?: boolean
  viewerFailed?: boolean
  level: 'checking' | 'isolated' | 'partial' | 'unavailable'
  label: string
  lines: string[]
  scope: string
}
export type Event =
  | { kind: 'network'; report: NetworkReport }
  | { kind: 'tpmRequest'; step: 'pending' | 'refresh' | 'failed' }
  | State
  | Progress
  | { kind: 'busy'; op: Op }
  | { kind: 'locking' }
  | { kind: 'clipboardCleared'; revision: number }
  | { kind: 'notice' | 'fatal'; message: string; error?: boolean; fault?: Fault }
  | { kind: 'item'; id: string; detail: string; status: string; fault?: Fault | null }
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
