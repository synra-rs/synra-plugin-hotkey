import type { DeviceTarget } from '@synra/client'
import { APP_PROFILE, createMockClient } from '@synra/testkit'
import { SHORTCUTS } from '../shortcuts'

export const scenarios = {
  normal: '在书房电脑上复制',
  change: '改在客厅电脑上复制',
  denied: '在书房电脑上复制，检查拒绝提示',
  offline: '书房电脑离线，停止操作',
}

export type Scenario = keyof typeof scenarios
export type Mode = 'page' | 'action'
export interface Attempt {
  target: string
  action: string
  outcome: '目标不符' | '动作不符' | '已执行' | '已拒绝' | '已停止' | '已取消'
}

const study = '11111111-1111-4111-8111-111111111111'
const living = '22222222-2222-4222-8222-222222222222'
const ready = '_plugin.@synra-plugin/hotkey.ready'

// Both routes use the same plugin dispatch and mock host. No access to native actions.
export function createTrial(scenario: Scenario, record: (attempt: Attempt) => void) {
  const pinned = { deviceId: study, displayName: '书房电脑', platform: 'windows', online: scenario !== 'offline' } as const
  const devices: DeviceTarget[] = [
    pinned,
    { deviceId: living, displayName: '客厅电脑', platform: 'windows', online: true },
  ]
  const host = createMockClient({
    devices,
    profile: APP_PROFILE,
    env: { hostKind: 'mobile', platform: 'android', locale: 'zh-CN', darkMode: false },
    capabilities: ['device:list', 'device:send:*', `event:subscribe:${ready}`],
  })
  host.stub('device', 'pluginStatus', 'enabled')
  const responses = new Map<string, object>()
  host.self.invoke = async <Args, Result>(method: string, args?: Args) => {
    if (!args || typeof args !== 'object' || !('requestId' in args) || typeof args.requestId !== 'string')
      throw new Error('Missing request ID')
    const { requestId } = args
    if (method === 'hotkey.take-response') {
      const response = responses.get(requestId)
      responses.delete(requestId)
      return response as Result
    }
    if (method !== 'hotkey.execute' || !('target' in args) || !('shortcutId' in args))
      throw new Error('Unexpected invocation')
    const target = devices.find(device => device.deviceId === args.target)
    const action = SHORTCUTS.find(shortcut => shortcut.id === args.shortcutId)
    if (!target?.online || !action)
      throw new Error('Invalid action or unavailable device')
    const expected = scenario === 'change' ? living : study
    let outcome: Attempt['outcome'] = '已执行'
    if (target.deviceId !== expected)
      outcome = '目标不符'
    else if (action.id !== 'copy')
      outcome = '动作不符'
    else if (scenario === 'denied')
      outcome = '已拒绝'
    record({ target: target.displayName, action: action.title, outcome })
    const response = scenario === 'denied'
      ? { requestId, status: 'error', message: 'simulating keys is not enabled' }
      : { requestId, status: 'ok' }
    responses.set(requestId, response)
    queueMicrotask(() => host.deliver(ready, { requestId }))
    return { requestId, status: 'queued' } as Result
  }
  return { host, pinned }
}
