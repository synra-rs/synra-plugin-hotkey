import { expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { useTiming } from './timing'

it('separates response and DOM timing and excludes errors from success percentiles', async () => {
  const timing = useTiming()
  expect(timing.begin()).toBeUndefined()
  const now = vi.spyOn(performance, 'now').mockReturnValue(0)
  try {
    timing.start()
    const done = timing.begin()!
    now.mockReturnValue(2)
    await nextTick()
    now.mockReturnValue(12)
    done('success', true)
    now.mockReturnValue(14)
    await nextTick()
    timing.begin()!('error', true)
    timing.begin()!('timeout', true)
    const late = timing.begin()!
    timing.stop()
    expect(timing.report.value[0]).toBe('成功 1 次 · 失败 1 次 · 超时 1 次 · 未完成 1 次')
    expect(timing.report.value[2]).toContain('成功回执 · 1 次 · P50 12.0')
    expect(timing.report.value[3]).toContain('成功提示 · 1 次 · P50 14.0')
    timing.start()
    late('success', true)
    timing.stop()
    expect(timing.report.value[0]).toContain('成功 0 次')
  }
  finally {
    now.mockRestore()
  }
})

it('bounds the sample count and excludes superseded feedback', async () => {
  const timing = useTiming()
  timing.start()
  for (let i = 0; i < 100; i++)
    timing.begin()!('success', false)
  expect(timing.begin()).toBeUndefined()
  await nextTick()
  timing.stop()
  expect(timing.report.value.join(' ')).toContain('成功回执 · 100 次')
  expect(timing.report.value.join(' ')).not.toContain('成功提示')
})
