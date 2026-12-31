<script setup lang="ts">
import Icon from '../../Icon.vue'
import { type Intent, type OpenRing, type State } from '../../bridge'
import { useResumeScope } from '../../composables/useOpenRings'

const props = defineProps<{ state: State; rings: OpenRing[]; busy: boolean }>()
defineEmits<{ send: [intent: Intent]; profiles: []; security: [] }>()
const { local, approved, pending, temporary } = useResumeScope(() => props.rings)
</script>

<template>
  <template v-if="state.profile || local.length">
    <button
      class="text-button session-mode"
      :class="{ ready: state.resumeReady }"
      :disabled="busy"
      :title="state.resumeReady
        ? 'Reprise par schéma après une suspension. Gérer les autorisations dans Sécurité.'
        : 'Verrouillage complet après 5 min sans activité. Voir les conditions de reprise.'"
      @click="$emit('security')"
    >
      <Icon :name="state.resumeReady ? 'pattern' : 'LockKeyhole'" :size="16" />
      {{ state.resumeReady ? 'Suspension après 5 min' : 'Verrouillage après 5 min' }}
    </button>
    <button
      v-if="state.resumeReady"
      class="small-button accent pause-session"
      :disabled="busy"
      title="Masquer l’Atelier et bloquer l’accès aux clés. Ctrl + L verrouille tout."
      @click="$emit('send', { op: 'suspend' })"
    >
      <Icon name="clock" :size="16" />Suspendre
    </button>
    <template v-else-if="!temporary && local.length">
      <button
        v-if="!state.profile"
        class="small-button pause-session"
        :disabled="busy"
        title="Ouvrir un profil pour configurer la reprise par schéma"
        @click="$emit('profiles')"
      >
        <Icon name="pattern" :size="16" />Reprise par schéma
      </button>
      <button
        v-else-if="local.length === 1 && pending"
        class="small-button accent pause-session"
        :disabled="busy"
        :title="'Autoriser la reprise de « ' + pending.name + ' » avec le schéma de ce profil'"
        @click="$emit('send', { op: 'authorizeResume', id: pending.id, desktop: pending.desktop })"
      >
        <Icon name="pattern" :size="16" />Activer la reprise
      </button>
      <button
        v-else-if="local.length > 1"
        class="small-button accent pause-session"
        :disabled="busy"
        title="Choisir le trousseau à autoriser dans Sécurité"
        @click="$emit('security')"
      >
        <Icon name="pattern" :size="16" />Gérer la reprise · {{ approved }}/{{ local.length }}
      </button>
    </template>
  </template>
</template>
