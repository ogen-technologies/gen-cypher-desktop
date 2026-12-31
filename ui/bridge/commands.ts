export type BatchMode = 'copy' | 'replace' | 'restore' | 'preview'
export type KeySize = 32 | 64
export type BadgeColor = 'auto' | 'blue' | 'violet' | 'mint' | 'amber' | 'pink' | 'cyan' | 'green' | 'coral'

// Caller-supplied fields. The client attaches the profile, keyring epoch and revision.
export type Intent =
  | {
      op:
        | 'init'
        | 'lock'
        | 'suspend'
        | 'resume'
        | 'disableResume'
        | 'cancel'
        | 'tpmAccess'
        | 'add'
        | 'clear'
        | 'clearClipboard'
        | 'session'
        | 'import'
        | 'testBackup'
        | 'testOpenBackups'
        | 'profileImport'
        | 'profileRemove'
        | 'profileBackup'
        | 'profilePattern'
        | 'libraryRelink'
        | 'closeRing'
    }
  | {
      op:
        | 'open'
        | 'openDesktop'
        | 'select'
        | 'delete'
        | 'profileOpen'
        | 'libraryLink'
        | 'groupRemove'
        | 'remove'
        | 'copyText'
        | 'recover'
      id: string
    }
  | {
      op: 'prepareRingRemoval' | 'prepareLockedRingRemoval' | 'focusRing' | 'openResumable' | 'authorizeResume' | 'confirmRing'
      id: string
      desktop: boolean
    }
  | { op: 'export' | 'libraryAdd'; id?: string }
  | { op: 'new' | 'newDesktop' | 'profileNew' | 'profileRename' | 'groupNew'; name: string }
  | { op: 'generate'; name: string; keyBytes: KeySize }
  | { op: 'setKeyColor' | 'setRingColor'; id: string; color: BadgeColor }
  | { op: 'rename' | 'groupRename'; id: string; name: string }
  | { op: 'librarySave'; ids: string[]; id: string; name: string }
  | { op: 'libraryMove'; ids: string[]; id: string }
  | { op: 'libraryForget' | 'resolveKeys' | 'prepareProfileRemoval'; ids: string[] }
  | { op: 'assignKeys'; mode: 'common'; keyIds: string[] }
  | { op: 'assignKeys'; mode: 'custom' | 'inherit'; ids: string[]; keyIds: string[] }
  | { op: 'prepareBatch'; mode: BatchMode; ids: string[] }

export type Op =
  Intent['op'] | BatchMode | 'executeBatch' | 'commitProfileRemoval' | 'commitRingRemoval' | 'updateBundle'
export function encode(intent: Intent, requestId: number, revision: number, epoch: string, profile?: string) {
  const scoped = [
    'assignKeys',
    'prepareBatch',
    'resolveKeys',
    'copyText',
    'closeRing',
    'authorizeResume',
    'confirmRing',
    'disableResume',
    'delete',
    'prepareRingRemoval',
    'prepareLockedRingRemoval',
    'focusRing',
    'testOpenBackups',
    'setKeyColor',
    'setRingColor',
  ].includes(intent.op)
  const catalog =
    /^(library|group)/.test(intent.op) ||
    ['profileRemove', 'profileRename', 'profilePattern', 'profileBackup', 'recover', 'openResumable'].includes(intent.op)
  return JSON.stringify({
    requestId,
    revision,
    action: {
      ...intent,
      epoch: scoped ? epoch : undefined,
      profile: scoped || catalog ? profile : undefined,
    },
  })
}
