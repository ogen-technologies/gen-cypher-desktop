<script setup lang="ts">
import { computed } from 'vue'
import { needsBackup, type Key } from './bridge'
import Icon from './Icon.vue'

const props = defineProps<{ keys: Key[]; busy: boolean; temporary: boolean }>()
defineEmits<{ create: []; import: []; export: []; test: []; refresh: [] }>()
// Coverage is current evidence from the engine. A saved flag alone is historical.
const needsExport = computed(() => props.keys.filter(needsBackup).length)
const missing = computed(() => props.keys.filter((k) => k.tracked && !k.covered).length)
const historical = computed(() => props.keys.filter((k) => k.saved && !k.tracked && !k.covered).length)
const priority = computed(() => {
  if (!props.keys.length) return 'create'
  if (needsExport.value) return 'export'
  return missing.value ? 'refresh' : 'atelier'
})
const summary = computed(() => {
  const count = needsExport.value || missing.value || historical.value || props.keys.length
  const subject = count + (count > 1 ? ' clés' : ' clé')
  if (needsExport.value) return subject + ' à sauvegarder'
  if (missing.value) return 'Sauvegarde indisponible pour ' + subject
  if (historical.value) return subject + (count > 1 ? ' déjà sauvegardées' : ' déjà sauvegardée')
  return count > 1 ? 'Toutes les clés sont sauvegardées' : 'Sauvegarde vérifiée'
})
</script>
<template>
  <div class="keyring-actions">
    <div
      v-if="keys.length"
      class="backup-plan"
      :class="{
        verified: priority === 'atelier' && !historical,
        historical: priority === 'atelier' && historical,
      }"
    >
      <Icon
        :name="needsExport ? 'CircleAlert' : historical || missing ? 'clock' : 'ShieldCheck'"
        :size="21"
      />
      <div role="status">
        <b>{{ summary }}</b>
        <small v-if="needsExport"
          >Pour mettre à jour votre sauvegarde, sélectionnez le fichier .kring existant.</small
        >
        <small v-else-if="missing && temporary">Rebranchez le support puis testez votre sauvegarde.</small>
        <small v-else-if="missing">Rebranchez le support et revérifiez. Testez les copies déplacées.</small>
        <small v-else-if="historical"
          >Testez l’export existant une fois pour activer la vérification automatique.</small
        >
        <small v-else>Une copie vérifiée est disponible pour chaque clé.</small>
      </div>
      <div class="plan-controls">
        <button
          v-if="missing && !temporary"
          :class="priority === 'refresh' ? 'primary-button' : 'small-button'"
          :disabled="busy"
          @click="$emit('refresh')"
        >
          <Icon name="ShieldCheck" :size="17" />Revérifier les copies
        </button>
        <button
          :class="temporary && priority === 'refresh' ? 'primary-button' : 'small-button'"
          :disabled="busy"
          @click="$emit('test')"
        >
          <Icon name="ShieldCheck" :size="17" />Tester ma sauvegarde
        </button>
        <button
          :class="priority === 'export' ? 'primary-button' : 'small-button'"
          :disabled="busy"
          title="Créer une sauvegarde .kring ou mettre à jour un export existant"
          @click="$emit('export')"
        >
          <Icon name="Download" :size="17" />Exporter le trousseau
        </button>
      </div>
    </div>
    <div class="line wrap manage-keys">
      <h2>
        <Icon name="KeyRound" />{{
          keys.length ? keys.length + (keys.length > 1 ? ' clés' : ' clé') : 'Aucune clé'
        }}
      </h2>
      <div class="buttons">
        <button
          :class="priority === 'create' ? 'primary-button' : 'small-button'"
          :disabled="busy"
          @click="$emit('create')"
        >
          <Icon name="Plus" :size="17" />Créer une clé
        </button>
        <button class="small-button" :disabled="busy" @click="$emit('import')">
          <Icon name="upload" :size="17" />Importer
        </button>
      </div>
    </div>
    <div v-if="!keys.length" class="empty">
      {{ temporary ? 'Créez une clé temporaire' : 'Créez votre première clé' }} ou importez une sauvegarde
      .kkey ou .kring.
    </div>
  </div>
</template>
<style lang="scss">
.keyring-actions {
  .backup-plan {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    margin-top: 20px;
    padding: 15px 16px;
    border-radius: 16px;
    background: #e7af4c0c;
    border: 1px solid #ffc67840;
    color: #ffd297;
    &.historical {
      color: #b6dafe;
      background: #75baf609;
      border-color: #75baf63a;
    }
    &.verified {
      color: #91e6c8;
      background: #54deac0b;
      border-color: #6dddbe47;
    }
    b {
      font-size: 15px;
      font-weight: 650;
    }
    small {
      display: block;
      color: #c4d2e6;
      line-height: 1.45;
      margin-top: 3px;
      font-size: 13px;
    }
    .plan-controls {
      display: flex;
      flex-wrap: wrap;
      gap: 9px;
      color: var(--fg);
    }
    button {
      padding-inline: 15px;
      min-height: 42px;
      gap: 7px;
      font-size: 14px;
    }
    @media (max-width: 965px) {
      grid-template-columns: auto minmax(0, 1fr);
      .plan-controls {
        grid-column: 1/-1;
      }
    }
    @media (max-width: 575px) {
      padding: 12px;
      align-items: start;
      gap: 9px;
      button {
        flex: 1 1 100%;
        padding-inline: 8px;
      }
    }
  }
}
</style>
