import type { DeviceTarget } from '@synra/client'
import type { HotkeyHost } from './host'
import { computed, onScopeDispose, shallowRef } from 'vue'
import { errorCode } from './host'

export const TARGET_TIMEOUT_MS = 8000
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i
type Computer = Pick<DeviceTarget, 'deviceId' | 'displayName' | 'online'> & {
  platform: 'windows' | 'macos' | 'linux' | 'desktop'
}

export function decodeTargets(value: unknown): Computer[] {
  if (!Array.isArray(value) || value.length > 256)
    throw new Error('invalid_devices')
  const seen = new Set<string>()
  const computers: Computer[] = []
  for (const item of value) {
    if (typeof item !== 'object' || item === null || Array.isArray(item))
      throw new Error('invalid_devices')
    const row = item as Record<string, unknown>
    if (typeof row.deviceId !== 'string' || !uuid.test(row.deviceId) || seen.has(row.deviceId)
      || typeof row.displayName !== 'string' || !row.displayName.trim() || row.displayName.length > 256
      || typeof row.online !== 'boolean') {
      throw new Error('invalid_devices')
    }
    seen.add(row.deviceId)
    // All peers share one ID namespace, including those that cannot receive shortcuts.
    const platform = row.platform
    if (platform === 'android' || platform === 'ios' || platform === 'headless')
      continue
    if (platform !== 'windows' && platform !== 'macos' && platform !== 'linux' && platform !== 'desktop')
      throw new Error('invalid_devices')
    computers.push({
      deviceId: row.deviceId as DeviceTarget['deviceId'],
      displayName: row.displayName,
      platform,
      online: row.online,
    })
  }
  return computers
}

export function useTargets(host: HotkeyHost | undefined) {
  const devices = shallowRef<Computer[]>([])
  const selectedId = shallowRef('')
  const selected = computed(() => devices.value.find(device => device.deviceId === selectedId.value))
  const pending = shallowRef(false)
  const error = shallowRef(host ? '' : 'bridge_unavailable')
  let disposed = false
  let active = false
  let generation = 0
  let timer: ReturnType<typeof setTimeout> | undefined

  function invalidate() {
    generation++
    clearTimeout(timer)
    devices.value = []
    selectedId.value = ''
  }

  async function refresh() {
    if (!host || active || disposed)
      return
    active = true
    pending.value = true
    error.value = ''
    const current = ++generation
    try {
      const timeout = new Promise<never>((_, reject) => {
        timer = setTimeout(() => reject(new Error('timeout')), TARGET_TIMEOUT_MS)
      })
      const answer = await Promise.race([host.device.list(), timeout])
      if (current === generation && !disposed) {
        devices.value = decodeTargets(answer)
        if (!devices.value.some(device => device.deviceId === selectedId.value))
          selectedId.value = ''
      }
    }
    catch (reason: unknown) {
      if (current === generation && !disposed) {
        invalidate()
        error.value = reason instanceof Error && reason.message === 'invalid_devices'
          ? reason.message
          : errorCode(reason)
      }
    }
    finally {
      clearTimeout(timer)
      active = false
      if (!disposed)
        pending.value = false
    }
  }

  onScopeDispose(() => {
    disposed = true
    invalidate()
  })

  return { devices, selectedId, selected, pending, error, refresh }
}
