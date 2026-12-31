<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import Icon from './Icon.vue'
import LibraryDialog from './LibraryDialog.vue'
import ProfileBadge from './ProfileBadge.vue'
import ProfilePicker from './ProfilePicker.vue'
import type { State, useEngine } from './bridge'

const props = defineProps<{
  state: State
  send: ReturnType<typeof useEngine>['send']
  busy: boolean
  section: string
  dropTarget?: string | null
  dragging: boolean
}>()
const emit = defineEmits<{ section: [id: string] }>()
const profile = computed(() => props.state.profile)
const picker = ref(false)
const groupList = ref<HTMLElement>()
// The engine appends a created group. Reveal that target without filtering
// the list of files or clearing the selection that the user wants to drop.
watch(
  profile,
  (current, before) => {
    const list = groupList.value
    if (!list) return
    if (!current || current.id !== before?.id) list.scrollTop = 0
    else if (current.groups.length > before.groups.length) {
      const created = current.groups.at(-1)?.id
      const target = Array.from(list.querySelectorAll<HTMLElement>('[data-group-target]')).find(
        (row) => row.dataset.groupTarget === created,
      )
      if (target) {
        const bounds = list.getBoundingClientRect()
        const row = target.getBoundingClientRect()
        if (row.bottom > bounds.bottom) list.scrollTop += Math.ceil(row.bottom - bounds.bottom)
        else if (row.top < bounds.top) list.scrollTop -= Math.ceil(bounds.top - row.top)
      }
    }
  },
  { flush: 'post' },
)
const dialog = ref<InstanceType<typeof LibraryDialog>>()
const group = computed(() => profile.value?.groups.find((g) => g.id === props.section))
const groups = computed(() => {
  const { files = [], groups = [] } = profile.value ?? {}
  const counts = new Map<string, number>()
  for (const file of files) {
    const id = file.group ?? ''
    counts.set(id, (counts.get(id) ?? 0) + 1)
  }
  return [
    { id: '*', name: 'Tous les fichiers', count: props.state.files.length + files.length, icon: 'files' },
    ...groups.map((g) => ({ ...g, icon: 'folder', count: counts.get(g.id) ?? 0 })),
    { id: 'temp', name: 'Temporaires', count: props.state.files.length, icon: 'clock' },
    ...(profile.value ? [{ id: '', name: 'Sans groupe', icon: 'folder', count: counts.get('') ?? 0 }] : []),
  ]
})
const pending = ref<string[]>([])
function profiles() {
  if (props.busy || picker.value) return
  pending.value = []
  if (profile.value) dialog.value?.open('profileRename', profile.value.name)
  else picker.value = true
}
function save(ids: string[]) {
  if (props.busy || !ids.length) return
  if (profile.value) dialog.value?.open('librarySave', '', ids)
  else {
    pending.value = [...ids]
    picker.value = true
  }
}
function selectProfile(id?: string) {
  if (props.busy || !picker.value || profile.value) return
  picker.value = false
  if (id) props.send({ op: 'profileOpen', id })
  else props.send({ op: 'profileImport' })
}
function removeLocked(ids: string[]) {
  if (props.busy || !picker.value || profile.value || !ids.length) return
  const listed = new Set(props.state.profiles)
  if (ids.some((id) => !listed.has(id))) return
  reset()
  props.send({ op: 'prepareProfileRemoval', ids })
}
function create() {
  if (props.busy || profile.value) return
  if (!picker.value) pending.value = []
  picker.value = false
  dialog.value?.open('profileNew')
}
function reset() {
  picker.value = false
  pending.value = []
  dialog.value?.close()
}
watch(
  () => profile.value?.id,
  async (id) => {
    const ids = pending.value
    reset()
    if (!id || !ids.length || props.state.error || props.state.lockAck) return
    await nextTick()
    if (profile.value?.id === id && !props.busy) save(ids)
  },
)
defineExpose({ profiles, save, reset, move: (ids: string[]) => dialog.value?.open('libraryMove', '', ids) })
</script>
<template>
  <aside class="panel folders" aria-label="Profil et classement">
    <button
      type="button"
      class="profile-card"
      :class="{ opened: !!profile }"
      :disabled="busy"
      @click="profiles"
      aria-haspopup="dialog"
      :aria-label="profile ? 'Paramètres du profil' : 'Ouvrir un profil'"
      aria-describedby="profile-summary"
    >
      <ProfileBadge :id="profile?.id" :size="36" />
      <span class="profile-code">
        <span>{{ profile ? 'Profil ouvert' : 'Mes profils' }}</span>
        <code v-if="profile">{{ profile.id.slice(0, 8).toUpperCase() }}</code>
        <small v-else-if="state.profiles.length"
          >{{ state.profiles.length }} {{ state.profiles.length === 1 ? 'verrouillé' : 'verrouillés' }}</small
        >
        <small v-else>Par schéma</small>
      </span>
      <Icon :name="profile ? 'Settings2' : 'ChevronRight'" :size="17" />
      <b id="profile-summary" dir="auto">{{
        profile?.name ?? (state.profiles.length ? 'Ouvrir un profil' : 'Créer ou restaurer')
      }}</b>
      <small v-if="profile" class="saved-count" :class="{ emptyProfile: !profile.files.length }">
        <template v-if="profile.files.length">
          <Icon name="Check" :size="14" />{{ profile.files.length }}
          {{ profile.files.length > 1 ? 'fichiers enregistrés' : 'fichier enregistré' }}
        </template>
        <template v-else>Aucun fichier enregistré</template>
      </small>
    </button>
    <div class="line heading-row">
      <h2>{{ dragging ? 'Déposer dans…' : 'Classement' }}</h2>
      <button
        v-if="profile"
        class="icon-button add-group"
        :disabled="busy"
        @click="dialog?.open('groupNew')"
        aria-label="Créer un groupe"
        title="Créer un groupe"
      >
        <Icon name="Plus" :size="18" />
      </button>
    </div>
    <div ref="groupList" class="list">
      <button
        v-for="g in groups"
        :key="g.id"
        class="group"
        :data-group-target="g.id === '*' || g.id === 'temp' ? undefined : g.id"
        :class="{ 'drop-active': dragging && dropTarget === g.id }"
        :title="g.name"
        :disabled="busy"
        :aria-pressed="section === g.id"
        @click="emit('section', g.id)"
      >
        <Icon :name="g.icon" :size="17" /><span dir="auto">{{ g.name }}</span
        ><Icon v-if="dragging && dropTarget === g.id" name="Check" :size="16" /><small v-else>{{
          g.count
        }}</small>
      </button>
    </div>
    <button
      v-if="group"
      class="text-button edit-group"
      :disabled="busy"
      @click="dialog?.open('groupRename', group.name)"
    >
      <Icon name="Pencil" :size="15" />Gérer le groupe
    </button>
    <div class="below" v-if="profile">
      <button
        v-if="profile.files.some((f) => !f.linked)"
        class="text-button"
        :disabled="busy"
        @click="send({ op: 'libraryRelink' })"
      >
        <Icon name="link" :size="16" />Relier les fichiers
      </button>
      <button
        class="text-button"
        :disabled="busy"
        @click="dialog?.open('profileBackup')"
        title="Sauvegarder le classement sans les documents ni les clés"
      >
        <Icon name="Download" :size="16" />Exporter le profil
      </button>
      <button class="text-button" :disabled="busy" @click="send({ op: 'profilePattern' })">
        <Icon name="pattern" :size="16" />Changer le schéma
      </button>
    </div>
    <div v-else class="below">
      <small>Un profil conserve vos groupes et les associations de clés par fichier.</small>
      <button class="text-button" :disabled="busy" @click="create">
        <Icon name="Plus" :size="16" />Créer un profil
      </button>
    </div>

    <ProfilePicker
      v-if="picker && !profile"
      :ids="state.profiles"
      :busy="busy"
      :organizing="pending.length"
      @close="reset"
      @restore="selectProfile()"
      @remove="removeLocked"
      @open="selectProfile"
      @create="create"
    />
    <LibraryDialog
      ref="dialog"
      :state="state"
      :busy="busy"
      :send="send"
      :section="section === 'temp' ? '*' : section"
    />
  </aside>
