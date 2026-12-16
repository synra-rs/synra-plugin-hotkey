import { nextTick, ref, shallowRef } from 'vue'

type Outcome = 'success' | 'error' | 'timeout'
interface Sample {
  pressed?: number
  result?: number
  feedback?: number
  outcome?: Outcome
}

function distribution(name: string, values: number[]) {
  values.sort((a, b) => a - b)
  const percentile = (rank: number) => values[Math.ceil(rank * values.length) - 1].toFixed(1)
  return values.length
    ? `${name} · ${values.length} 次 · P50 ${percentile(0.5)} · P95 ${percentile(0.95)} · P99 ${percentile(0.99)}`
    : undefined
}

/** One bounded run per target. Keep only durations and outcomes, never keys or device ids. */
export function useTiming() {
  const recording = ref(false)
  const report = shallowRef<string[]>([])
  const samples: Sample[] = []

  function start() {
    report.value = []
    recording.value = true
  }

  function stop() {
    if (!recording.value)
      return
    recording.value = false
    const successful = samples.filter(sample => sample.outcome === 'success')
    const errors = samples.filter(sample => sample.outcome === 'error').length
    const timeouts = samples.filter(sample => sample.outcome === 'timeout').length
    const pending = samples.length - successful.length - errors - timeouts
    report.value = [
      `成功 ${successful.length} 次 · 失败 ${errors} 次 · 超时 ${timeouts} 次 · 未完成 ${pending} 次`,
      distribution('按下提示', samples.flatMap(sample => sample.pressed ?? [])),
      distribution('成功回执', successful.flatMap(sample => sample.result ?? [])),
      distribution('成功提示', successful.flatMap(sample => sample.feedback ?? [])),
    ].filter((row): row is string => !!row)
    samples.length = 0
  }

  function begin() {
    if (!recording.value || samples.length >= 100)
      return
    const started = performance.now()
    const sample: Sample = {}
    samples.push(sample)
    // The board schedules its pressed state before calling begin.
    void nextTick(() => {
      sample.pressed = performance.now() - started
    })
    return (outcome: Outcome, visible: boolean) => {
      sample.result = performance.now() - started
      sample.outcome = outcome
      if (visible) {
        void nextTick(() => {
          sample.feedback = performance.now() - started
        })
      }
    }
  }

  return { begin, start, stop, recording, report }
}
