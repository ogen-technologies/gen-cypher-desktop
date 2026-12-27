<script setup lang="ts">
import KeyBadge from './KeyBadge.vue'
import Icon from './Icon.vue'
import { shortId, type Key, type WorkFile } from './bridge'
defineProps<{ files: WorkFile[]; keys: Key[]; selected: string; disabled: boolean }>()
defineEmits<{
  filter: [id: string]
  select: [id: string]
  rename: [key: Key]
  export: [id: string]
  delete: [id: string]
}>()
</script>
<template>
  <ul class="key-list" aria-label="Clés du trousseau">
    <li v-for="k in keys" :key="k.id" :class="{ active: selected === k.id }">
      <button
        class="identity"
        :aria-pressed="selected === k.id"
        :disabled="disabled"
        @click="$emit('select', k.id)"
      >
        <KeyBadge :fingerprint="k.id" />
        <span class="summary">
          <span class="title"
            ><b>{{ k.name }}</b
            ><span class="size">{{ k.bytes }} octets</span></span
          >
          <span class="meta"
            ><code>{{ shortId(k.id) }}</code> · {{ k.bytes * 8 }} bits</span
          >
        </span>
      </button>
      <span class="backup" :class="{ saved: k.covered }">
        <Icon :name="k.covered ? 'ShieldCheck' : 'CircleAlert'" :size="16" />
        {{ k.covered ? 'Sauvegarde vérifiée' : k.saved ? 'À retester' : 'À sauvegarder' }}
      </span>
      <div class="operations">
        <button
          class="icon-button"
          title="Renommer"
          :aria-label="'Renommer ' + k.name"
          :disabled="disabled"
          @click="$emit('rename', k)"
        >
          <Icon name="Pencil" :size="17" />
        </button>
        <button
          class="icon-button"
          title="Exporter"
          :aria-label="'Exporter ' + k.name"
          :disabled="disabled"
          @click="$emit('export', k.id)"
        >
          <Icon name="Download" :size="18" />
        </button>
        <button
          class="icon-button remove"
          title="Supprimer"
          :aria-label="'Supprimer ' + k.name"
          :disabled="disabled"
          @click="$emit('delete', k.id)"
        >
          <Icon name="Trash2" :size="17" />
        </button>
      </div>
      <details v-if="selected === k.id">
        <summary><Icon name="Check" :size="16" />Voir l’identifiant et les fichiers</summary>
        <code>{{
          k.id
            .toUpperCase()
            .match(/.{1,4}/g)
            ?.join(' ')
        }}</code>
        <button class="text-button" :disabled="disabled" @click="$emit('filter', k.id)">
          Fichiers associés · {{ files.filter((f) => f.recorded?.some((r) => r.id === k.id)).length }} dans le
          profil
          <Icon name="ArrowRight" :size="16" />
        </button>
      </details>
    </li>
  </ul>
</template>
<style scoped>
.key-list {
  display: grid;
  gap: 12px;
  padding: 0;
  list-style: none;
  margin: 20px 0;
}
li {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto auto;
  gap: 10px 24px;
  align-items: center;
  padding: 16px 18px;
  border: 1px solid var(--line);
  border-radius: 18px;
  background: #0d1929;
}
li.active {
  background: linear-gradient(115deg, #203b59a6, #101e30);
  border-color: #5a9ada99;
}
.identity,
.operations,
.backup,
summary,
.title {
  display: flex;
  align-items: center;
  gap: 10px;
}
.identity {
  gap: 15px;
  text-align: left;
  width: 100%;
  border-radius: 10px;
}
.identity:disabled {
  opacity: 1;
}
.summary,
.title b {
  min-width: 0;
}
.title b {
  font-size: 16px;
  font-weight: 640;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.size {
  padding: 1px 7px;
  border-radius: 6px;
  white-space: nowrap;
  background: #99cfff19;
  color: #aad8ff;
  font-size: 12px;
}
.meta {
  display: block;
  color: #a6bad2;
  font-size: 13px;
  margin-top: 3px;
}
code {
  font:
    12px/1.6 ui-monospace,
    monospace;
  letter-spacing: 0.03em;
}
.backup {
  font-size: 13px;
  color: #ffce90;
  gap: 7px;
}
.saved {
  color: #7ee1bb;
}
.operations {
  gap: 2px;
}
.remove:hover:enabled {
  color: var(--color-danger);
  background: #ff8c8c0f;
}
summary {
  font-size: 13px;
  color: #93d0ff;
  list-style: none;
  cursor: pointer;
  gap: 6px;
  width: fit-content;
}
details {
  grid-column: 1/-1;
  margin-left: 61px;
}
details code {
  display: block;
  margin: 6px 0;
  user-select: all;
  overflow-wrap: anywhere;
}
@media (max-width: 850px) {
  li {
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 9px;
  }
  .backup {
    grid-area: 2/1/3/-1;
    padding-left: 61px;
  }
}
@media (max-width: 560px) {
  li {
    grid-template-columns: 1fr;
    padding: 14px;
  }
  .backup {
    padding-left: 0;
  }
  .operations {
    justify-content: flex-end;
    grid-row: 4;
  }
  details {
    margin-left: 0;
  }
  .meta {
    font-size: 12px;
  }
  .identity {
    gap: 10px;
  }
}
</style>
