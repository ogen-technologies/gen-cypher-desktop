<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import Icon from '../../Icon.vue'
import type { Intent, State } from '../../bridge'

const props = defineProps<{ state: State; busy: boolean; error: string }>()
defineEmits<{ send: [intent: Intent] }>()
const resume = ref<HTMLButtonElement>()
const remaining = ref(0)
let until = 0
let timer: number | undefined
// Cosmetic countdown only. GTK and the engine enforce the actual deadline.
function tick() {
  remaining.value = Math.max(0, Math.ceil((until - performance.now()) / 1000))
}
watch(
  () => props.state.revision,
  () => {
    until = performance.now() + (props.state.resumeSeconds ?? 0) * 1000
    tick()
  },
  { immediate: true },
)
const clock = computed(() => {
  const seconds = remaining.value
  return Math.floor(seconds / 60) + ' min ' + String(seconds % 60).padStart(2, '0') + ' s'
})
onMounted(() => {
  timer = window.setInterval(tick, 1000)
  resume.value?.focus()
})
onUnmounted(() => window.clearInterval(timer))
</script>
<template>
  <main class="paused-session">
    <section class="panel" aria-labelledby="paused-heading">
      <span class="seal"><Icon name="LockKeyhole" :size="30" /></span>
      <h1 id="paused-heading">Session suspendue</h1>
      <p>Utilisez le schéma de votre profil pour retrouver vos fichiers et vos trousseaux.</p>
      <div class="countdown">
        <Icon name="clock" :size="16" /> Verrouillage complet dans <strong>{{ clock }}</strong>
      </div>
      <p v-if="error" role="alert" class="issueText">
        {{ error }} {{ state.resumeAttempts }} essai{{ state.resumeAttempts === 1 ? '' : 's' }}
        avant le verrouillage complet.
      </p>
      <div class="actions">
        <button ref="resume" class="primary-button" :disabled="busy || !remaining" @click="$emit('send', { op: 'resume' })">
          <Icon name="pattern" />{{ busy ? 'Vérification…' : 'Reprendre avec le schéma' }}
        </button>
        <button class="small-button" aria-keyshortcuts="Control+L" @click="$emit('send', { op: 'lock' })">
          Tout verrouiller
        </button>
      </div>
      <small>Après un verrouillage complet, chaque trousseau exigera son mot de passe.</small>
    </section>
  </main>
</template>
<style scoped>
.paused-session {
  max-width: 550px;
  min-height: calc(100dvh - 82px);
  display: grid;
  align-content: center;
  text-align: center;
}
.panel {
  display: grid;
  justify-items: center;
  gap: 16px;
  padding: clamp(24px, 5vw, 46px);
  background: radial-gradient(ellipse at 50% 0%, #855b281e, transparent 60%), #121d30;
}
.seal, .countdown, .actions {
  display: flex;
  align-items: center;
  justify-content: center;
}
.seal {
  width: 62px;
  height: 62px;
  color: #ffcd8b;
  background: #362d29;
  border: 1px solid #ffc16a44;
  border-radius: 21px;
}
.countdown {
  color: #ffdcaa;
  font-size: 14px;
  font-variant-numeric: tabular-nums;
  gap: 6px;
  flex-wrap: wrap;
}
.actions {
  flex-wrap: wrap;
  gap: 12px;
  margin-top: 8px;
}
</style>
