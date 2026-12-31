<script setup lang="ts">
import Icon from '../../Icon.vue'
import KeyBadge from '../../KeyBadge.vue'
import { ringCode, type Intent, type OpenRing, type State } from '../../bridge'
import { ringIdentity, useResumeScope } from '../../composables/useOpenRings'

const props = defineProps<{ state: State; rings: OpenRing[]; busy: boolean }>()
const emit = defineEmits<{ send: [intent: Intent]; profiles: []; rings: [] }>()
const { local, temporary, approved, restricted } = useResumeScope(() => props.rings)
function disable() {
  emit('send', { op: 'disableResume' })
}
</script>
<template>
  <section class="panel padded session-policy" aria-labelledby="session-title">
    <div class="line wrap">
      <h2 id="session-title"><Icon name="pattern" />Reprise par schéma</h2>
      <span :class="state.resumeReady ? 'success' : 'muted'" role="status">
        {{ state.resumeReady ? 'Activée pour cette session' : 'Verrouillage strict' }}
      </span>
    </div>
    <p>
      Après 5 min sans activité, {{ state.resumeReady ? 'votre session sera suspendue' : 'tout sera verrouillé' }}.
      La reprise nécessite un profil et votre autorisation pour chaque trousseau ouvert.
    </p>
    <p v-if="temporary" class="warning">
      Un trousseau temporaire empêche la reprise. Sauvegardez ses clés avant de le fermer.
    </p>
    <div v-if="!state.profile || !local.length" class="buttons">
      <button v-if="!state.profile" class="small-button accent" :disabled="busy" @click="$emit('profiles')">
        <Icon name="pattern" />Choisir un profil
      </button>
      <button v-else class="small-button accent" :disabled="busy" @click="$emit('rings')">
        <Icon name="KeyRound" />Ouvrir un trousseau
      </button>
    </div>
    <template v-else>
      <p class="scope">
        Profil <bdi>{{ state.profile.name }}</bdi> · {{ approved }} sur {{ local.length }}
        {{ local.length === 1 ? 'trousseau autorisé' : 'trousseaux autorisés' }}
      </p>
      <p v-if="restricted" class="warning">
        Après la reprise, l’application vous demandera le mot de passe du trousseau au moment d’exporter
        ou de supprimer. Pour exporter le profil, changer son schéma ou le supprimer, confirmez chaque trousseau repris.
      </p>
      <div v-for="r in local" :key="ringIdentity(r)" class="row wrap">
        <KeyBadge ring :size="40" :fingerprint="r.id" :color="r.color" />
        <span class="grow">
          <bdi>{{ r.name }}</bdi>
          <small>{{ r.desktop ? 'Linux' : 'TPM 2.0' }} · {{ ringCode(r.id) }}</small>
        </span>
        <span v-if="r.resumeApproved" class="success">Autorisé</span>
        <span v-else class="muted">Mode strict</span>
        <button
          v-if="!r.resumeApproved"
          class="small-button accent"
          :aria-label="'Autoriser la reprise de ' + r.name"
          :disabled="busy"
          @click="$emit('send', { op: 'authorizeResume', id: r.id, desktop: r.desktop })"
        >
          Autoriser
        </button>
        <button
          v-if="r.confirmationRequired"
          class="small-button"
          :aria-label="'Confirmer le mot de passe de ' + r.name"
          :disabled="busy"
          @click="$emit('send', { op: 'confirmRing', id: r.id, desktop: r.desktop })"
        >
          Confirmer le mot de passe
        </button>
      </div>
      <div v-if="approved" class="buttons">
        <button v-if="state.resumeReady" class="primary-button" :disabled="busy" @click="$emit('send', { op: 'suspend' })">
          <Icon name="clock" />Suspendre maintenant
        </button>
        <button class="small-button" :disabled="busy" @click="disable">Désactiver la reprise</button>
        <button class="text-button" @click="$emit('send', { op: 'lock' })">
          <Icon name="LockKeyhole" :size="16" />Tout verrouiller
        </button>
      </div>
    </template>
    <p class="details">
      Verrouillage complet après 30 min d’inactivité, 4 h depuis la première autorisation ou 3 erreurs de schéma.
      <kbd>Ctrl + L</kbd>, la mise en veille et le verrouillage du bureau mettent fin à la reprise.
    </p>
  </section>
</template>
<style scoped>
.session-policy {
  margin-bottom: 22px;
}
.line, .success, .muted, .details {
  font-size: 14px;
}
.muted, .details {
  color: var(--muted);
}
.scope, .grow {
  overflow-wrap: anywhere;
}
.scope {
  color: var(--action-label);
}
.row .grow {
  flex: 1 1 190px;
}
.row small {
  white-space: normal;
}
.details {
  border-top: 1px solid var(--line);
  padding-top: 16px;
}
kbd {
  white-space: nowrap;
}
</style>
