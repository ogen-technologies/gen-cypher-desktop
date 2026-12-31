<script setup lang="ts">
import { computed } from 'vue'
import type { WorkFile, WorkState } from '../../bridge'
import FileRow from './FileRow.vue'
const props = defineProps<{
  listed: WorkFile[]
  checked: string[]
  count: number
  summary: string
  disabled: boolean
  work: WorkState
  groupName: (file: WorkFile) => string
  assigned: (file: WorkFile) => string[]
  status: (file: WorkFile) => string
  keyLabel: (id: string) => string
  keyName: (id: string) => string
}>()
defineEmits<{
  startDrag: [event: PointerEvent, file: WorkFile]
  selectAll: []
  toggle: [id: string]
  inspect: [file: WorkFile]
  copy: [file: WorkFile]
  relink: [id: string]
  remove: [id: string]
}>()
const selected = computed(() => new Set(props.checked))
const all = computed(() => props.listed.length > 0 && props.count === props.listed.length)
</script>
<template>
  <div class="line check-all">
    <label
      ><input
        type="checkbox"
        aria-label="Tout sélectionner"
        :checked="all"
        :indeterminate="!!count && !all"
        :disabled="disabled || !listed.length"
        @change="$emit('selectAll')"
      />{{ count }} sélectionné{{ count > 1 ? 's' : '' }}</label
    >
    <small v-if="count">{{ summary }}</small>
  </div>
  <small v-if="checked.length > count" role="status" class="warning"
    >{{ checked.length - count }}
    {{ checked.length - count === 1 ? 'fichier masqué et exclu' : 'fichiers masqués et exclus' }} du
    traitement.</small
  >
  <div class="rows" role="group" aria-label="Fichiers affichés">
    <p class="empty" v-if="!listed.length">Aucun fichier pour ce filtre.</p>
    <FileRow
      v-for="f in listed"
      :key="f.id"
      :f="f"
      :selected="selected.has(f.id)"
      :disabled="disabled"
      :group="groupName(f)"
      :ids="assigned(f)"
      :key-label="keyLabel"
      :key-name="keyName"
      :status="status(f)"
      :match="work.matches[f.id]"
      :result="work.results[f.id]"
      @pointerdown="$emit('startDrag', $event, f)"
      @inspect="$emit('inspect', f)"
      @copy="$emit('copy', f)"
      @toggle="$emit('toggle', f.id)"
      @relink="$emit('relink', f.id)"
      @remove="$emit('remove', f.id)"
    />
  </div>
</template>
