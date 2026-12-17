import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, expect, it } from 'vitest'
import Study from './Study.vue'

const panels: ReturnType<typeof mount>[] = []
afterEach(() => {
  panels.splice(0).forEach(panel => panel.unmount())
})

async function begin(mode: 'page' | 'action', scenario: string) {
  const panel = mount(Study)
  panels.push(panel)
  await panel.get('#task').setValue(scenario)
  if (mode === 'action')
    await panel.get('.switch button:last-child').trigger('click')
  await panel.get('.notes > .run').trigger('click')
  expect(panel.findAll('.results li')).toHaveLength(0)
  return panel
}

it('opening a page only shows the controls, and requires an explicit target', async () => {
  const panel = await begin('page', 'normal')
  await panel.get('.tile button').trigger('click')
  await flushPromises()
  await panel.get('[data-testid="shortcut-copy"]').trigger('click')
  expect(panel.findAll('.results li')).toHaveLength(0)
  const select = panel.get<HTMLSelectElement>('#target-computer')
  await select.setValue(select.element.options[1]!.value)
  await panel.get('[data-testid="shortcut-copy"]').trigger('click')
  await flushPromises()
  expect(panel.get('.results li').text()).toContain('打开插件 · 已执行')
  expect(panel.get('.shortcut-feedback').text()).toContain('书房电脑 · 复制 · 已执行')
})

it('records one step for a pinned action and identifies wrong-target activation', async () => {
  const panel = await begin('action', 'change')
  expect(panel.get('.tile').text()).toContain('复制 · 书房电脑')
  await panel.get('.tile button').trigger('click')
  await flushPromises()
  expect(panel.get('.results li').text()).toContain('直接执行 · 目标不符')
  expect(panel.get('.results li').text()).toContain('1 步')
})

it('keeps the pinned target offline without picking another device', async () => {
  const panel = await begin('action', 'offline')
  expect(panel.get('.tile button').attributes('disabled')).toBeDefined()
  await panel.get('.notes > .alternative').trigger('click')
  expect(panel.get('.results li').text()).toContain('已停止')
})

it('reports a refusal on the same target with no success feedback', async () => {
  const panel = await begin('action', 'denied')
  await panel.get('.tile button').trigger('click')
  await flushPromises()
  expect(panel.get('.results li').text()).toContain('已拒绝')
  expect(panel.get('.screen').text()).toContain('书房电脑 · 复制 · 请在电脑端')
  expect(panel.get('.screen').text()).not.toContain('已执行')
})
