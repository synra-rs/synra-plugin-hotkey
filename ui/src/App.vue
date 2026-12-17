<script setup lang="ts">
import type { HotkeyHost } from './host'
import type { ColumnCount } from './shortcuts'
import { UiButton, UiDevicePicker, UiFeedback, UiPage, UiPeerSetup, UiSection } from '@synra/theme/vue'
import { computed, onMounted, ref, watch } from 'vue'
import { windowHost } from './host'
import ShortcutIcon from './ShortcutIcon.vue'
import ShortcutOrder from './ShortcutOrder.vue'
import { chordLabel, COLUMN_OPTIONS, loadPreferences, moveItem, savePreferences, SHORTCUTS } from './shortcuts'
import { useTargets } from './targets'
import { useShortcutBoard } from './use-shortcut-board'

const props = defineProps<{ host?: HotkeyHost }>()
const host = props.host ?? windowHost()
const isDesktop = host?.env.hostKind() === 'desktop'
const receiverAllowed = host?.env.can('platform:simulate-keys')
const { devices, selectedId, selected, pending: targetsPending, error: targetsError, refresh } = useTargets(host)
const { pending, pressed, feedback, clearFeedback, send, timing } = useShortcutBoard(host, () => selected.value)
const { recording, report } = timing
const preferences = loadPreferences()
const columns = ref<ColumnCount>(preferences.columns)
const order = ref(preferences.order)
const editing = ref(false)

const shortcutById = new Map(SHORTCUTS.map(shortcut => [shortcut.id, shortcut]))
const orderedShortcuts = computed(() => order.value.flatMap((id) => {
  const shortcut = shortcutById.get(id)
  return shortcut ? [shortcut] : []
}))
const setupBlocked = ref(false)
const targetOnline = computed(() => Boolean(selected.value?.online))
const gridStyle = computed(() => ({ '--columns': String(columns.value) }))
const targetErrorMessage = computed(() => {
  switch (targetsError.value) {
    case '': return ''
    case 'bridge_unavailable': return '请在 Synra 中打开此插件。'
    case 'timeout': return '读取电脑列表超时，请刷新重试。'
    case 'capability_denied': return '请在 Synra 的插件权限中允许读取设备列表，再返回这里刷新。'
    default: return '无法读取电脑列表，请刷新重试。'
  }
})
const targetHint = computed(() => {
  if (targetsPending.value)
    return ''
  if (!devices.value.length)
    return '请先在 Synra 的设备页配对电脑。'
  if (!devices.value.some(device => device.online))
    return '已配对的电脑都离线。请在电脑上打开 Synra，确认设备在同一网络，再刷新。'
  if (!selected.value)
    return '选择一台在线电脑后即可发送快捷键。'
  if (!targetOnline.value)
    return '当前电脑已离线，请选择在线设备。'
  return ''
})

function move(id: string, to: number) {
  order.value = moveItem(order.value, order.value.indexOf(id), to)
}

watch([columns, order], () => savePreferences({ columns: columns.value, order: order.value }))
watch(selectedId, clearFeedback)
onMounted(() => {
  if (host)
    document.documentElement.dataset.theme = host.env.darkMode() ? 'dark' : 'light'
  if (!isDesktop)
    void refresh()
})
</script>

<template>
  <UiPage title="热键" class="hotkey-page">
    <template v-if="!isDesktop" #actions>
      <UiButton class="edit-button" :variant="editing ? 'primary' : 'default'" @click="editing = !editing">
        {{ editing ? '完成' : '编辑布局' }}
      </UiButton>
    </template>

    <UiSection v-if="isDesktop" :title="receiverAllowed ? '电脑端已就绪' : '允许模拟按键以接收热键'">
      <p class="receiver-copy">
        在手机上打开热键，选择这台电脑，再点击要执行的快捷键。
      </p>
      <UiFeedback v-if="!receiverAllowed" tone="warning">
        在 Synra 的插件权限中允许“模拟按键”。
      </UiFeedback>
    </UiSection>

    <template v-else-if="editing">
      <UiSection title="热键布局">
        <fieldset class="column-picker">
          <legend>每行列数</legend>
          <label v-for="option in COLUMN_OPTIONS" :key="option">
            <input v-model="columns" type="radio" name="shortcut-columns" :value="option">
            <span>{{ option }} 列</span>
          </label>
        </fieldset>
        <ShortcutOrder :shortcuts="orderedShortcuts" @move="move" />
      </UiSection>
    </template>

    <template v-else>
      <UiSection class="hotkey-target">
        <UiDevicePicker id="target-computer" v-model="selectedId" :devices="devices" :busy="targetsPending" :disabled="!host" @refresh="refresh" />
        <UiPeerSetup
          v-if="host"
          :target="selected"
          :probe="host.device.pluginStatus"
          :open-sync="host.device.openPluginSync"
          plugin="热键"
          capability="platform:simulate-keys"
          permission="模拟按键"
          @blocked="setupBlocked = $event"
        />
        <UiFeedback v-if="targetErrorMessage" tone="error" announce="assertive">
          {{ targetErrorMessage }}
        </UiFeedback>
        <UiFeedback v-else-if="targetHint" announce="polite">
          {{ targetHint }}
        </UiFeedback>
      </UiSection>

      <section aria-labelledby="shortcut-title" class="shortcut-board">
        <h2 id="shortcut-title">
          系统快捷键
        </h2>
        <div class="shortcut-feedback">
          <UiFeedback v-if="feedback" :tone="feedback.tone" :announce="feedback.tone === 'error' ? 'assertive' : 'polite'">
            {{ feedback.text }}
          </UiFeedback>
        </div>
        <div class="shortcut-grid" :data-columns="columns" :style="gridStyle">
          <button
            v-for="shortcut in orderedShortcuts"
            :key="shortcut.id"
            :data-testid="`shortcut-${shortcut.id}`"
            type="button"
            class="shortcut-card"
            :class="{ pressed: pressed === shortcut.id, pending: pending.has(shortcut.id) }"
            :aria-label="selected ? `${shortcut.title} · ${selected.displayName}` : shortcut.title"
            :aria-busy="pending.has(shortcut.id)"
            :disabled="setupBlocked"
            :aria-disabled="setupBlocked || !targetOnline || pending.has(shortcut.id)"
            @click="send(shortcut)"
          >
            <ShortcutIcon :shortcut="shortcut.id" />
            <span class="shortcut-title">{{ shortcut.title }}</span>
            <kbd class="shortcut-chord">{{ chordLabel(shortcut, selected?.platform) }}</kbd>
          </button>
        </div>
      </section>
      <details v-if="targetOnline || report.length || recording">
        <summary>回执诊断{{ recording ? ' · 测量中' : '' }}</summary>
        <p>从点击开始计时，单位为毫秒。提示以页面更新为准。仅统计前 100 次操作，切换电脑时自动结束。</p>
        <UiButton v-if="targetOnline || recording" variant="default" @click="recording ? timing.stop() : timing.start()">
          {{ recording ? '结束并查看结果' : '开始测量' }}
        </UiButton>
        <p v-for="row in report" :key="row">
          {{ row }}
        </p>
      </details>
    </template>
  </UiPage>
</template>
