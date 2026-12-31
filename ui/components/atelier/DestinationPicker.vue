<script setup lang="ts">
import { computed } from 'vue'
import Icon from '../../Icon.vue'
import type { BatchMode } from '../../bridge'
const props = defineProps<{ decrypt: boolean; count: number; disabled: boolean }>()
const mode = defineModel<BatchMode | null>({ required: true })
const choices = computed(() =>
  props.decrypt
    ? ([
        { id: 'preview', text: 'Consulter en mémoire', hint: 'Un fichier, sans copie en clair' },
        { id: 'restore', text: 'Restaurer une copie', hint: 'Écrire en clair dans un dossier choisi' },
      ] as const)
    : ([
        { id: 'copy', text: 'Créer une copie chiffrée', hint: 'Conserver l’original en clair' },
        {
          id: 'replace',
          text: 'Remplacer les originaux',
          hint: 'Supprimer les originaux après vérification',
        },
      ] as const),
)
</script>
<template>
  <div class="destination">
    <h2><Icon :name="decrypt ? 'eye' : 'folder'" />{{ decrypt ? 'Ouverture' : 'Destination' }}</h2>
    <div class="radios" role="radiogroup" :aria-label="decrypt ? 'Ouverture' : 'Destination'">
      <label v-for="option in choices" :key="option.id">
        <input
          type="radio"
          name="destination"
          :value="option.id"
          v-model="mode"
          :disabled="disabled || (option.id === 'preview' && count > 1)"
        />
        <span
          ><b>{{ option.text }}</b
          ><small>{{ option.hint }}</small></span
        >
      </label>
    </div>
    <small v-if="mode === 'replace'" class="warning"
      >Le nom du fichier reste visible. Une suppression ne garantit pas l’effacement physique.</small
    >
  </div>
</template>
<style scoped>
.destination {
  margin-top: auto;
  border-top: 1px solid var(--line);
  padding: 12px 0 4px;
}
.radios {
  gap: 7px;
  margin-top: 10px;
}
.radios label {
  min-height: 54px;
  padding: 8px 10px;
  gap: 9px;
  font-size: 14px;
}
.radios small {
  font-size: 12px;
  line-height: 1.35;
  white-space: normal;
}
.warning {
  display: block;
  margin: 7px 0 2px;
  line-height: 1.45;
}
@media (min-width: 791px) and (max-height: 820px) {
  .destination {
    padding: 7px 0 2px;
  }
  .radios {
    margin-top: 6px;
    gap: 5px;
  }
  .radios label {
    min-height: 48px;
    padding: 6px 9px;
  }
  .warning {
    font-size: 12px;
    line-height: 1.35;
    margin-top: 5px;
  }
}
</style>
