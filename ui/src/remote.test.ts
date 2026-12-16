import type { HotkeyHost } from './host'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'
import { failureMessage, useRemote } from './remote'

describe('remote failure messages', () => {
  it('explains the separate host policy for key simulation', () => {
    expect(failureMessage({ code: 'badArgument', message: 'simulating keys is not enabled; the user has to turn it on in settings' })).toContain('允许插件模拟按键')
  })
})

describe('remote execution receipts', () => {
  const action = { shortcutId: 'copy', platform: 'windows', target: 'computer' }
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  function setup() {
    const scope = effectScope()
    const unsubscribe = vi.fn()
    const sent: string[] = []
    const results = new Map<string, unknown>()
    let notify!: (payload: unknown) => void
    const subscribe = vi.fn((topic: string, handler: typeof notify) => {
      expect(topic).toBe('_plugin.@synra-plugin/hotkey.ready')
      notify = handler
      return unsubscribe
    })
    const invoke = vi.fn(async (name: string, { requestId }: { requestId: string }) => {
      if (name === 'hotkey.execute') {
        sent.push(requestId)
        return { requestId, status: 'queued' }
      }
      expect(name).toBe('hotkey.take-response')
      return results.get(requestId)
    })
    const host = { event: { subscribe }, self: { invoke } } as unknown as HotkeyHost
    const execute = scope.run(() => useRemote(host))!
    return { execute, scope, sent, results, invoke, subscribe, unsubscribe, signal: (id: string) => notify({ requestId: id }) }
  }

  it('routes out of order replies and ignores unknown and duplicate notices', async () => {
    const panel = setup()
    const first = panel.execute(action)
    const second = panel.execute({ ...action, shortcutId: 'paste' })
    const [copy, paste] = panel.sent
    expect(copy).not.toBe(paste)
    expect(panel.subscribe).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(1000)
    panel.signal('unknown')
    expect(panel.invoke).toHaveBeenCalledTimes(2)
    panel.results.set(paste, { requestId: paste, status: 'error', code: 'unsupported' })
    panel.signal(paste)
    panel.signal(paste)
    await expect(second).resolves.toMatchObject({ requestId: paste, status: 'error' })
    panel.results.set(copy, { requestId: copy, status: 'ok' })
    panel.signal(copy)
    await expect(first).resolves.toMatchObject({ requestId: copy, status: 'ok' })
    expect(panel.invoke).toHaveBeenCalledTimes(4)
    expect(vi.getTimerCount()).toBe(0)
    panel.scope.stop()
    expect(panel.unsubscribe).toHaveBeenCalledOnce()
  })

  it('recovers a lost notification with a single read without repeating execution', async () => {
    const panel = setup()
    const response = panel.execute(action)
    const [id] = panel.sent
    panel.results.set(id, { requestId: id, status: 'ok' })
    await vi.advanceTimersByTimeAsync(5000)
    await expect(response).resolves.toMatchObject({ requestId: id, status: 'ok' })
    expect(panel.sent).toHaveLength(1)
    expect(panel.invoke).toHaveBeenCalledTimes(2)
    panel.scope.stop()
  })

  it('reads again if a receipt arrives while the recovery read returns empty', async () => {
    const panel = setup()
    const response = panel.execute(action)
    const [id] = panel.sent
    await vi.advanceTimersByTimeAsync(100)
    vi.advanceTimersByTime(4400)
    expect(panel.invoke).toHaveBeenCalledTimes(2)
    panel.results.set(id, { requestId: id, status: 'ok' })
    panel.signal(id)
    await vi.advanceTimersByTimeAsync(500)
    await expect(response).resolves.toMatchObject({ requestId: id, status: 'ok' })
    expect(panel.sent).toHaveLength(1)
    panel.scope.stop()
  })

  it('reconnects a silent stream after the last concurrent request finishes', async () => {
    const panel = setup()
    const first = panel.execute(action)
    await vi.advanceTimersByTimeAsync(1000)
    const second = panel.execute({ ...action, shortcutId: 'paste' })
    await vi.advanceTimersByTimeAsync(4000)
    await expect(first).resolves.toBeUndefined()
    expect(panel.unsubscribe).not.toHaveBeenCalled()
    const id = panel.sent[1]
    panel.results.set(id, { requestId: id, status: 'ok' })
    panel.signal(id)
    await expect(second).resolves.toMatchObject({ status: 'ok' })
    expect(panel.unsubscribe).toHaveBeenCalledOnce()
    const next = panel.execute(action)
    expect(panel.subscribe).toHaveBeenCalledTimes(2)
    panel.scope.stop()
    await expect(next).resolves.toBeUndefined()
  })

  it('never treats a mismatched receipt or queue acknowledgement as success', async () => {
    const panel = setup()
    const response = panel.execute(action)
    const [id] = panel.sent
    panel.results.set(id, { requestId: 'other', status: 'ok' })
    panel.signal(id)
    await vi.advanceTimersByTimeAsync(5000)
    await expect(response).resolves.toBeUndefined()
    expect(panel.sent).toHaveLength(1)
    panel.scope.stop()
  })

  it('cancels pending reads and ignores late notifications after closing', async () => {
    const panel = setup()
    const response = panel.execute(action)
    panel.scope.stop()
    panel.signal(panel.sent[0])
    await expect(response).resolves.toBeUndefined()
    await vi.advanceTimersByTimeAsync(5000)
    expect(panel.invoke).toHaveBeenCalledOnce()
  })
})
