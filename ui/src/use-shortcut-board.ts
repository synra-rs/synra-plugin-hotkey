import type { HotkeyHost } from './host'
import type { Shortcut } from './shortcuts'
import { onScopeDispose, ref } from 'vue'
import { messageFor } from './host'
import { failureMessage, waitForRemoteResponse } from './remote'

interface Target {
  deviceId: string
  online: boolean
  platform: string
}

export function useShortcutBoard(host: HotkeyHost | undefined, target: () => Target | undefined) {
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
    const finish = (tone: 'success' | 'error', text: string) => {
      if (ticket === latest)
        feedback.value = { tone, text }
    }
    pending.value.add(shortcut.id)
    feedback.value = undefined
    pressed.value = shortcut.id
    clearTimeout(pressedTimer)
    pressedTimer = setTimeout(() => {
      pressed.value = ''
    }, 180)

    try {
      const requestId = host.requestId()
      const queued = await host.self.invoke('hotkey.execute', {
        target: computer.deviceId,
        requestId,
        shortcutId: shortcut.id,
        platform: computer.platform,
      })
      if (typeof queued !== 'object' || queued === null || !('requestId' in queued) || queued.requestId !== requestId)
        throw new Error('invalid_queue_response')
      const response = await waitForRemoteResponse(host, requestId)
      if (!response)
        finish('error', messageFor('timeout'))
      else if (response.status === 'ok')
        finish('success', `电脑已执行「${shortcut.title}」。`)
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
    latest++
    feedback.value = undefined
  }

  onScopeDispose(() => {
    clearTimeout(pressedTimer)
    clearFeedback()
  })
  return { pending, pressed, feedback, clearFeedback, send }
}
