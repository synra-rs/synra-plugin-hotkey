<script setup lang="ts">
import type { Shortcut } from './shortcuts'
import { nextTick, ref } from 'vue'

const props = defineProps<{ shortcuts: Shortcut[] }>()
const emit = defineEmits<{ move: [id: string, to: number] }>()
const drag = ref<{ id: string, pointerId: number, over?: string }>()
const position = ref('')

async function move(id: string, to: number, event?: MouseEvent) {
  const shortcut = props.shortcuts.find(item => item.id === id)
  if (!shortcut || to < 0 || to >= props.shortcuts.length)
    return
  emit('move', id, to)
  position.value = `「${shortcut.title}」已移动到第 ${to + 1} 项。`
  if (event) {
    const button = event.currentTarget as HTMLButtonElement
    const row = button.closest('li')
    await nextTick()
    const replacement = row?.querySelector<HTMLButtonElement>('button:enabled')
    if (button.disabled)
      replacement?.focus()
    else
      button.focus()
  }
}

function beginDrag(event: PointerEvent, id: string) {
  if (!event.isPrimary || event.button !== 0)
    return
  event.preventDefault()
  const handle = event.currentTarget as HTMLElement
  handle.setPointerCapture?.(event.pointerId)
  drag.value = { id, pointerId: event.pointerId }
}

function updateDrag(event: PointerEvent) {
  if (drag.value?.pointerId !== event.pointerId)
    return
  const target = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>('[data-order-id]')
  drag.value.over = target?.dataset.orderId
}

function endDrag(event: PointerEvent) {
  const state = drag.value
  if (state?.pointerId !== event.pointerId)
    return
  drag.value = undefined
  if (event.type === 'pointerup' && state.over && state.over !== state.id)
    void move(state.id, props.shortcuts.findIndex(item => item.id === state.over))
}
</script>

<template>
  <p class="edit-hint">
    拖动左侧手柄，或使用上移和下移按钮调整顺序。
  </p>
  <p class="shortcut-announcement" role="status">
    {{ position }}
  </p>
  <ol class="shortcut-order" aria-label="快捷键顺序">
    <li
      v-for="(shortcut, index) in shortcuts"
      :key="shortcut.id"
      :data-order-id="shortcut.id"
      :class="{ 'dragging': drag?.id === shortcut.id, 'drop-target': drag?.over === shortcut.id && drag?.id !== shortcut.id }"
    >
      <span class="drag-handle" aria-hidden="true" @pointerdown="beginDrag($event, shortcut.id)" @pointermove="updateDrag" @pointerup="endDrag" @pointercancel="endDrag" @lostpointercapture="endDrag">⠿</span>
      <span class="order-title">{{ shortcut.title }}</span>
      <div class="move-actions">
        <button class="synra-button synra-icon-button" type="button" :aria-label="`上移${shortcut.title}`" :disabled="index === 0" @click="move(shortcut.id, index - 1, $event)">
          ↑
        </button>
        <button class="synra-button synra-icon-button" type="button" :aria-label="`下移${shortcut.title}`" :disabled="index === shortcuts.length - 1" @click="move(shortcut.id, index + 1, $event)">
          ↓
        </button>
      </div>
    </li>
  </ol>
</template>
