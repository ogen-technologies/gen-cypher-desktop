<script setup lang="ts">
import { computed } from 'vue'
import BadgeButton from './BadgeButton.vue'
import type { BadgeTarget } from './badgeColors'
import Icon from './Icon.vue'
import { backupStatus, needsBackup, shortId, type Key, type WorkFile } from './bridge'
import { useKeySearch } from './composables/useKeySearch'

const props = defineProps<{ files: WorkFile[]; keys: Key[]; selected: string; disabled: boolean }>()
const emit = defineEmits<{
  filter: [id: string]
  rename: [key: Key]
  color: [target: BadgeTarget]
  export: [id: string]
  delete: [id: string]
}>()
const { term, searchable, matches, visible, remaining, more } = useKeySearch(() => props.keys)
const references = computed(() => {
  const count = new Map<string, number>()
  for (const file of props.files) {
    for (const ref of file.recorded ?? []) count.set(ref.id, (count.get(ref.id) ?? 0) + 1)
  }
  return count
})
</script>
<template>
  <div class="key-management">
    <div v-if="searchable" class="search">
      <input
        v-model="term"
        type="search"
        class="field"
        placeholder="Nom ou identifiant"
        aria-label="Rechercher dans le trousseau"
        autocomplete="off"
        spellcheck="false"
      />
      <small role="status">{{ matches.length }} sur {{ keys.length }}</small>
    </div>
    <ul class="key-list" aria-label="Clés du trousseau">
      <li v-for="k in visible" :key="k.id" :class="{ active: selected === k.id }">
        <div class="identity">
          <BadgeButton
            :id="k.id"
            :name="k.name"
            :color="k.color"
            :disabled="disabled"
            @edit="$emit('color', $event)"
          />
          <details name="key-details">
            <summary class="select-key" :title="'Identifiant et fichiers de ' + k.name">
              <span class="summary">
                <span class="title">
                  <b dir="auto">{{ k.name }}</b>
                  <span class="size">{{ k.bytes }} octets</span>
                </span>
                <span class="meta"
                  ><span>{{ shortId(k.id) }}</span> · {{ k.bytes * 8 }} bits</span
                >
              </span>
              <Icon name="ChevronDown" :size="17" />
            </summary>
            <div class="details">
              <small>Identifiant complet</small>
              <code>{{
                k.id
                  .toUpperCase()
                  .match(/.{1,4}/g)
                  ?.join(' ')
              }}</code>
              <button class="text-button" :disabled="disabled" @click="emit('filter', k.id)">
                Filtrer les fichiers dans l’Atelier
                <Icon name="ArrowRight" :size="16" />
              </button>
              <small v-if="references.has(k.id)" class="reference-count">
                {{ references.get(k.id) }}
                {{ references.get(k.id) === 1 ? 'référence enregistrée' : 'références enregistrées' }} dans le
                profil.
              </small>
            </div>
          </details>
        </div>
        <span
          class="backup"
          :class="{ saved: k.covered, pending: k.saved && !k.covered }"
          :title="
            k.covered
              ? 'Sauvegarde vérifiée dans cette session'
              : k.saved
                ? k.tracked
                  ? 'Rebranchez le support puis revérifiez. Si le fichier a changé de place, testez-le à nouveau.'
                  : 'Un export existe. Testez-le une fois pour activer la vérification automatique.'
                : 'Exportez cette clé ou le trousseau entier.'
          "
        >
          <Icon :name="k.covered ? 'ShieldCheck' : k.saved ? 'clock' : 'CircleAlert'" :size="17" />
          {{ backupStatus(k) }}
        </span>
        <div class="operations">
          <button
            class="icon-button"
            title="Renommer"
            :aria-label="'Renommer ' + k.name"
            :aria-description="shortId(k.id)"
            :disabled="disabled"
            @click="emit('rename', k)"
          >
            <Icon name="Pencil" :size="17" />
          </button>
          <button
            class="icon-button"
            :class="{ suggested: needsBackup(k) }"
            title="Exporter cette clé (.kkey)"
            :aria-label="'Exporter ' + k.name"
            :aria-description="shortId(k.id)"
            :disabled="disabled"
            @click="emit('export', k.id)"
          >
            <Icon name="Download" :size="18" />
          </button>
          <button
            class="icon-button remove"
            title="Supprimer"
            :aria-label="'Supprimer ' + k.name"
            :aria-description="shortId(k.id)"
            :disabled="disabled"
            @click="emit('delete', k.id)"
          >
            <Icon name="Trash2" :size="17" />
          </button>
        </div>
      </li>
    </ul>
    <p v-if="!visible.length" class="empty">Aucune clé correspondante.</p>
    <button class="text-button more" v-if="remaining" @click="more">Afficher plus ({{ remaining }})</button>
  </div>
