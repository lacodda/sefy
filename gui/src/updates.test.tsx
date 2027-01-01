import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { emit } from '@tauri-apps/api/event'
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks'
import { describe, expect, it } from 'vitest'
import type { Failure, Newer } from '@/ipc'
import { ChannelRow, UpdateRow } from '@/screens/UpdateRow'
import { text } from '@/text'
import { UPDATE_PROGRESS_EVENT, Updates } from '@/updates'

/*
 * Looking for a newer sefy, against a bridge that answers as the process does.
 * What is held to here: nobody is asked until a button is pressed, an answer
 * that did not come is not "the latest", and an update that failed leaves the
 * button there with the reason beside it.
 */

const NEWER: Newer = {
  version: '0.27.0',
  early: false,
  page: 'https://example.com/releases/tag/v0.27.0',
  byHand: false,
  brings: [
    { version: '0.27.0', released: '2027-02-01', notes: '**`import` reads more.** A third kind\nof export.' },
    { version: '0.26.0', released: '2027-01-20', notes: '### Fixed\n\n- One thing\n  and its tail\n- Another' },
    { version: '0.25.0', released: '2027-01-02', notes: 'What is here already.' },
  ],
}

const OFFLINE: Failure = { kind: 'other', message: 'the releases could not be read: no such host' }

function bridge(answer: { newer?: Newer | null | Failure; update?: () => Promise<void>; channel?: 'stable' | 'alpha' }) {
  const asked: unknown[] = []
  mockWindows('main')
  mockIPC(
    async (cmd, args) => {
      switch (cmd) {
        case 'this_program':
          return { version: '0.25.0', channel: answer.channel ?? 'stable' }
        case 'look_for_update': {
          asked.push((args as Record<string, unknown>).channel)
          const newer = answer.newer ?? null
          if (newer !== null && 'kind' in newer) throw newer
          return newer
        }
        case 'update':
          return answer.update?.()
        default:
          return null
      }
    },
    { shouldMockEvents: true },
  )
  return asked
}

async function show() {
  const user = userEvent.setup()
  render(
    <Updates>
      <UpdateRow />
      <ChannelRow />
    </Updates>,
  )
  await screen.findByText('sefy 0.25.0')
  return user
}

describe('looking for a newer sefy', () => {
  it('asks nobody until the button is pressed', async () => {
    const asked = bridge({})
    const user = await show()
    expect(screen.getByRole('status')).toHaveTextContent(text.updates.unasked)
    expect(asked).toEqual([])
    await user.click(screen.getByRole('button', { name: text.updates.check }))
    await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent(text.updates.latest))
    expect(asked).toEqual(['stable'])
  })

  it('does not call an answer that never came the latest version', async () => {
    bridge({ newer: OFFLINE })
    const user = await show()
    await user.click(screen.getByRole('button', { name: text.updates.check }))
    await waitFor(() =>
      expect(screen.getByRole('status')).toHaveTextContent('The releases could not be read: no such host.'),
    )
    expect(screen.getByRole('button', { name: text.updates.check })).toBeEnabled()
  })

  it('goes on with the channel it came from, and forgets the answer about the other', async () => {
    const asked = bridge({ channel: 'alpha' })
    const user = await show()
    await user.click(screen.getByRole('button', { name: text.updates.check }))
    await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent(text.updates.latest))
    await user.click(screen.getByRole('combobox', { name: text.updates.channel }))
    await user.click(await screen.findByRole('option', { name: text.updates.channels.stable }))
    await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent(text.updates.unasked))
    await user.click(screen.getByRole('button', { name: text.updates.check }))
    await waitFor(() => expect(asked).toEqual(['alpha', 'stable']))
  })

  it('says it plainly when the way out of the early builds leads to a lower number', async () => {
    bridge({ newer: { ...NEWER, version: '0.24.0' } })
    const user = await show()
    await user.click(screen.getByRole('button', { name: text.updates.check }))
    await waitFor(() => expect(screen.getByRole('status')).toHaveTextContent(text.updates.back('0.24.0')))
  })
})

describe('updating', () => {
  async function offered(answer: Parameters<typeof bridge>[0]) {
    bridge(answer)
    const user = await show()
    await user.click(screen.getByRole('button', { name: text.updates.check }))
    await user.click(await screen.findByRole('button', { name: text.updates.see }))
    return { user, dialog: await screen.findByRole('dialog', { name: 'sefy 0.27.0' }) }
  }

  it('shows every release that was missed and none that was not', async () => {
    const { dialog } = await offered({ newer: NEWER })
    expect(within(dialog).getByRole('region', { name: '0.27.0' })).toHaveTextContent(
      'import reads more. A third kind of export.',
    )
    const missed = within(dialog).getByRole('region', { name: '0.26.0' })
    expect(within(missed).getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'One thing and its tail',
      'Another',
    ])
    expect(within(dialog).queryByText('What is here already.')).toBeNull()
  })

  it('says how much is here, and then that it starts over', async () => {
    let finish: () => void = () => undefined
    const { user, dialog } = await offered({
      newer: NEWER,
      update: () => new Promise((resolve) => (finish = resolve)),
    })
    await user.click(within(dialog).getByRole('button', { name: text.updates.update }))
    await within(dialog).findByText(text.updates.bringing)
    await act(() => emit(UPDATE_PROGRESS_EVENT, { bytes: 4_194_304 }))
    expect(await within(dialog).findByText(/^4(\.0)? /)).toBeInTheDocument()
    // Under way, it cannot be shut: that would hide the restart.
    await user.keyboard('{Escape}')
    expect(screen.getByRole('dialog', { name: 'sefy 0.27.0' })).toBeInTheDocument()
    await act(async () => finish())
    expect(await within(dialog).findByText(text.updates.done)).toBeInTheDocument()
  })

  it('leaves the button there, with the reason, when it did not work', async () => {
    const { user, dialog } = await offered({
      newer: NEWER,
      update: () => Promise.reject({ kind: 'other', message: 'the file was cut short' } satisfies Failure),
    })
    await user.click(within(dialog).getByRole('button', { name: text.updates.update }))
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('sefy was not updated: the file was cut short.')
    expect(within(dialog).getByRole('button', { name: text.updates.update })).toBeEnabled()
  })

  it('offers no button to a copy that does not replace itself, and says where to go', async () => {
    const { dialog } = await offered({ newer: { ...NEWER, byHand: true } })
    expect(within(dialog).getByText(NEWER.page)).toBeInTheDocument()
    expect(within(dialog).queryByRole('button', { name: text.updates.update })).toBeNull()
    expect(within(dialog).getByRole('button', { name: text.updates.close })).toBeInTheDocument()
  })

  it('warns that an early build is one', async () => {
    const { dialog } = await offered({ newer: { ...NEWER, early: true } })
    expect(within(dialog).getByText(text.updates.early)).toBeInTheDocument()
  })
})
