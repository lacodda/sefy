import type { ReactNode } from 'react'
import { cn } from 'dowel-ui'

const MARKS = /\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\([^)]*\)/g

/** Words with the marks of one line of Markdown taken into account. A link is
 * its words: the window opens no addresses. */
function inline(words: string): ReactNode[] {
  const drawn: ReactNode[] = []
  let at = 0
  for (const mark of words.matchAll(MARKS)) {
    if (mark.index > at) drawn.push(words.slice(at, mark.index))
    const [whole, strong, code, link] = mark
    if (strong !== undefined)
      drawn.push(
        <strong key={mark.index} className="font-semibold text-text">
          {inline(strong)}
        </strong>,
      )
    else if (code !== undefined)
      drawn.push(
        // A short one stays whole: a line may break after a hyphen, and
        // `--` at the end of one line with `field` on the next is no option.
        <code key={mark.index} className={cn('font-mono text-sm text-text', code.length <= 32 ? 'whitespace-nowrap' : 'break-words')}>
          {code}
        </code>,
      )
    else drawn.push(link)
    at = mark.index + whole.length
  }
  if (at < words.length) drawn.push(words.slice(at))
  return drawn
}

/** The lines of a list, one string per item: a line that does not start one goes
 * on with the one above. */
function items(lines: string[]): string[] {
  const found: string[] = []
  for (const line of lines) {
    if (line.startsWith('- ')) found.push(line.slice(2))
    else found[found.length - 1] += ` ${line.trim()}`
  }
  return found
}

/**
 * What a release brought, in the changelog's own Markdown - as much of it as the
 * changelog uses: paragraphs, lists, small headings, strong words and code.
 *
 * Nothing else is drawn as anything but the words it is, and no markup in the
 * text becomes markup in the page.
 */
export function Notes({ notes }: { notes: string }) {
  return (
    <div className="flex flex-col gap-2">
      {notes.split(/\n{2,}/).map((block, at) => {
        const lines = block.split('\n')
        if (block.startsWith('#')) {
          return (
            <p key={at} className="m-0 pt-1 font-semibold text-text">
              {inline(block.replace(/^#+\s*/, ''))}
            </p>
          )
        }
        if (block.startsWith('- ')) {
          return (
            <ul key={at} className="m-0 flex list-disc flex-col pl-4.5">
              {items(lines).map((item, which) => (
                <li key={which}>{inline(item)}</li>
              ))}
            </ul>
          )
        }
        return (
          <p key={at} className="m-0">
            {inline(lines.join(' '))}
          </p>
        )
      })}
    </div>
  )
}
