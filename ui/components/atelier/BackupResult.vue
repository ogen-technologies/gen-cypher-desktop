<script setup lang="ts">
import Icon from '../../Icon.vue'
import type { State } from '../../bridge'
defineProps<{ result: NonNullable<State['backupTest']>; open: boolean }>()
</script>
<template>
  <div class="panel test-result" role="status">
    <Icon name="ShieldCheck" class="success" />
    <div>
      <b>Test de récupération réussi</b>
      <small
        >{{ result.recovered }} {{ result.recovered === 1 ? 'clé récupérée' : 'clés récupérées' }} en mémoire.
        {{
          open
            ? result.matching +
              (result.allOpen ? ' dans les trousseaux ouverts.' : ' dans le trousseau actif.')
            : 'Aucun trousseau ouvert pour la comparaison.'
        }}
        Aucune clé ajoutée.</small
      >
    </div>
  </div>
</template>