</template>
<style lang="scss">
.key-management {
  .search,
  .identity,
  .operations,
  .backup,
  summary,
  .title {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .search {
    margin-top: 16px;
    flex-wrap: wrap;
    input {
      flex: 1 1 145px;
      min-width: 0;
      max-width: 385px;
    }
    small {
      color: #c5d6ec;
    }
  }
  .key-list {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    padding: 0;
    list-style: none;
    margin: 14px 0 0;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 12.5rem auto;
    gap: 10px 24px;
    align-items: start;
    padding: 15px 18px;
    border: 1px solid var(--line);
    border-radius: 17px;
    background: #0d1929;
    &:has(summary:hover),
    &:focus-within {
      border-color: #6099cbb3;
    }
    &:has(details[open]) {
      background: linear-gradient(115deg, #203b59a6, #101e30);
      border-color: #5a9ada99;
    }
  }
  .identity {
    align-items: start;
    gap: 15px;
    min-width: 0;
  }
  details {
    flex: 1;
    min-width: 0;
  }
  summary {
    min-height: 46px;
    text-align: left;
    border-radius: 10px;
    list-style: none;
    cursor: pointer;
    justify-content: space-between;
    &::-webkit-details-marker {
      display: none;
    }
    > svg {
      color: #9dcaf3;
    }
  }
  details[open] summary > svg {
    transform: rotate(180deg);
  }
  .summary {
    min-width: 0;
  }
  .title {
    flex-wrap: wrap;
    row-gap: 4px;
    b {
      font-size: 16px;
      font-weight: 650;
      overflow-wrap: anywhere;
      min-width: 0;
    }
  }
  .size {
    padding: 1px 7px;
    border-radius: 6px;
    white-space: nowrap;
    background: #99cfff19;
    color: #badfff;
    font-size: 12px;
  }
  .meta {
    display: block;
    color: #abc0d8;
    font-size: 13px;
    margin-top: 3px;
  }
  code,
  .meta span {
    font:
      13px/1.5 ui-monospace,
      monospace;
    letter-spacing: 0.03em;
    color: #d3e6fb;
  }
  .backup {
    width: fit-content;
    align-self: start;
    margin-top: 6px;
    gap: 7px;
    font-size: 14px;
    font-weight: 570;
    padding: 6px 11px;
    border-radius: 30px;
    border: 1px solid #ffc07138;
    background: #efaf580d;
    color: #ffd49b;
    &.saved {
      color: #8fe6c6;
      border-color: #73eabd2b;
      background: #53e2b00b;
    }
    &.pending {
      color: #efce99;
      border-color: #efce9929;
      background: #efce990a;
    }
  }
  .operations {
    gap: 2px;
    margin-top: 2px;
    button {
      color: #b6cce3;
    }
    .suggested {
      color: var(--action-label);
      background: var(--action-tint);
      border: 1px solid var(--action-outline);
      &:hover:enabled {
        background: #294f71;
      }
    }
    .remove {
      margin-left: 6px;
      color: #e8adac;
      &:hover:enabled {
        color: var(--color-danger);
        background: #ff8c8c0f;
      }
    }
  }
  .details {
    border-top: 1px solid var(--line);
    margin-top: 12px;
    padding-top: 10px;
    small {
      color: #b0c5de;
      font-size: 13px;
    }
    code {
      display: block;
      margin: 4px 0;
      user-select: all;
      overflow-wrap: anywhere;
    }
    button {
      text-align: left;
      padding-inline: 0;
      min-height: 34px;
      max-width: 100%;
      border-radius: 6px;
    }
  }
  .reference-count {
    display: block;
  }
  .more {
    margin-top: 10px;
  }
  @media (max-width: 900px) {
    li {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 6px 12px;
    }
    .identity {
      grid-column: 1/-1;
    }
    .backup {
      margin-left: 61px;
    }
    .operations {
      margin-top: 0;
    }
  }
  @media (max-width: 610px) {
    li {
      padding: 13px;
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 12px 8px;
    }
    .identity {
      width: 100%;
      gap: 11px;
    }
    .backup {
      margin: 0;
      font-size: 13px;
      align-self: center;
    }
    .operations {
      margin-left: auto;
    }
    .meta span {
      font-size: 12px;
    }
    .meta {
      font-size: 12px;
    }
  }
}
</style>
