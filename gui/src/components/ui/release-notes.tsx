import type { ReactNode } from 'react'
import { cn, type HeadingLevel } from 'dowel-ui'

/*
 * ReleaseNotes - what is new, over every version a person has missed.
 *
 * An update rarely takes somebody one version forward. They open the product
 * after three weeks, and a window that shows the notes of the newest release
 * alone hides two others: the thing they notice first after the restart is the
 * one nobody told them about. So the notes come as a list, one part per
 * release, newest first, and `missedReleases` says which belong in it.
 *
 * What a release says is the product's: `lines` for a few short sentences,
 * `children` for notes that come as Markdown and are drawn by the product's own
 * renderer. The list does not scroll by itself - it stands in a dialog's body,
 * which does.
 */

export interface Release {
  /** The version, without a `v`: `1.38.0`, `2.0.0-alpha.3`. */
  version: string
  /** When it came out, as a date the browser reads: `2027-01-21`. */
  released: string
}

export interface ReleaseNote {
  version: string
  /** Beside the version, in the product's words: the day, the channel. */
  meta?: ReactNode
  /** What is new, a sentence each. */
  lines?: readonly ReactNode[]
  /** What is new, already drawn - notes kept as Markdown. */
  children?: ReactNode
}

export interface ReleaseNotesProps {
  /** Newest first, as `missedReleases` gives them. */
  releases: readonly ReleaseNote[]
  /** Where a version stands in the outline: `3` by default, under the title of
   * the dialog or the section the notes are in. */
  level?: HeadingLevel
  className?: string
}

export function ReleaseNotes({ releases, level = 3, className }: ReleaseNotesProps) {
  const Heading = `h${level}` as const
  return (
    <div className={cn('flex flex-col gap-3.5', className)}>
      {releases.map(({ version, meta, lines, children }) => (
        <section key={version} aria-label={version}>
          <Heading className="m-0 flex flex-wrap items-baseline gap-x-2.5 text-base font-semibold text-text">
            <span className="font-mono">{version}</span>
            {meta !== undefined && <span className="text-sm font-normal text-faint">{meta}</span>}
          </Heading>
          {lines !== undefined && lines.length > 0 && (
            <ul className="m-0 mt-1 flex list-disc flex-col pl-4.5 text-base text-dim">
              {lines.map((line, at) => (
                <li key={at}>{line}</li>
              ))}
            </ul>
          )}
          {children !== undefined && <div className="mt-1 text-base text-dim">{children}</div>}
        </section>
      ))}
    </div>
  )
}

/** A version taken apart: its numbers, and what stands after the dash. */
function parts(version: string): { numbers: number[]; early: string[] } {
  const [core = '', ...rest] = version.replace(/^v/, '').replace(/\+.*$/, '').split('-')
  const early = rest.join('-')
  return {
    // Not a number is no difference rather than an order nobody can sort by.
    numbers: core.split('.').map((part) => Number(part) || 0),
    early: early === '' ? [] : early.split('.'),
  }
}

/** Whether a version is an early build of another: `2.0.0-alpha.3`. */
export const isPrerelease = (version: string): boolean => parts(version).early.length > 0

/** The order of two words after the dash: a number before a word, numbers by
 * size, words by the alphabet. */
function compareWords(a: string, b: string): number {
  const [aNumber, bNumber] = [/^\d+$/.test(a), /^\d+$/.test(b)]
  if (aNumber && bNumber) return Number(a) - Number(b)
  if (aNumber !== bNumber) return aNumber ? -1 : 1
  return a === b ? 0 : a < b ? -1 : 1
}

/**
 * Which of two versions is newer: positive when `a` is, as a sort reads it.
 *
 * SemVer's own order, for the one place comparing text gets wrong every time:
 * `1.10.0` is newer than `1.9.0`, `2.0.0-alpha.10` than `2.0.0-alpha.9`, and
 * `2.0.0` than every alpha of it.
 */
export function compareVersions(a: string, b: string): number {
  const [one, other] = [parts(a), parts(b)]
  for (let at = 0; at < Math.max(one.numbers.length, other.numbers.length); at += 1) {
    const apart = (one.numbers[at] ?? 0) - (other.numbers[at] ?? 0)
    if (apart !== 0) return apart
  }
  // The release itself is newer than any early build of it.
  if (one.early.length === 0 || other.early.length === 0) return other.early.length - one.early.length
  for (let at = 0; at < Math.min(one.early.length, other.early.length); at += 1) {
    const apart = compareWords(one.early[at]!, other.early[at]!)
    if (apart !== 0) return apart
  }
  return one.early.length - other.early.length
}

/**
 * The releases somebody goes past on the way from the version they have to the
 * one they are offered, newest first.
 *
 * Two lines are released at once - the stable one and the early builds of the
 * next major - so neither the number nor the day answers alone. From
 * `2.0.0-alpha.1` to `2.0.0-alpha.3` the way leads past `1.38.0`, an older
 * number that came out in between; from `1.37.0` to the same alpha it leads
 * past `2.0.0-alpha.1`, which came out before `1.37.0` did. So a release is
 * news when either says it is newer than what is installed, and it is on the
 * way when neither says it is newer than what is offered.
 *
 * To a stable version the early builds are left out: what they brought is in
 * the notes of the release they became.
 */
export function missedReleases<T extends Release>(releases: readonly T[], installed: string, offered: string): T[] {
  const dayOf = (version: string): number => {
    const release = releases.find((one) => compareVersions(one.version, version) === 0)
    return release === undefined ? NaN : Date.parse(release.released)
  }
  // A day nobody knows is NaN, which no comparison is true of: what is left
  // is the number.
  const [from, to] = [dayOf(installed), dayOf(offered)]
  const early = isPrerelease(offered)

  return releases
    .filter(({ version, released }) => {
      const day = Date.parse(released)
      const news = compareVersions(version, installed) > 0 || day > from
      const past = compareVersions(version, offered) > 0 || day > to
      return news && !past && compareVersions(version, installed) !== 0 && (early || !isPrerelease(version))
    })
    .sort((a, b) => Date.parse(b.released) - Date.parse(a.released) || compareVersions(b.version, a.version))
}
