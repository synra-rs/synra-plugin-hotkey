<script setup lang="ts">
import type { createTrial, Mode } from './trial'
import { ref } from 'vue'
import App from '../App.vue'
import ShortcutIcon from '../ShortcutIcon.vue'
import { SHORTCUTS } from '../shortcuts'
import { useShortcutBoard } from '../use-shortcut-board'

const props = defineProps<{ trial: ReturnType<typeof createTrial>, mode: Mode }>()
const expanded = ref(false)
const { pinned, host } = props.trial
const copy = SHORTCUTS.find(item => item.id === 'copy')!
const { send, feedback, pending } = useShortcutBoard(host, () => pinned)
</script>

<template>
  <App v-if="expanded" :host="host" />
  <section v-else class="workspace">
    <h2>首页</h2>
    <div class="workspace-row">
      <span>已配对设备</span>
      <span>{{ pinned.online ? 2 : 1 }} 台在线</span>
    </div>
    <h3>{{ mode === 'page' ? '常用插件' : '常用操作' }}</h3>
    <div class="tile">
      <div class="glyph">
        <ShortcutIcon shortcut="copy" />
      </div>
      <div v-if="mode === 'page'">
        <strong>热键</strong>
        <small>打开后选择电脑和快捷键</small>
      </div>
      <div v-else>
        <strong>复制 · {{ pinned.displayName }}</strong>
        <small>{{ pinned.online ? '热键 · Ctrl C' : '已离线' }}</small>
      </div>
      <button v-if="mode === 'page'" type="button" class="run" @click="expanded = true">
        打开
      </button>
      <button
        v-else
        type="button"
        class="run"
        aria-label="在书房电脑执行复制"
        :disabled="!pinned.online || pending.has(copy.id)"
        @click="send(copy)"
      >
        执行
      </button>
    </div>
    <p v-if="feedback" role="status">
      {{ feedback.text }}
    </p>
    <button v-if="mode === 'action'" type="button" class="alternative" @click="expanded = true">
      打开热键，选择其他电脑或操作
    </button>
  </section>
</template>