</template>

<style lang="scss" scoped>
.folders {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  padding: 14px;
  > *:not(.list) {
    flex-shrink: 0;
  }
}
.profile-card {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 9px;
  padding: 12px;
  width: 100%;
  border: 1px solid #b39fff52;
  border-radius: 16px;
  background: linear-gradient(120deg, #302a548c, #1d2b45);
  text-align: left;
  color: #d3c7ff;
  &.opened {
    color: #99eed5;
    background: linear-gradient(112deg, #143843, #182840);
    border-color: #72eec342;
  }
  &:hover:enabled {
    border-color: currentColor;
  }
  b {
    grid-column: 1 / -1;
    color: var(--fg);
    font-size: 15px;
    font-weight: 650;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }
  > svg:last-of-type {
    color: #c1d6ed;
  }
}
.saved-count {
  grid-column: 1/-1;
  display: flex;
  align-items: center;
  gap: 5px;
  color: #aadbcf;
  font-size: 12px;
  &.emptyProfile {
    color: #b6c8df;
  }
}
.is-dragging .group {
  &:not([data-group-target]) {
    opacity: 0.5;
  }
  &[data-group-target] {
    box-shadow: inset 0 0 0 1px #8abde682;
    background: #1b3049;
  }
  &.drop-active {
    background: #16413e;
    box-shadow: inset 0 0 0 2px #76e3c2;
    color: #c3ffea;
  }
}
.profile-code {
  display: grid;
  gap: 2px;
  font-weight: 610;
  font-size: 13px;
  line-height: 1.3;
  small,
  code {
    color: #c1cfe5;
    font-size: 12px;
    line-height: 1.35;
    font-weight: 500;
  }
  code {
    letter-spacing: 0.05em;
  }
}
.heading-row {
  min-height: 36px;
  padding-left: 7px;
  h2 {
    color: #b6c4da;
    font-size: 13px;
    letter-spacing: 0;
  }
  .add-group {
    color: var(--action-label);
    background: var(--action-tint);
    border: 1px solid var(--action-outline);
    border-radius: 11px;
    min-height: 36px;
    min-width: 36px;
  }
}
.list {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin: -4px;
  padding: 4px;
  min-height: 98px;
  max-height: 310px;
  overflow: auto;
}
.group {
  display: flex;
  align-items: center;
  width: 100%;
  gap: 8px;
  min-width: 0;
  min-height: 40px;
  flex: none;
  padding: 8px;
  text-align: left;
  font-size: 13px;
  color: #c5d3e6;
  border-radius: 11px;
  span {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    flex: 1;
    min-width: 0;
  }
  small {
    display: grid;
    place-items: center;
    min-width: 22px;
    padding: 0 5px;
    border-radius: 7px;
    background: #d8e8ff0a;
  }
  &:hover:enabled {
    background: var(--color-hover);
    color: var(--fg);
  }
  &[aria-pressed='true'] {
    color: #aeccff;
    background: #213956;
    small {
      color: #b7dfff;
      background: #8bc6ff22;
    }
  }
}
.below {
  margin-top: auto;
  border-top: 1px solid var(--line);
  padding-top: 10px;
  small {
    display: block;
    margin: 0 6px 6px;
  }
}
.text-button {
  padding: 4px 6px;
  border-radius: 10px;
  min-height: 36px;
  text-align: left;
  font-size: 13px;
  gap: 8px;
}
.edit-group {
  align-self: flex-start;
}
@media (max-width: 1030px) {
  .folders {
    grid-column: 1/-1;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }
  .profile-card {
    display: flex;
    flex-wrap: wrap;
    b {
      order: 1;
      flex: 1 1 110px;
      min-width: 0;
    }
    > svg:last-of-type {
      order: 2;
    }
  }
  .list {
    flex-direction: row;
    flex-wrap: wrap;
    min-height: auto;
    max-height: 155px;
  }
  .group {
    width: auto;
    max-width: 100%;
  }
  .below {
    padding-top: 6px;
    display: flex;
    gap: 4px 12px;
    flex-wrap: wrap;
    align-items: center;
  }
  .edit-group {
    justify-self: start;
  }
}
@media (max-width: 440px) {
  .profile-card {
    display: grid;
    > svg:last-of-type,
    b {
      order: initial;
    }
  }
}
</style>
