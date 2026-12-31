<script setup lang="ts">
import { computed } from 'vue'
import { bytes, type Progress, type WorkFile } from '../../bridge'
const props = defineProps<{
  encrypting: boolean
  progress: Progress | null
  file?: WorkFile
  activity: string
}>()
defineEmits<{ cancel: [] }>()
const phases: Record<string, string> = {
  resolve: 'Identification des clés',
  encrypt: 'Chiffrement',
  decrypt: 'Déchiffrement',
  index: 'Indexation',
  verify: 'Vérification',
  preview: 'Aperçu',
  view: 'Consultation',
  copyText: 'Confirmez la copie dans la fenêtre sécurisée',
  viewerInput: 'Consultation',
  commit: 'Finalisation',
}
const rate = computed(() => {
  const p = props.progress
  if (!p || !['encrypt', 'decrypt', 'verify'].includes(p.phase) || p.ms < 500 || !p.done) return ''
  const speed = (p.done * 1000) / p.ms
  const seconds = Math.ceil((p.total - p.done) / speed)
  const left = seconds >= 60 ? Math.ceil(seconds / 60) + ' min' : seconds + ' s'
  return bytes(speed) + '/s' + (seconds > 0 ? ' · environ ' + left : '')
})
const fraction = computed(() => {
  const p = props.progress
  if (!p) return 0
  if (p.phase === 'commit') return 1
  if (p.phase === 'index') return props.encrypting ? 0.5 : 0
  const ratio = Math.min(1, p.done / (p.total || 1))
  if (p.phase === 'encrypt') return ratio / 2
  if (p.phase === 'verify' && props.encrypting) return (1 + ratio) / 2
  return ratio
})
const remaining = computed(() => {
  const p = props.progress
  if (!p || !props.file || p.count < 2 || p.position < 2 || p.elapsed < 500 || p.processed <= 0) return ''
  // The number of files is a poor proxy for volume in a mixed-size batch.
  const done = p.processed + props.file.size * fraction.value
  if (p.position === p.count && fraction.value >= 1) return ''
  const seconds = Math.ceil(((p.size - done) * p.elapsed) / (1000 * done))
  if (seconds < 1) return ''
  return 'Lot · environ ' + (seconds >= 60 ? Math.ceil(seconds / 60) + ' min' : seconds + ' s') + ' restantes'
})
</script>
<template>
  <div class="processing">
    <small role="status"
      >{{ progress ? phases[progress.phase] : activity }}
      <span v-if="progress?.position">· {{ progress.position }} / {{ progress.count }}</span> ·
      <bdi>{{ file?.name }}</bdi></small
    >
    <progress
      v-if="progress && progress.count > 1"
      aria-label="Progression du lot"
      :max="progress.count"
      :value="progress.position - 1 + fraction"
    />
    <progress aria-label="Étape du fichier" :max="progress?.total || 1" :value="progress?.done" />
    <small v-if="rate">{{ rate }}</small>
    <small v-if="remaining">{{ remaining }}</small>
    <button class="text-button" @click="$emit('cancel')">Annuler</button>
  </div>
</template>
<style scoped>
.processing {
  overflow-wrap: anywhere;
}
.processing small,
.processing progress {
  display: block;
  width: 100%;
  margin: 5px 0;
}
.processing progress + progress {
  height: 5px;
  opacity: 0.75;
}
</style>
