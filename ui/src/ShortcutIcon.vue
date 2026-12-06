<script setup lang="ts">
import type { IconifyIcon } from '@iconify/vue'
import copy from '@iconify-icons/carbon/copy'
import cut from '@iconify-icons/carbon/cut'
import folder from '@iconify-icons/carbon/folder'
import paste from '@iconify-icons/carbon/paste'
import redo from '@iconify-icons/carbon/redo'
import save from '@iconify-icons/carbon/save'
import search from '@iconify-icons/carbon/search'
import select from '@iconify-icons/carbon/select-window'
import undo from '@iconify-icons/carbon/undo'
import { Icon } from '@iconify/vue'

defineProps<{ shortcut: string }>()
const icons: Record<string, IconifyIcon> = {
  'copy': copy,
  'cut': cut,
  'paste': paste,
  'undo': undo,
  'redo': redo,
  'select-all': select,
  'save': save,
  'find': search,
  'open-folder': folder,
}
</script>

<template>
  <Icon v-if="icons[shortcut]" :icon="icons[shortcut]" class="shortcut-icon" aria-hidden="true" />
</template>
