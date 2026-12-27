<script setup lang="ts">
import { computed } from 'vue'
import { bytes, type Summary, type WorkFile } from '../../bridge'
const props = defineProps<{ summary: Summary; files: WorkFile[]; disabled: boolean }>()
defineEmits<{ retry: [ids: string[]] }>()
const count = (status: string) => props.summary.rows.filter((r) => r.status === status).length
const completed = computed(() => {
  const plural = count('done') > 1 ? 's' : ''
  return props.summary.mode === 'restore' ? 'restauré' + plural : 'chiffré' + plural + ' et vérifié' + plural
})
const filesById = computed(() => new Map(props.files.map((f) => [f.id, f])))
const retry = computed(() =>
  props.summary.rows
    .filter((r) => {
      const f = filesById.value.get(r.id)
      return (
        r.status === 'error' &&
        r.retry &&
        f &&
        !f.recovery &&
        f.linked !== false &&
        f.encrypted === (props.summary.mode === 'restore')
      )
    })
    .map((r) => r.id),
)
</script>
<template>
  <details class="panel recap">
    <summary>
      <b role="status"
        >{{ summary.mode === 'restore' ? 'Restauration' : 'Chiffrement' }} · {{ count('done') }} /
        {{ summary.rows.length }} {{ completed }}</b
      >
      <span v-if="count('error')" class="issueText">{{ count('error') }} en échec</span>
      <span v-if="count('cancelled')" class="warning"
        >{{ count('cancelled') }} interrompu{{ count('cancelled') > 1 ? 's' : '' }}</span
      >
      <span v-if="count('waiting')"
        >{{ count('waiting') }} non traité{{ count('waiting') > 1 ? 's' : '' }}</span
      >
      <small
        >{{ bytes(summary.processed) }} traités ·
        {{ (summary.elapsed / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 1 }) }} s ·
        Détails</small
      >
    </summary>
    <ul>
      <li v-for="r in summary.rows" :key="r.id">
        <bdi>{{ filesById.get(r.id)?.name ?? 'Référence retirée' }}</bdi> · {{ r.detail }}
        <small v-if="r.fault"> · {{ r.fault.code }}</small>
      </li>
    </ul>
    <button v-if="retry.length" :disabled="disabled" class="small-button" @click="$emit('retry', retry)">
      Resélectionner les échecs ({{ retry.length }})
    </button>
  </details>
</template>
<style scoped>
.recap {
  padding: 14px 18px;
  font-size: 14px;
  margin-bottom: 12px;
  overflow-wrap: anywhere;
}
summary {
  cursor: pointer;
  line-height: 1.8;
}
summary > * {
  margin-right: 16px;
}
li {
  margin: 6px 0;
}
ul {
  max-height: 200px;
  overflow: auto;
}
</style>
