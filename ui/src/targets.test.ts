import type { HotkeyHost } from './host'
import { describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'
import { decodeTargets, TARGET_TIMEOUT_MS, useTargets } from './targets'

const computer = {
  deviceId: '11111111-1111-4111-8111-111111111111',
  displayName: '我的电脑',
  platform: 'windows',
  online: true,
}
const phone = {
  deviceId: '22222222-2222-4222-8222-222222222222',
  displayName: '手机',
  platform: 'android',
  online: true,
}

describe('target decoding', () => {
  it('keeps only the bounded device shape', () => {
    expect(decodeTargets([{ ...computer, extra: 'ignored' }])).toStrictEqual([computer])
  })

  it.each(['android', 'ios', 'headless'])('skips a valid %s peer without hiding computers', (platform) => {
    const peer = { ...phone, platform }
    const offline = { ...computer, deviceId: '33333333-3333-4333-8333-333333333333', platform: 'desktop', online: false }
    expect(decodeTargets([peer, computer, offline])).toEqual([computer, offline])
    expect(decodeTargets([peer])).toEqual([])
  })

  it('checks the entire snapshot before excluding ineligible peers', () => {
    expect(() => decodeTargets([phone, { ...computer, deviceId: phone.deviceId }])).toThrow('invalid_devices')
    expect(() => decodeTargets([{ ...phone, deviceId: 'bad' }])).toThrow('invalid_devices')
    expect(() => decodeTargets([{ ...phone, online: 1 }])).toThrow('invalid_devices')
    expect(() => decodeTargets([{ ...phone, platform: 'unknown' }])).toThrow('invalid_devices')
  })
})

it('allows a fresh read after a request times out and ignores a late response', async () => {
  vi.useFakeTimers()
  const scope = effectScope()
  let resolveLate!: (value: unknown) => void
  const late = new Promise((resolve) => {
    resolveLate = resolve
  })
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
