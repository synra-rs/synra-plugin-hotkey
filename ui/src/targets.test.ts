import type { HotkeyHost } from './host'
import { describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'
import { decodeTargets, TARGET_TIMEOUT_MS, useTargets } from './targets'

describe('target decoding', () => {
  it('keeps only the bounded device shape', () => {
    expect(decodeTargets([
      {
        deviceId: '11111111-1111-4111-8111-111111111111',
        displayName: '我的电脑',
        platform: 'windows',
        online: true,
      },
    ])).toHaveLength(1)
  })

  it('rejects duplicate or malformed devices', () => {
    expect(() => decodeTargets([
      {
        deviceId: 'bad',
        displayName: '电脑',
        platform: 'windows',
        online: true,
      },
    ])).toThrow('invalid_devices')
  })
})

it('allows a fresh read after a request times out and ignores a late response', async () => {
  vi.useFakeTimers()
  const scope = effectScope()
  let resolveLate!: (value: unknown) => void
  const late = new Promise((resolve) => {
    resolveLate = resolve
  })
  const computer = {
    deviceId: '11111111-1111-4111-8111-111111111111',
    displayName: '我的电脑',
    platform: 'windows',
    online: true,
  }
  const list = vi.fn().mockReturnValueOnce(late).mockResolvedValueOnce([computer])
  const targets = scope.run(() => useTargets({ device: { list } } as unknown as HotkeyHost))!
  try {
    const first = targets.refresh()
    await vi.advanceTimersByTimeAsync(TARGET_TIMEOUT_MS)
    await first
    expect(targets.error.value).toBe('timeout')
    expect(targets.pending.value).toBe(false)
    await targets.refresh()
    resolveLate([])
    await late
    expect(targets.devices.value).toEqual([computer])
    expect(targets.error.value).toBe('')
  }
  finally {
    scope.stop()
    vi.useRealTimers()
  }
})
