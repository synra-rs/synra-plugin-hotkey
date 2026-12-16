import type { HotkeyHost } from './host'
import { deviceOptions, useDeviceOptions } from '@synra/theme/vue'
import { computed } from 'vue'
import { errorCode } from './host'

export function decodeTargets(value: unknown) {
  return deviceOptions(value, (device, platform) => {
    if (platform === 'android' || platform === 'ios' || platform === 'headless')
      return undefined
    if (platform !== 'windows' && platform !== 'macos' && platform !== 'linux' && platform !== 'desktop')
      throw new Error('invalid_devices')
    return { ...device, platform }
  })
}

export function useTargets(host: HotkeyHost | undefined) {
  const options = useDeviceOptions(host?.device, decodeTargets)
  const error = computed(() => {
    if (!host)
      return 'bridge_unavailable'
    const reason = options.failure.value
    return reason ? errorCode(reason) : ''
  })
  return { ...options, error }
}
