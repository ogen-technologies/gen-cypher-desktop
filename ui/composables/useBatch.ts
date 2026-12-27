import { computed, ref, watch, type ComputedRef } from 'vue'
import type { BatchMode, WorkFile, WorkState, Key, Op } from '../bridge'

export function useBatch(input: {
  eligible: ComputedRef<WorkFile[]>
  decrypt: { value: boolean }
  work: ComputedRef<WorkState>
  keyMap: ComputedRef<Map<string, Key>>
  assigned: (f: WorkFile) => string[]
  busy: () => Op | ''
  open: () => boolean
}) {
  const { eligible, decrypt, work, keyMap, assigned } = input
  const targets = computed(() => eligible.value.map((f) => f.id))
  const mode = ref<BatchMode | null>(null)
  const used = computed(() => [...new Set(eligible.value.flatMap(assigned))])
  const missingBackup = computed(() => used.value.filter((k) => !keyMap.value.get(k)?.covered).length)
  // A change of per-file key assignments also changes what is authorized.
  // Refreshing backup evidence alone must leave the current choice intact.
  const scope = computed(() =>
    eligible.value.map((f) => (decrypt.value ? f.id : [f.id, ...assigned(f)].join(':'))).join(','),
  )
  watch([() => decrypt.value, scope, () => work.value.epoch], () => {
    mode.value = decrypt.value && targets.value.length <= 1 ? 'preview' : null
  })
  const reason = computed(() => {
    if (!eligible.value.length) return 'Sélectionnez un fichier dans ce mode.'
    if (eligible.value.length > 256) return 'Sélectionnez au maximum 256 fichiers.'
    if (!input.open()) return 'Ouvrez un trousseau ou importez une sauvegarde.'
    if (eligible.value.some((f) => f.recovery)) return 'Examinez le traitement interrompu avant de continuer.'
    if (eligible.value.some((f) => f.linked === false)) return 'Reliez les fichiers au profil.'
    if (eligible.value.some((f) => work.value.matches[f.id]?.changed))
      return 'Fichier déplacé ou modifié. Reliez-le au profil ou ajoutez-le à nouveau.'
    if (eligible.value.some((f) => !f.encrypted && !assigned(f).length))
      return 'Choisissez les clés du lot et vérifiez les exceptions.'
    if (decrypt.value && eligible.value.some((f) => work.value.matches[f.id]?.state === 'missing'))
      return 'Clé manquante ou fichier altéré. Importez une sauvegarde ou changez de trousseau.'
    if (decrypt.value && eligible.value.some((f) => work.value.matches[f.id]?.state !== 'ready'))
      return 'Authentifiez toutes les clés requises pour ce lot.'
    if (!mode.value)
      return decrypt.value
        ? 'Choisissez explicitement la restauration en clair ou un seul fichier à consulter.'
        : 'Choisissez une destination.'
    if (mode.value === 'replace' && missingBackup.value)
      return 'Sauvegardez ou testez les clés requises avant le remplacement.'
    if (mode.value === 'preview' && targets.value.length !== 1)
      return 'Sélectionnez un seul fichier à consulter.'
    return ''
  })
  const ready = computed(() => !input.busy() && !reason.value)
  const label = computed(() =>
    mode.value
      ? {
          copy: 'Créer une copie chiffrée',
          replace: 'Remplacer les originaux',
          restore: 'Restaurer en clair',
          preview: 'Consulter',
        }[mode.value]
      : decrypt.value
        ? 'Choisir l’ouverture'
        : 'Choisir la destination',
  )
  return { targets, used, mode, missingBackup, reason, ready, label }
}
