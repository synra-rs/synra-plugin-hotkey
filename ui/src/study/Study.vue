<script setup lang="ts">
import type { Attempt, Mode, Scenario } from './trial'
import { ref, shallowRef } from 'vue'
import ShortcutIcon from '../ShortcutIcon.vue'
import Entry from './Entry.vue'
import { createTrial, scenarios } from './trial'

interface Sample extends Attempt {
  route: string
  task: string
  elapsed: number
  steps: number
}

const routes = { page: '打开插件', action: '直接执行' }
const mode = ref<Mode>('page')
const scenario = ref<Scenario>('normal')
const samples = shallowRef<Sample[]>([])
const trial = shallowRef<ReturnType<typeof createTrial>>()
const finished = ref(false)
let started = 0
let steps = 0

function begin() {
  steps = 0
  finished.value = false
  trial.value = createTrial(scenario.value, finish)
  started = performance.now()
}

function finish(attempt: Attempt) {
  if (!trial.value || finished.value)
    return
  finished.value = true
  const elapsed = Math.round(performance.now() - started)
  const result = { ...attempt, task: scenarios[scenario.value], route: routes[mode.value], steps, elapsed }
  samples.value = [result, ...samples.value]
}

function next() {
  trial.value = undefined
  mode.value = mode.value === 'page' ? 'action' : 'page'
}

function stop() {
  steps++
  finish({
    action: '—',
    target: '—',
    outcome: scenario.value === 'offline' ? '已停止' : '已取消',
  })
}

function count(event: Event) {
  if (event.target instanceof Element && event.target.closest('button'))
    steps++
}
</script>

<template>
  <div class="study-grid">
    <section class="notes">
      <div class="eyebrow">
        SYNRA / 交互试验
      </div>
      <h1>热键入口对比</h1>
      <p>两台模拟电脑，不会发送真实按键。按任务操作，比较两种入口的耗时和误触。</p>
      <fieldset :disabled="!!trial">
        <legend>入口</legend>
        <div class="switch">
          <button v-for="(label, key) in routes" :key="key" type="button" :aria-pressed="mode === key" @click="mode = key">
            {{ label }}
          </button>
        </div>
        <label for="task">任务</label>
        <select id="task" v-model="scenario">
          <option v-for="(label, key) in scenarios" :key="key" :value="key">
            {{ label }}
          </option>
        </select>
      </fieldset>
      <button v-if="!trial" type="button" class="run" @click="begin">
        开始计时
      </button>
      <button v-else-if="!finished" type="button" class="alternative" @click="stop">
        停止，不发送
      </button>
      <button v-else type="button" class="run" @click="next">
        换一个入口
      </button>
      <p v-if="finished && samples[0]" role="status">
        {{ samples[0].outcome }} · {{ samples[0].steps }} 步 · {{ (samples[0].elapsed / 1000).toFixed(2) }} 秒
      </p>
    </section>
    <section class="screen" aria-label="模拟操作区">
      <div v-if="trial" :inert="finished" @click.capture="count" @change.capture="steps++">
        <Entry :mode="mode" :trial="trial" />
      </div>
      <div v-else class="brief">
        <ShortcutIcon shortcut="copy" />
        <h2>{{ scenarios[scenario] }}</h2>
        <p>开始后，请在这里操作。</p>
      </div>
    </section>
    <section class="results">
      <div class="workspace-row">
        <h2>本次记录</h2>
        <button v-if="samples.length" class="alternative" type="button" @click="samples = []">
          清空
        </button>
      </div>
      <p v-if="!samples.length">
        计时到首次发出指令或停止。计时期间点击按钮或更换电脑各计一步。
      </p>
      <ol aria-live="polite">
        <li v-for="(row, index) in samples" :key="samples.length - index">
          <strong>{{ row.route }} · {{ row.outcome }}</strong>
          <span>{{ row.steps }} 步 {{ (row.elapsed / 1000).toFixed(2) }} 秒</span>
          <small>{{ row.task }} / {{ row.target }} · {{ row.action }}</small>
        </li>
      </ol>
    </section>
  </div>
</template>
