<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue'
import Icon from './Icon.vue'
import LibraryDialog from './LibraryDialog.vue'
import type { State, useEngine } from './bridge'
const props = defineProps<{
  state: State
  send: ReturnType<typeof useEngine>['send']
  busy: boolean
  section: string
}>()
const emit = defineEmits<{ section: [id: string] }>()
const profile = computed(() => props.state.profile)
const picker = ref<HTMLDialogElement>()
const dialog = ref<InstanceType<typeof LibraryDialog>>()
const group = computed(() => profile.value?.groups.find((g) => g.id === props.section))
const groups = computed(() => [
  {
    id: '*',
    name: 'Tous les fichiers',
    count: props.state.files.length + (profile.value?.files.length ?? 0),
    icon: 'files',
  },
  { id: 'temp', name: 'Temporaires', count: props.state.files.length, icon: 'clock' },
  ...(profile.value
    ? [{ id: '', name: 'Sans groupe' }, ...profile.value.groups].map((g) => ({
        ...g,
        icon: 'folder',
        count: profile.value!.files.filter((f) => f.group === g.id).length,
      }))
    : []),
])
const pending = ref<string[]>([])
function profiles() {
  if (props.busy) return
  if (profile.value) dialog.value?.open('profileRename', profile.value.name)
  else picker.value?.showModal()
}
function save(ids: string[]) {
  if (profile.value) dialog.value?.open('librarySave', '', ids)
  else {
    pending.value = ids
    profiles()
  }
}
function create() {
  picker.value?.close()
  dialog.value?.open('profileNew')
}
function reset() {
  dialog.value?.close()
  picker.value?.close()
  pending.value = []
}
watch(
  () => profile.value?.id,
  async (id) => {
    if (!id) {
      reset()
      return
    }
    picker.value?.close()
    const ids = pending.value
    pending.value = []
    await nextTick()
    if (ids.length && profile.value?.id === id) save(ids)
  },
)
defineExpose({ profiles, save, reset, move: (ids: string[]) => dialog.value?.open('libraryMove', '', ids) })
</script>
<template>
  <aside class="panel folders">
    <button
      class="identity"
      :disabled="busy"
      @click="profiles"
      :aria-label="profile ? 'Paramètres du profil' : 'Ouvrir un profil'"
    >
      <span class="avatar"><Icon name="pattern" :size="21" /></span>
      <span class="grow"
        ><b :title="profile?.name" dir="auto">{{ profile?.name || 'Mon profil' }}</b>
        <small>{{
          profile ? 'Profil · ' + profile.id.slice(0, 8).toUpperCase() : 'Ouvrir ou créer'
        }}</small></span
      >
      <Icon :name="profile ? 'Settings2' : 'ChevronRight'" :size="16" />
    </button>
    <div class="line">
      <h2>Classement</h2>
      <button
        v-if="profile"
        class="icon-button"
        :disabled="busy"
        @click="dialog?.open('groupNew')"
        aria-label="Créer un groupe"
      >
        <Icon name="Plus" :size="18" />
      </button>
    </div>
    <div class="list">
      <button
        v-for="g in groups"
        :key="g.id"
        class="group"
        :title="g.name"
        :disabled="busy"
        :aria-pressed="section === g.id"
        @click="emit('section', g.id)"
      >
        <Icon :name="g.icon" :size="17" /><span>{{ g.name }}</span
        ><small>{{ g.count }}</small>
      </button>
    </div>
    <div v-if="group" class="line">
      <button class="text-button" :disabled="busy" @click="dialog?.open('groupRename', group.name)">
        Renommer
      </button>
      <button
        class="icon-button"
        aria-label="Retirer le groupe"
        :disabled="busy"
        @click="send({ op: 'groupRemove', id: group.id })"
      >
        <Icon name="Trash2" :size="16" />
      </button>
    </div>
    <div class="below" v-if="profile">
      <button class="text-button" :disabled="busy" @click="send({ op: 'profileBackup' })">
        <Icon name="Download" :size="16" />Sauvegarder le profil
      </button>
      <button class="text-button" :disabled="busy" @click="send({ op: 'profilePattern' })">
        <Icon name="pattern" :size="16" />Changer le schéma
      </button>
      <button
        v-if="profile.files.some((f) => !f.linked)"
        class="text-button"
        :disabled="busy"
        @click="send({ op: 'libraryRelink' })"
      >
        <Icon name="link" :size="16" />Relier les fichiers
      </button>
    </div>
    <div v-else class="below">
      <small>Un profil protège vos groupes et les associations de clés par schéma.</small>
      <button class="text-button" :disabled="busy" @click="create">
        <Icon name="Plus" :size="16" />Créer un profil
      </button>
    </div>
    <dialog ref="picker" class="app-dialog" aria-label="Profils" @cancel="pending = []">
      <div class="dialog-content">
        <button class="icon-button dialog-close" aria-label="Fermer" @click="reset"><Icon name="X" /></button>
        <h2><Icon name="pattern" />Profils</h2>
        <p class="dialog-description">
          Ouvrez votre classement par schéma. Les trousseaux se déverrouillent séparément.
        </p>
        <div class="profile-options">
          <button
            v-for="id in state.profiles"
            :key="id"
            class="field identity"
            :disabled="busy"
            @click="
              () => {
                picker?.close()
                send({ op: 'profileOpen', id: id })
              }
            "
          >
            <span class="avatar"><Icon name="pattern" /></span>Profil · {{ id.slice(0, 8).toUpperCase() }}
            <Icon name="ChevronRight" />
          </button>
        </div>
        <div class="dialog-actions">
          <button
            class="small-button"
            @click="
              () => {
                picker?.close()
                send({ op: 'profileImport' })
              }
            "
            :disabled="busy"
          >
            <Icon name="upload" />Restaurer
          </button>
          <button class="primary-button" :disabled="busy" @click="create">
            <Icon name="Plus" />Créer un profil
          </button>
        </div>
      </div>
    </dialog>
    <LibraryDialog
      ref="dialog"
      :state="state"
      :busy="busy"
      :send="send"
      :section="section === 'temp' ? '*' : section"
    />
  </aside>
