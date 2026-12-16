import type { HotkeyHost } from './host'
import { onScopeDispose } from 'vue'
import { errorCode, messageFor } from './host'

export interface RemoteResponse {
  requestId: string
  status: 'ok' | 'error'
  code?: string
  message?: string
}

export function decodeRemoteResponse(value: unknown): RemoteResponse | undefined {
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    return undefined
  const row = value as Record<string, unknown>
  if (typeof row.requestId !== 'string' || (row.status !== 'ok' && row.status !== 'error'))
    return undefined
  return {
    requestId: row.requestId,
    status: row.status,
    code: typeof row.code === 'string' ? row.code : undefined,
    message: typeof row.message === 'string' ? row.message : undefined,
  }
}

const READY = '_plugin.@synra-plugin/hotkey.ready'
const TIMEOUT_MS = 5000

interface Execution {
  target: string
  platform: string
  shortcutId: string
}

/** One page subscription, with separate deadlines for concurrent shortcuts. */
export function useRemote(host: HotkeyHost | undefined) {
  const pending = new Map<string, { read: () => void, cancel: () => void }>()
  let unsubscribe: (() => void) | undefined
  let missedNotice = false

  function notify(payload: unknown) {
    if (!payload || typeof payload !== 'object' || !('requestId' in payload) || typeof payload.requestId !== 'string')
      return
    pending.get(payload.requestId)?.read()
  }

  function disconnect() {
    unsubscribe?.()
    unsubscribe = undefined
    missedNotice = false
  }

  onScopeDispose(() => {
    disconnect()
    for (const entry of pending.values())
      entry.cancel()
    pending.clear()
  })

  return async (args: Execution): Promise<RemoteResponse | undefined> => {
    if (!host)
      return undefined
    unsubscribe ??= host.event.subscribe(READY, notify)
    // A page counter can repeat after reopening while a previous response is still in flight.
    const requestId = crypto.getRandomValues(new Uint32Array(4)).join('-')
    const { self } = host
    const response = new Promise<RemoteResponse | undefined>((resolve, reject) => {
      let queued = false
      let notified = false
      let reading = false
      const read = async () => {
        notified = true
        if (!queued || reading || !pending.has(requestId))
          return
        notified = false
        reading = true
        try {
          const result = decodeRemoteResponse(await self.invoke('hotkey.take-response', { requestId }))
          if (result?.requestId === requestId) {
            resolve(result)
            notified = false
          }
        }
        catch {
          // A failed result read never resends the shortcut.
        }
        finally {
          reading = false
          if (notified)
            void read()
        }
      }
      pending.set(requestId, { read: () => void read(), cancel: () => resolve(undefined) })
      void self.invoke('hotkey.execute', { ...args, requestId }).then((answer) => {
        if (!answer || typeof answer !== 'object' || !('requestId' in answer) || answer.requestId !== requestId
          || !('status' in answer) || answer.status !== 'queued') {
          reject(new Error('invalid_queue_response'))
          return
        }
        queued = true
        if (notified)
          void read()
      }, reject)
    })
    // A failed stream can stop silently. Keep it for concurrent requests, then reconnect on demand.
    const recovery = setTimeout(() => {
      missedNotice = true
      pending.get(requestId)?.read()
    }, TIMEOUT_MS - 500)
    const deadline = setTimeout(() => pending.get(requestId)?.cancel(), TIMEOUT_MS)
    try {
      return await response
    }
    finally {
      clearTimeout(recovery)
      clearTimeout(deadline)
      pending.delete(requestId)
      if (missedNotice && pending.size === 0)
        disconnect()
    }
  }
}

export function failureMessage(reason: unknown): string {
  const message = typeof reason === 'string'
    ? reason
    : typeof reason === 'object' && reason !== null && 'message' in reason && typeof reason.message === 'string'
      ? reason.message
      : ''
  if (/simulating keys is not enabled/i.test(message))
    return '请在电脑端 Synra 设置中开启“允许插件模拟按键”，再重试。'
  return messageFor(errorCode(reason))
}
