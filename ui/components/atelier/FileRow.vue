<script setup lang="ts">
import { bytes } from '../../bridge'
import type { WorkFile, WorkState } from '../../bridge'
import Icon from '../../Icon.vue'
import KeyBadge from '../../KeyBadge.vue'
defineProps<{
  f: WorkFile
  selected: boolean
  disabled: boolean
  group: string
  ids: string[]
  status: string
  keyLabel: (id: string) => string
  keyName: (id: string) => string
  match?: WorkState['matches'][string]
  result?: string
}>()
defineEmits<{ toggle: []; inspect: []; copy: []; remove: []; relink: [] }>()
</script>
<template>
  <div class="entry" :class="{ marked: selected }">
    <label class="filelabel">
      <input
        type="checkbox"
        :aria-label="'Sélectionner ' + f.name"
        :checked="selected"
        :disabled="disabled"
        @change="$emit('toggle')"
      />
      <span
        class="file-type"
        :class="{ protected: f.encrypted }"
        :title="f.encrypted ? 'Chiffré' : 'En clair'"
        ><Icon :name="f.encrypted ? 'LockKeyhole' : 'File'" :size="18"
      /></span>
      <span class="grow"
        ><b dir="auto" :title="f.name">{{ f.name }}</b>
        <small :title="group">{{ group }} · {{ bytes(f.size) }}</small>
      </span>
    </label>
    <button
      class="tags"
      aria-haspopup="dialog"
      :title="
        [f.encrypted ? 'Voir les clés du fichier' : 'Personnaliser les clés', ...ids.map(keyLabel)].join(
          ' · ',
        )
      "
      :class="{
        ok: match?.state === 'ready',
        attention:
          f.linked === false ||
          !!f.recovery ||
          !!match?.changed ||
          ['missing', 'error'].includes(match?.state || ''),
      }"
      :aria-label="'Clés de ' + f.name + ' · ' + status"
      :disabled="disabled"
      @click="$emit('inspect')"
    >
      <span v-if="ids.length" class="dots"
        ><KeyBadge v-for="k in ids.slice(0, 4)" :key="k" :fingerprint="k" dot /><span
          v-if="ids.length === 1"
          class="key-name"
          dir="auto"
          >{{ keyName(ids[0]) }}</span
        ><small v-if="ids.length > 4">+{{ ids.length - 4 }}</small></span
      >
      <Icon v-else name="KeyRound" :size="14" />
      {{ status }}
    </button>
    <div class="file-actions">
      <button
        v-if="f.copyable && f.linked !== false && !f.recovery"
        type="button"
        class="icon-button copy-text"
        aria-haspopup="dialog"
        :aria-label="'Copier le texte de ' + f.name"
        :disabled="disabled"
        title="Copier tout le texte · Confirmation requise · Retrait sous 30 s"
        @click="$emit('copy')"
      >
        <Icon name="copy" :size="17" />
      </button>
      <button
        v-if="f.group !== undefined"
        class="icon-button"
        :aria-label="'Relier ' + f.name"
        :disabled="disabled || (!!f.recovery && f.recovery.state !== 'unavailable')"
        :title="f.recovery ? 'Relier la copie chiffrée déplacée' : 'Relier ce fichier'"
        @click="$emit('relink')"
      >
        <Icon name="link" :size="16" />
      </button>
      <button
        v-else
        class="icon-button"
        :aria-label="'Retirer ' + f.name"
        title="Retirer ce fichier de l’Atelier"
        :disabled="disabled"
        @click="$emit('remove')"
      >
        <Icon name="X" :size="16" />
      </button>
    </div>
    <small v-if="(result && !match?.complete) || match?.state === 'error'" class="result">{{
      match?.state === 'error' ? match.detail : result
    }}</small>
  </div>
</template>
