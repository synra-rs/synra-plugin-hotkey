import type { HotkeyHost } from './host'
import type { Shortcut } from './shortcuts'
import { onScopeDispose, ref } from 'vue'
import { messageFor } from './host'
import { failureMessage, useRemote } from './remote'
import { useTiming } from './timing'

interface Target {
  deviceId: string
  displayName: string
  online: boolean
  platform: string
}

export function useShortcutBoard(host: HotkeyHost | undefined, target: () => Target | undefined) {
  const execute = useRemote(host)
  const timing = useTiming()
  const pending = ref(new Set<string>())
  const pressed = ref('')
  const feedback = ref<{ tone: 'success' | 'error', text: string }>()
  let pressedTimer: ReturnType<typeof setTimeout> | undefined
  let latest = 0

  async function send(shortcut: Shortcut) {
    const computer = target()
    if (!host || !computer?.online || pending.value.has(shortcut.id))
      return

    const ticket = ++latest
    pending.value.add(shortcut.id)
    feedback.value = undefined
    pressed.value = shortcut.id
    const record = timing.begin()
    const finish = (outcome: 'success' | 'error' | 'timeout', text: string) => {
      if (ticket === latest) {
        feedback.value = {
          tone: outcome === 'timeout' ? 'error' : outcome,
          text: `${computer.displayName} · ${shortcut.title} · ${text}`,
        }
      }
      record?.(outcome, ticket === latest)
    }
    clearTimeout(pressedTimer)
    pressedTimer = setTimeout(() => {
      pressed.value = ''
    }, 180)

    try {
      const response = await execute({
        target: computer.deviceId,
        shortcutId: shortcut.id,
        platform: computer.platform,
      })
      if (!response)
        finish('timeout', messageFor('timeout'))
      else if (response.status === 'ok')
        finish('success', '已执行')
      else
        finish('error', failureMessage({ code: response.code ?? 'internal', message: response.message }))
    }
    catch (reason: unknown) {
      finish('error', failureMessage(reason))
    }
    finally {
      pending.value.delete(shortcut.id)
    }
  }

  function clearFeedback() {
    timing.stop()
    latest++
    feedback.value = undefined
  }

  onScopeDispose(() => {
    clearTimeout(pressedTimer)
    clearFeedback()
  })
  return { pending, pressed, feedback, clearFeedback, send, timing }
}
