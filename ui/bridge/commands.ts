export type BatchMode = 'copy' | 'replace' | 'restore' | 'preview'
export type KeySize = 32 | 64

// Caller-supplied fields. The client attaches the profile, keyring epoch and revision.
export type Intent =
  | {
      op:
        | 'init'
        | 'lock'
        | 'cancel'
        | 'tpmAccess'
        | 'add'
        | 'clear'
        | 'session'
        | 'import'
        | 'testBackup'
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
        | 'recover'
      id: string
    }
  | { op: 'export' | 'libraryAdd'; id?: string }
  | { op: 'new' | 'newDesktop' | 'profileNew' | 'profileRename' | 'groupNew'; name: string }
  | { op: 'generate'; name: string; keyBytes: KeySize }
  | { op: 'rename' | 'groupRename'; id: string; name: string }
  | { op: 'librarySave'; ids: string[]; id: string; name: string }
  | { op: 'libraryMove'; ids: string[]; id: string }
  | { op: 'libraryForget' | 'resolveKeys'; ids: string[] }
  | { op: 'assignKeys'; mode: 'common'; keyIds: string[] }
  | { op: 'assignKeys'; mode: 'custom' | 'inherit'; ids: string[]; keyIds: string[] }
  | { op: 'prepareBatch'; mode: BatchMode; ids: string[] }

export type Op = Intent['op'] | BatchMode | 'executeBatch'
export function encode(intent: Intent, requestId: number, revision: number, epoch: string, profile?: string) {
  const scoped = ['assignKeys', 'prepareBatch', 'resolveKeys', 'closeRing'].includes(intent.op)
  const catalog =
    /^(library|group)/.test(intent.op) ||
    ['profileRemove', 'profileRename', 'profilePattern', 'profileBackup', 'recover'].includes(intent.op)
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
