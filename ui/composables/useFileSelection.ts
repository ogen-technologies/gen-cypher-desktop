import { computed, ref, type ComputedRef, type Ref } from 'vue'
import type { WorkFile } from '../bridge'
export function useFileSelection(
  files: ComputedRef<WorkFile[]>,
  decrypt: Ref<boolean>,
  assigned: (f: WorkFile) => string[],
) {
  const section = ref('*'),
    term = ref(''),
    filter = ref(''),
    checked = ref<string[]>([])
  const availableFilters = computed(() => [
    ...new Set(files.value.filter((f) => f.encrypted).flatMap(assigned)),
  ])
  const listed = computed(() =>
    files.value.filter(
      (f) =>
        (section.value === '*' ||
          (section.value === 'temp' ? f.group === undefined : f.group === section.value)) &&
        f.name.toLocaleLowerCase().includes(term.value.trim().toLocaleLowerCase()) &&
        (!filter.value || (f.encrypted && assigned(f).includes(filter.value))),
    ),
  )
  const selected = computed(() => {
    const ids = new Set(checked.value)
    return listed.value.filter((f) => ids.has(f.id))
  })
  const eligible = computed(() => selected.value.filter((f) => f.encrypted === decrypt.value))
  const temporaryIds = computed(() => selected.value.filter((f) => f.group === undefined).map((f) => f.id))
  const storedIds = computed(() => selected.value.filter((f) => f.group !== undefined).map((f) => f.id))
  const all = computed(() => listed.value.length > 0 && selected.value.length === listed.value.length)
  function toggle(id: string) {
    const ids = checked.value
    checked.value = ids.includes(id) ? ids.filter((i) => i !== id) : [...ids, id]
    if (selected.value.length && !eligible.value.length) decrypt.value = selected.value[0].encrypted
  }
  function selectAll() {
    const visible = new Set(listed.value.map((f) => f.id))
    const hidden = checked.value.filter((id) => !visible.has(id))
    checked.value = all.value ? hidden : [...hidden, ...listed.value.map((f) => f.id)]
    if (selected.value.length && !eligible.value.length) decrypt.value = selected.value[0].encrypted
  }
  function changeSection(id: string) {
    section.value = id
    term.value = ''
    filter.value = ''
    checked.value = []
  }
  function filterBy(id: string) {
    changeSection('*')
    filter.value = id
    decrypt.value = true
  }

  return {
    section,
    term,
    filter,
    checked,
    availableFilters,
    listed,
    selected,
    eligible,
    temporaryIds,
    storedIds,
    toggle,
    selectAll,
    changeSection,
    filterBy,
  }
}
