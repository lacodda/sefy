import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react'
import { ArrowDownToLine } from 'lucide-react'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { Notes } from '@/components/Notes'
import { missedReleases } from '@/components/ui/release-notes'
import { UpdateDialog } from '@/components/ui/update-dialog'
import * as ipc from '@/ipc'
import type { Bringing, Channel, Newer, Program } from '@/ipc'
import { unexpected } from '@/lib/copies'
import { size } from '@/lib/format'
import { text } from '@/text'

/** The event the process sends while a release is coming down
 * (`updating::PROGRESS`). */
export const UPDATE_PROGRESS_EVENT = 'update-progress'

/** What is known of a newer sefy. Nothing is, until somebody asks. */
export type Standing =
  | { at: 'unasked' }
  | { at: 'asking' }
  | { at: 'latest' }
  | { at: 'newer'; newer: Newer }
  | { at: 'failed'; message: string }

interface Updates {
  /** Which sefy this is; `null` until the process has said. */
  program: Program | null
  /** Which releases the question is about. Kept nowhere: a window that starts
   * goes on with the channel it came from. */
  channel: Channel
  choose: (channel: Channel) => void
  standing: Standing
  /** Asks the releases. Only ever because a button was pressed. */
  look: () => void
  /** Shows what the newer one brings. */
  offer: () => void
}

const Context = createContext<Updates | null>(null)

export function useUpdates(): Updates {
  const updates = useContext(Context)
  if (updates === null) throw new Error('useUpdates outside Updates')
  return updates
}

/** What an update is at, once pressed. */
type Going = { at: 'bringing'; bytes: number } | { at: 'done' }

/**
 * A newer sefy: what is known of it, and the dialog that puts it in place.
 *
 * Over the whole window rather than in Settings, because the vault can lock by
 * itself while a release comes down, and the word on how that ended must not go
 * with the screen it was started from.
 */
export function Updates({ children }: { children: ReactNode }) {
  const [program, setProgram] = useState<Program | null>(null)
  const [chosen, setChosen] = useState<Channel | null>(null)
  const [standing, setStanding] = useState<Standing>({ at: 'unasked' })
  const [offered, setOffered] = useState(false)
  const channel = chosen ?? program?.channel ?? 'stable'

  useEffect(() => {
    let live = true
    ipc
      .thisProgram()
      .then((found) => live && setProgram(found))
      .catch(() => undefined)
    return () => {
      live = false
    }
  }, [])

  const choose = useCallback((next: Channel) => {
    setChosen(next)
    // What was heard was the answer to the other question.
    setStanding({ at: 'unasked' })
  }, [])

  const look = useCallback(() => {
    setStanding({ at: 'asking' })
    ipc
      .lookForUpdate(channel)
      .then((newer) => setStanding(newer === null ? { at: 'latest' } : { at: 'newer', newer }))
      .catch((cause: unknown) =>
        setStanding({ at: 'failed', message: (ipc.isFailure(cause) ? cause : unexpected(cause)).message }),
      )
  }, [channel])

  const offer = useCallback(() => setOffered(true), [])
  const updates = useMemo(
    () => ({ program, channel, choose, standing, look, offer }),
    [program, channel, choose, standing, look, offer],
  )

  return (
    <Context value={updates}>
      {children}
      {offered && program !== null && standing.at === 'newer' ? (
        <Offer program={program} newer={standing.newer} onClose={() => setOffered(false)} />
      ) : null}
    </Context>
  )
}

/** What the newer one brings, and the press that puts it in this one's place. */
function Offer({ program, newer, onClose }: { program: Program; newer: Newer; onClose: () => void }) {
  const [going, setGoing] = useState<Going | null>(null)
  const [problem, setProblem] = useState<string | null>(null)

  const update = async () => {
    setProblem(null)
    setGoing({ at: 'bringing', bytes: 0 })
    const stop = await getCurrentWebviewWindow().listen<Bringing>(UPDATE_PROGRESS_EVENT, ({ payload }) =>
      setGoing({ at: 'bringing', bytes: payload.bytes }),
    )
    try {
      await ipc.update()
      setGoing({ at: 'done' })
    } catch (cause) {
      setProblem((ipc.isFailure(cause) ? cause : unexpected(cause)).message)
      setGoing(null)
    } finally {
      stop()
    }
  }

  return (
    <UpdateDialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={text.updates.sefy(newer.version)}
      description={
        newer.byHand ? (
          <>
            {text.updates.byHand} <span className="font-mono text-sm break-all text-text select-text">{newer.page}</span>
          </>
        ) : (
          text.updates.whatHappens
        )
      }
      releases={missedReleases(newer.brings, program.version, newer.version).map(({ version, released, notes }) => ({
        version,
        meta: released,
        children: <Notes notes={notes} />,
      }))}
      warning={newer.early ? text.updates.early : undefined}
      progress={
        going === null
          ? undefined
          : going.at === 'done'
            ? { said: text.updates.done, done: true }
            : {
                icon: <ArrowDownToLine aria-hidden />,
                said: text.updates.bringing,
                amount: going.bytes === 0 ? undefined : size(going.bytes),
              }
      }
      error={problem === null ? undefined : text.updates.failed(problem)}
      onUpdate={() => void update()}
      // A copy that does not replace itself has nothing to press but the way out.
      action={newer.byHand ? <></> : undefined}
      labels={{
        notes: text.updates.notes,
        cancel: newer.byHand ? text.updates.close : text.settings.cancel,
        update: text.updates.update,
        updating: text.updates.updating,
      }}
    />
  )
}
