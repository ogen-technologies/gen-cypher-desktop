<script setup lang="ts">
import { computed } from 'vue'
import type { State, NetworkReport } from '../../bridge'
import Icon from '../../Icon.vue'
const props = defineProps<{
  state: State
  network: NetworkReport
  tpmReady: boolean
  tpmTitle: string
  tpmDetail: string
}>()
const rows = computed(() => [
  [
    'ShieldCheck',
    'Accès réseau IP direct',
    props.network.level === 'isolated' ? 'Bloqué pour les processus contrôlés' : props.network.scope,
    props.network.level === 'isolated'
      ? 'Vérifié'
      : props.network.level === 'partial'
        ? 'Partiel'
        : 'Non confirmé',
  ],
  [
    'Shield',
    'WebKitGTK',
    'Contrôle des processus WebKit observés',
    props.network.webkit ? 'Vérifié' : 'Non confirmé',
  ],
  [
    'Shield',
    'Moteur Rust',
    'Filtre réseau et descripteurs du moteur',
    props.network.engine ? 'Vérifié' : 'Non confirmé',
  ],
  [
    'eye',
    'Visionneuse',
    props.state.landlock >= 8
      ? 'Landlock ABI ' + props.state.landlock + ' · Contrôle avant chaque aperçu'
      : 'Landlock ABI 8 requis',
    props.network.viewer
      ? 'Vérifié'
      : props.state.landlock >= 8 && !props.network.viewerFailed
        ? 'À l’ouverture'
        : 'Indisponible',
  ],
  [
    'chip',
    'TPM 2.0',
    props.tpmTitle + ' · ' + props.tpmDetail,
    props.tpmReady ? 'Accès vérifié' : 'Non confirmé',
  ],
  [
    'Shield',
    'Mémoire virtuelle',
    props.state.swap
      ? 'Échange disque désactivé pour ce processus'
      : 'Échange disque possible. Utilisez le lanceur sécurisé.',
    props.state.swap ? 'Vérifié' : 'Non confirmé',
  ],
  [
    'clock',
    props.state.resumeReady ? 'Suspension automatique' : 'Verrouillage automatique',
    props.state.idleSeconds / 60 +
      (props.state.resumeReady
        ? ' minutes sans interaction. La visionneuse se ferme avant la suspension. Un traitement ou un dialogue natif entraîne un verrouillage complet.'
        : ' minutes sans interaction. La visionneuse, le profil et tous les trousseaux se ferment.'),
    'Configuré',
  ],
  ['Fingerprint', 'Mots de passe et schémas', 'Argon2id · 256 Mio · 3 passes · 4 voies', 'Configuré'],
])
</script>
<template>
  <div v-for="[icon, title, value, level] in rows" :key="title" class="row diagnostic">
    <span class="tile"><Icon :name="icon" /></span
    ><span class="grow"
      ><b>{{ title }}</b
      ><small>{{ value }}</small></span
    >
    <span
      class="check"
      :class="{
        success: level === 'Vérifié' || level === 'Accès vérifié',
        warning: ['Non confirmé', 'Indisponible', 'Partiel'].includes(level),
      }"
      ><Icon v-if="level === 'Vérifié' || level === 'Accès vérifié'" name="Check" :size="16" />{{
        level
      }}</span
    >
  </div>
</template>
<style scoped>
.check {
  display: flex;
  align-items: center;
  gap: 6px;
  max-width: 35%;
  font-size: 13px;
  font-weight: 650;
}
.diagnostic small {
  white-space: normal;
  line-height: 1.55;
}
@media (max-width: 520px) {
  .diagnostic {
    flex-wrap: wrap;
  }
  .check {
    margin-left: 50px;
    max-width: none;
  }
}
</style>
