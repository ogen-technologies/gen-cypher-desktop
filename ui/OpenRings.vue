<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import { ringCode, type OpenRing } from './bridge'
import { ringIdentity } from './composables/useOpenRings'
import KeyBadge from './KeyBadge.vue'
import Icon from './Icon.vue'
const props = defineProps<{ rings: OpenRing[]; managed: OpenRing; busy: boolean; browsing: boolean }>()
defineEmits<{ focus: [ring: OpenRing]; close: [] }>()
const strip = ref<HTMLElement>()
watch(
  () => [props.managed, props.browsing] as const,
  async ([current, browsing], before) => {
    if (before && ringIdentity(before[0]) === ringIdentity(current) && browsing === before[1]) return
    await nextTick()
    strip.value?.querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  },
  { immediate: true },
)
</script>
<template>
  <div class="open-catalogs">
    <div class="line wrap">
      <h2>
        <Icon name="unlock" :size="17" />Ouverts dans l’Atelier <span class="count">{{ rings.length }}</span>
      </h2>
      <button v-if="!browsing" class="text-button" :disabled="busy" @click="$emit('close')">
        <Icon name="LockKeyhole" :size="16" />{{
          managed.id === 'temp' ? 'Fermer la session temporaire' : 'Verrouiller ce trousseau'
        }}
      </button>
    </div>
    <div ref="strip" class="ring-strip" role="group" aria-label="Choisir le trousseau à gérer">
      <button
        v-for="r in rings"
        type="button"
        :key="ringIdentity(r)"
        :aria-pressed="!browsing && r === managed"
        :disabled="busy"
        :title="r.name + ' · ' + (r.id === 'temp' ? 'En mémoire' : ringCode(r.id))"
        @click="$emit('focus', r)"
      >
        <KeyBadge ring :size="34" :fingerprint="r.id" :color="r.color" />
        <span
          ><bdi>{{ r.name }}</bdi
          ><small
            >{{
              r.id === 'temp'
                ? 'Temporaire'
                : (r.desktop ? 'Linux' : 'TPM') + ' · ' + r.id.slice(0, 6).toUpperCase()
            }}
            · {{ r.keys.length }} clé{{ r.keys.length > 1 ? 's' : '' }}</small
          ></span
        >
        <Icon
          v-if="r.keys.some((k) => !k.covered)"
          name="CircleAlert"
          class="warning"
          :size="15"
          aria-label="Sauvegarde à vérifier"
        />
        <Icon
          v-else-if="r.keys.length"
          name="ShieldCheck"
          class="success"
          :size="15"
          aria-label="Sauvegarde vérifiée"
        />
      </button>
    </div>
  </div>
</template>
<style lang="scss">
.open-catalogs {
  margin-bottom: 12px;
  min-width: 0;
  .line {
    justify-content: space-between;
    gap: 4px 10px;
  }
  h2 {
    color: #c3d6e9;
    font-size: 15px;
    gap: 8px;
    display: flex;
    align-items: center;
  }
  .text-button {
    font-size: 14px;
    min-height: 37px;
  }
  .ring-strip {
    display: flex;
    gap: 9px;
    overflow-x: auto;
    scrollbar-width: thin;
    padding: 5px 4px 9px;
    margin-inline: -4px;
  }
  .ring-strip button {
    display: flex;
    align-items: center;
    gap: 10px;
    text-align: left;
    min-width: 0;
    flex: 0 0 min(238px, 90%);
    min-height: 62px;
    padding: 9px 13px;
    border-radius: 15px;
    background: #101f31;
    border: 1px solid #769cc93d;
    color: #d9e8fb;
    &:enabled:hover {
      border-color: #81bce7;
    }
    &[aria-pressed='true'] {
      background: linear-gradient(112deg, #183a53, #142b41);
      border-color: #63b4e9;
      color: #eff8ff;
    }
    span {
      display: grid;
      min-width: 0;
      gap: 3px;
      flex: 1;
    }
    bdi,
    small {
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    bdi {
      font-size: 15px;
      font-weight: 650;
    }
    small {
      color: #b4cbe0;
      font-size: 12px;
    }
  }
}
</style>
