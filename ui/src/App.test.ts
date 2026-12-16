import type { HotkeyHost } from './host'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it } from 'vitest'
import App from './App.vue'

const computer = {
  deviceId: '11111111-1111-4111-8111-111111111111',
  displayName: '我的电脑',
  platform: 'windows',
  online: true,
} as const

function hostWith(calls: Array<{ action: string, args: unknown }>): HotkeyHost {
  let notify: ((payload: unknown) => void) | undefined
  return {
    env: {
      hostKind: () => 'mobile',
      platform: () => 'android',
      locale: () => 'zh-CN',
      darkMode: () => false,
      appVersion: () => '0.1.0',
      sdkVersion: () => '1.0.0',
      platformSupports: () => false,
      hostSupports: () => false,
      can: () => true,
    },
    device: {
      list: async () => [computer],
      send: async () => undefined,
      broadcast: async () => undefined,
      onChange: () => () => undefined,
      pick: async () => undefined,
      supported: [],
    },
    self: {
      async invoke(action: string, args?: unknown) {
        calls.push({ action, args })
        if (action === 'hotkey.execute') {
          notify?.(args)
          return { status: 'queued', requestId: (args as { requestId: string }).requestId }
        }
        return { status: 'ok', requestId: (args as { requestId: string }).requestId }
      },
      async actions() { return [] },
    },
    event: {
      subscribe(_: string, handler: (payload: unknown) => void) {
        notify = handler
        return () => {
          notify = undefined
        }
      },
    },
  } as unknown as HotkeyHost
}

describe('hotkey panel', () => {
  beforeEach(() => localStorage.clear())

  it('measures hotkey feedback only when requested', async () => {
    const calls: Array<{ action: string, args: unknown }> = []
    const wrapper = mount(App, { props: { host: hostWith(calls) } })
    await flushPromises()
    await wrapper.get('select').setValue(computer.deviceId)
    const button = wrapper.get('details button')
    await button.trigger('click')
    await wrapper.get('[data-testid="shortcut-copy"]').trigger('click')
    await flushPromises()
    await button.trigger('click')
    expect(wrapper.get('details').text()).toContain('成功回执 · 1 次')
    expect(wrapper.get('details').text()).toContain('成功提示 · 1 次')
    expect(calls.map(call => call.action)).toEqual(['hotkey.execute', 'hotkey.take-response'])
    wrapper.unmount()
  })

  it('keeps the old request bound to its original computer when the target changes', async () => {
    const calls: Array<{ action: string, args: unknown }> = []
    const host = hostWith(calls)
    const other = { ...computer, deviceId: '22222222-2222-4222-8222-222222222222', displayName: '另一台电脑' }
    type Snapshot = Awaited<ReturnType<typeof host.device.list>>
    host.device.list = async () => [computer, other] as unknown as Snapshot
    let change!: (devices: Snapshot) => void
    host.device.onChange = (handler) => {
      change = handler
      return () => {}
    }
    let finish!: () => void
    const original = host.self.invoke
    const gate = new Promise<void>((resolve) => {
      finish = resolve
    })
    host.self.invoke = async <Args, Result>(action: string, args?: Args) => {
      if (action === 'hotkey.take-response')
        await gate
      return original<Args, Result>(action, args)
    }
    const wrapper = mount(App, { props: { host } })
    await flushPromises()
    await wrapper.get('select').setValue(computer.deviceId)
    await wrapper.get('[data-testid="shortcut-copy"]').trigger('click')
    await flushPromises()
    await wrapper.get('select').setValue(other.deviceId)
    finish()
    await flushPromises()
    expect(calls[0].args).toMatchObject({ target: computer.deviceId })
    expect(wrapper.text()).not.toContain('电脑已执行')
    change([{ ...other, online: false }, computer] as unknown as Snapshot)
    await flushPromises()
    const copy = wrapper.get('[data-testid="shortcut-copy"]')
    expect(copy.attributes('aria-disabled')).toBe('true')
    await copy.trigger('click')
    await flushPromises()
    expect(calls).toHaveLength(2)
    change([computer] as unknown as Snapshot)
    await flushPromises()
    expect(wrapper.get('select').element.value).toBe('')
    wrapper.unmount()
  })

  it('opens with Chinese shortcut labels and dispatches a fixed shortcut id', async () => {
    const calls: Array<{ action: string, args: unknown }> = []
    const wrapper = mount(App, { props: { host: hostWith(calls) } })
    await flushPromises()
    expect(wrapper.text()).toContain('复制')
    expect(wrapper.get('[data-testid="shortcut-copy"] svg').attributes('aria-hidden')).toBe('true')
    await wrapper.get('#target-computer').setValue(computer.deviceId)
    await wrapper.get('[data-testid="shortcut-copy"]').trigger('click')
    await flushPromises()
    expect(calls.map(call => call.action)).toEqual(['hotkey.execute', 'hotkey.take-response'])
    expect(wrapper.text()).toContain('电脑已执行「复制」')
    expect(calls[0]?.args).toMatchObject({ target: computer.deviceId, shortcutId: 'copy', platform: 'windows' })
    wrapper.unmount()
  })

  it('switches between three and five columns without changing the shortcut list', async () => {
    const wrapper = mount(App, { props: { host: hostWith([]) } })
    await wrapper.get('.edit-button').trigger('click')
    await wrapper.get('.column-picker input[value="5"]').setValue()
    await wrapper.get('.edit-button').trigger('click')
    expect(wrapper.get('.shortcut-grid').attributes('data-columns')).toBe('5')
    expect(wrapper.text()).toContain('打开文件夹')
  })

  it('reorders shortcuts with buttons without dispatching them', async () => {
    const calls: Array<{ action: string, args: unknown }> = []
    const wrapper = mount(App, { props: { host: hostWith(calls) } })
    await flushPromises()
    await wrapper.get('#target-computer').setValue(computer.deviceId)
    await wrapper.get('.edit-button').trigger('click')
    await wrapper.get('[aria-label="下移复制"]').trigger('click')
    expect(wrapper.find('[data-testid="shortcut-copy"]').exists()).toBe(false)
    await wrapper.get('.edit-button').trigger('click')
    await flushPromises()
    expect(calls).toEqual([])
    expect(wrapper.findAll('.shortcut-card')[1]?.attributes('data-testid')).toBe('shortcut-copy')
  })
})
