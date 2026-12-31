import { computed, onBeforeUnmount, shallowRef, watch } from 'vue'
import type { State, WorkFile, useEngine } from '../bridge'

interface PointerSession {
  pointer: number
  source: HTMLElement
  files: WorkFile[]
  startX: number
  startY: number
}

// This is a local pointer interaction. Never export paths, names or even IDs
// through the system drag service. GTK still handles incoming local files.
export function useGroupDrop(input: {
  state: () => State
  enabled: () => boolean
  visibleSelection: () => WorkFile[]
  send: ReturnType<typeof useEngine>['send']
}) {
  const hint = shallowRef<{
    count: number
    target: string | null
    label: string
    left: number
    top: number
  } | null>(null)
  let session: PointerSession | undefined
  let frame = 0
  let swallowClick = false
  let releaseTimer = 0
  const allowed = computed(() => input.enabled() && !!input.state().profile)
  const canDrop = (id: string) => id === '' || input.state().profile?.groups.some((group) => group.id === id)
  function stopScroll() {
    cancelAnimationFrame(frame)
    frame = 0
  }
  function stop() {
    stopScroll()
    const old = session
    session = undefined
    hint.value = null
    if (old?.source.hasPointerCapture(old.pointer)) old.source.releasePointerCapture(old.pointer)
    window.removeEventListener('pointermove', move, true)
    window.removeEventListener('pointerup', finish, true)
    window.removeEventListener('pointercancel', stop, true)
    window.removeEventListener('lostpointercapture', lostCapture, true)
    window.removeEventListener('blur', stop)
    window.removeEventListener('keydown', escape, true)
    if (swallowClick) {
      window.clearTimeout(releaseTimer)
      releaseTimer = window.setTimeout(restoreClicks, 0)
    }
  }
  function lostCapture(event: PointerEvent) {
    // A touch pointer may transfer implicit capture from a child to the row.
    if (session?.pointer === event.pointerId && session.source === event.target) stop()
  }
  function restoreClicks() {
    swallowClick = false
    document.removeEventListener('click', suppress, true)
  }
  function suppress(event: MouseEvent) {
    if (!swallowClick || !event.detail) return
    event.preventDefault()
    event.stopImmediatePropagation()
    restoreClicks()
  }
  function escape(event: KeyboardEvent) {
    if (event.key === 'Escape') stop()
  }
  function start(event: PointerEvent, file: WorkFile) {
    if (session || !allowed.value || !event.isPrimary || event.button !== 0 || !event.isTrusted) return
    const source = event.target
    if (!(source instanceof HTMLElement || source instanceof SVGElement) || source.closest('input,button'))
      return
    const row = source.closest<HTMLElement>('.entry')
    if (!row || !document.querySelector<HTMLElement>('.folders [data-group-target]')?.getClientRects().length)
      return
    const selected = input.visibleSelection()
    session = {
      pointer: event.pointerId,
      source: row,
      startX: event.clientX,
      startY: event.clientY,
      files: selected.some((f) => f.id === file.id) ? [...selected] : [file],
    }
    window.addEventListener('pointermove', move, true)
    window.addEventListener('pointerup', finish, true)
    window.addEventListener('pointercancel', stop, true)
    window.addEventListener('lostpointercapture', lostCapture, true)
    window.addEventListener('blur', stop)
    window.addEventListener('keydown', escape, true)
  }
  function locate(x: number, y: number) {
    if (!session) return
    const el = document.elementFromPoint(x, y)
    const list = el?.closest<HTMLElement>('.folders .list')
    if (list) {
      const rect = list.getBoundingClientRect()
      const delta = y < rect.top + 21 ? -6 : y > rect.bottom - 21 ? 6 : 0
      if (
        delta &&
        (delta < 0 ? list.scrollTop > 0 : list.scrollTop + list.clientHeight < list.scrollHeight)
      ) {
        frame = requestAnimationFrame(() => {
          list.scrollTop += delta
          locate(x, y)
        })
      }
    }
    const group = el?.closest<HTMLButtonElement>('.folders [data-group-target]:enabled')
    const id = group?.dataset.groupTarget
    const target = id !== undefined && canDrop(id) && session.files.some((f) => f.group !== id) ? id : null
    hint.value = {
      count: session.files.length,
      target,
      label: target !== null ? group!.title : id !== undefined ? 'Déjà classé ici' : 'Déposer sur un groupe',
      left: Math.max(6, Math.min(x + 15, innerWidth - 246)),
      top: Math.max(6, Math.min(y + 15, innerHeight - 78)),
    }
  }
  function move(event: PointerEvent) {
    if (!session || event.pointerId !== session.pointer) return
    if (!event.buttons || !allowed.value) return stop()
    if (!hint.value) {
      if (Math.hypot(event.clientX - session.startX, event.clientY - session.startY) < 6) return
      try {
        session.source.setPointerCapture(event.pointerId)
      } catch {
        // The pointer is no longer active or the source was detached.
        return stop()
      }
      swallowClick = true
      document.addEventListener('click', suppress, true)
    }
    event.preventDefault()
    stopScroll()
    locate(event.clientX, event.clientY)
  }
  function finish(event: PointerEvent) {
    if (!session || event.pointerId !== session.pointer) return
    if (!hint.value || !allowed.value || !event.isTrusted || document.querySelector('dialog[open]'))
      return stop()
    stopScroll()
    locate(event.clientX, event.clientY)
    const id = hint.value.target
    const files = session.files
    stop()
    if (id === null || !canDrop(id)) return
    const ids = files.map((f) => f.id)
    if (files.some((f) => f.group === undefined)) input.send({ op: 'librarySave', id, ids, name: '' })
    else input.send({ op: 'libraryMove', id, ids })
  }
  // An old gesture cannot commit against a later revision, query or profile.
  watch(
    [
      allowed,
      () => input.state().revision,
      () => input.state().profile?.id,
      () => input.state().work.epoch,
      input.visibleSelection,
    ],
    stop,
    { flush: 'sync' },
  )
  onBeforeUnmount(() => {
    stop()
    window.clearTimeout(releaseTimer)
    restoreClicks()
  })
  return { hint, start, stop }
}
