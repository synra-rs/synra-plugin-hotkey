import { describe, expect, it } from 'vitest'
import { chordLabel, defaultOrder, moveItem, normalizeOrder, SHORTCUTS } from './shortcuts'

describe('shortcut ordering', () => {
  it('keeps built-ins and appends missing ids after a saved partial order', () => {
    expect(normalizeOrder(['paste', 'paste', 'unknown', 'copy'])).toEqual([
      'paste',
      'copy',
      'cut',
      'undo',
      'redo',
      'select-all',
      'save',
      'find',
      'open-folder',
    ])
  })

  it('moves one item without mutating the saved order', () => {
    const order = defaultOrder()
    expect(moveItem(order, 0, 2).slice(0, 3)).toEqual(['cut', 'paste', 'copy'])
    expect(order.slice(0, 3)).toEqual(['copy', 'cut', 'paste'])
  })
})

it('displays the chord the receiver uses on the selected platform', () => {
  const copy = SHORTCUTS.find(shortcut => shortcut.id === 'copy')!
  const folder = SHORTCUTS.find(shortcut => shortcut.id === 'open-folder')!
  const redo = SHORTCUTS.find(shortcut => shortcut.id === 'redo')!
  expect(chordLabel(redo, 'macos')).toBe('Cmd Shift Z')
  expect(chordLabel(redo, 'windows')).toBe('Ctrl Y')
  expect(chordLabel(copy, 'macos')).toBe('Cmd C')
  expect(chordLabel(folder, 'macos')).toBe('Cmd Shift G')
  expect(chordLabel(folder, 'linux')).toBe('Super E')
  expect(chordLabel(folder, 'desktop')).toBe('Win E')
})