</template>
<style scoped>
.folders {
  padding: 18px 14px;
  display: flex;
  flex-direction: column;
  gap: 9px;
}
.identity,
.group {
  width: 100%;
  text-align: left;
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}
.identity {
  padding: 4px 4px 19px;
  border-bottom: 1px solid var(--line);
}
.identity b,
.group span {
  display: block;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.identity b {
  font-size: 14px;
  font-weight: 630;
}
.identity small {
  font-size: 11.5px;
  display: block;
}
.avatar {
  display: grid;
  place-items: center;
  flex: none;
  color: #b6baff;
  background: #252e50;
  border-radius: 12px;
  width: 36px;
  height: 36px;
}
.identity > svg,
.group > svg {
  color: #aac0dc;
}
h2 {
  font-size: 13px;
  color: var(--muted);
  padding: 4px 6px;
  min-height: 35px;
  letter-spacing: 0;
}
.list,
.profile-options {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 4px;
  overflow: auto;
  max-height: 310px;
  padding: 4px;
  margin: -4px;
}
.group {
  font-size: 13px;
  color: #c5d3e6;
  padding: 11px 9px;
  border-radius: 11px;
}
.group small {
  margin-left: auto;
}
.group:hover,
.identity:hover {
  color: #c6e4ff;
}
.group[aria-pressed='true'] {
  color: #a7d6ff;
  background: #213956;
}
.group[aria-pressed='true'] svg {
  color: #84c7ff;
}
.below {
  margin-top: auto;
  border-top: 1px solid var(--line);
  padding: 15px 4px 0;
}
.below small {
  display: block;
  margin-bottom: 7px;
}
.folders .text-button {
  font-size: 12.5px;
  padding: 0 1px;
  min-height: 34px;
  text-align: left;
}
.profile-options .identity {
  padding: 9px 14px;
  justify-content: space-between;
}
.dialog-actions {
  flex-wrap: wrap;
}
@media (max-width: 1030px) {
  .folders {
    grid-column: 1/-1;
    flex-direction: row;
    align-items: center;
    flex-wrap: wrap;
    padding: 14px;
  }
  .identity {
    width: auto;
    max-width: 100%;
    border: 0;
    padding: 0;
  }
  .list {
    display: flex;
    flex-wrap: wrap;
    max-height: 122px;
  }
  .group {
    width: auto;
    max-width: 100%;
  }
  .group small {
    margin-left: 3px;
  }
  .below {
    padding: 0;
    border: 0;
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }
  .below small {
    display: none;
  }
}
</style>
