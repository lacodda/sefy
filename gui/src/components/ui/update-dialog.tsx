import type { ReactNode } from 'react'
import { cn } from 'dowel-ui'
import { Button } from './button'
import { Dialog, DialogActions, DialogClose, DialogDescription, DialogHeader, DialogPopup, DialogTitle } from './dialog'
import { Progress } from './progress'
import { ReleaseNotes, type ReleaseNote } from './release-notes'
import { ScrollArea } from './scroll-area'

/*
 * UpdateDialog - what a newer version brings, and the press that puts it in
 * this one's place.
 *
 * One window from the offer to the restart. The notes are every release the
 * person has missed, not the newest alone; what is going on and will be
 * stopped is said before the press, not asked about after it; and once
 * pressed, the window stays where it is and says what is being done, because
 * the next thing that happens is that the whole product closes. So while there
 * is `progress` it cannot be shut: that would hide a restart, not prevent it.
 *
 * It opens with the focus on the window itself. The first button in it
 * restarts the product, and an Enter that was on its way somewhere else must
 * not be the one that presses it.
 *
 * A failure is said here, and stays. Whoever pressed may have looked away
 * while it came down, and the button is there again to press.
 */

export interface UpdateProgress {
  /** The product's icon for the step: two sheets for a copy, an arrow for a
   * download. A tick stands in its place when the step is done. */
  icon?: ReactNode
  /** What is being done now, in words: "Copying the data". Read out when it
   * changes, so it is the step and not the amount. */
  said: ReactNode
  /** How much of it: "1.2 GB of 1.9 GB". Drawn beside the words and not read
   * out at every change. */
  amount?: ReactNode
  /** The part that is done, 0 to 100. Left out when nobody knows. */
  value?: number | null
  /** The step is finished, and what follows is the restart. */
  done?: boolean
  /** Under the bar: where the copies are being put. */
  detail?: ReactNode
}

export interface UpdateDialogProps {
  /** Whether the offer is on the screen. */
  open: boolean
  /** Called with `false` by Cancel, by Escape and by a press outside - and not
   * at all while there is `progress`. */
  onOpenChange: (open: boolean) => void
  /** What is offered: "kilna 1.38.0". */
  title: ReactNode
  /** What a press does, before it is made: "A copy is taken first. Then kilna
   * closes, updates and opens again." */
  description?: ReactNode
  /** Every release on the way there, newest first: `missedReleases`. */
  releases: readonly ReleaseNote[]
  /** What is going on and will be stopped by the restart. */
  warning?: ReactNode
  /** Present from the press to the restart. */
  progress?: UpdateProgress
  /** Why it was not updated. */
  error?: ReactNode
  /** Begin. */
  onUpdate?: () => void
  /** In place of the update button, for a copy that does not replace itself:
   * one put here by a package manager is given a link to it. */
  action?: ReactNode
  /** The words of the window's own controls. */
  labels: {
    /** Names the list: "What is new". */
    notes: string
    cancel: string
    /** "Update and restart" */
    update: string
    /** The same button while it is being done: "Updating…" */
    updating: string
  }
  /** Where to portal to, as `DialogPopup` takes it. */
  container?: Parameters<typeof DialogPopup>[0]['container']
}

export function UpdateDialog({
  open,
  onOpenChange,
  title,
  description,
  releases,
  warning,
  progress,
  error,
  onUpdate,
  action,
  labels,
  container,
}: UpdateDialogProps) {
  const going = progress !== undefined
  return (
    <Dialog open={open} onOpenChange={(next) => (next || !going) && onOpenChange(next)}>
      <DialogPopup container={container} className="w-[min(35rem,calc(100vw-2rem))]">
        <DialogHeader>
          <DialogTitle className="font-mono text-xl">{title}</DialogTitle>
          {description !== undefined && <DialogDescription className="text-base">{description}</DialogDescription>}
        </DialogHeader>
        {releases.length > 0 && (
          <div className="mx-5 flex min-h-0 flex-col border-y border-line">
            {/* Wider than the rules by its own padding, so the ring of a list
              * reached by Tab goes round the words and not through them. */}
            <ScrollArea
              label={labels.notes}
              orientation="vertical"
              className="-mx-2 max-h-85"
              viewportClassName="overscroll-contain"
              contentClassName="px-2 py-3"
            >
              <ReleaseNotes releases={releases} />
            </ScrollArea>
          </div>
        )}
        <div className="shrink-0 px-5 text-base">
          {warning !== undefined && !going && <p className="m-0 pt-4 text-warn">{warning}</p>}
          {error !== undefined && !going && (
            <p role="alert" className="m-0 pt-4 text-bad">
              {error}
            </p>
          )}
          {/* In the page before there is anything in it: a live region that
            * arrives with its words is not read. */}
          <div role="status" className={cn(going && 'pt-4')}>
            {going && (
              <span className="flex items-center gap-2 [&_svg:not([class*=size-])]:size-4 [&_svg:not([class*=text-])]:text-dim">
                {progress.done === true ? (
                  <svg
                    aria-hidden
                    viewBox="0 0 24 24"
                    className="size-4 shrink-0 text-good"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth={1.75}
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  >
                    <circle cx="12" cy="12" r="10" />
                    <path d="m9 12 2 2 4-4" />
                  </svg>
                ) : (
                  progress.icon
                )}
                <span className="min-w-0">{progress.said}</span>
                {progress.amount !== undefined && (
                  <span aria-hidden className="text-dim tabular-nums">
                    {progress.amount}
                  </span>
                )}
              </span>
            )}
          </div>
          {going && (
            <>
              <Progress className="mt-2" value={progress.done === true ? 100 : progress.value} label={labels.updating} />
              {progress.detail !== undefined && <p className="m-0 mt-2 text-xs text-faint">{progress.detail}</p>}
            </>
          )}
        </div>
        <DialogActions>
          {!going && (
            <Button variant="ghost" render={<DialogClose />}>
              {labels.cancel}
            </Button>
          )}
          {action ?? (
            // Kept in the tab order while it cannot be pressed: the focus is on
            // it, and a disabled button drops it to the top of the page.
            <Button variant="primary" onClick={onUpdate} disabled={going} disabledReason={labels.updating}>
              {going ? labels.updating : labels.update}
            </Button>
          )}
        </DialogActions>
      </DialogPopup>
    </Dialog>
  )
}
