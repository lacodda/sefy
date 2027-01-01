import type { ReactNode } from 'react'

/** One line of a panel: what it is, a word about it, and the control. */
export function Row({ label, hint, children }: { label: string; hint: ReactNode; children: ReactNode }) {
  return (
    <div className="flex items-center gap-3 border-b border-line py-2.5 last-of-type:border-b-0">
      <div className="flex min-w-0 flex-1 flex-col">
        <span className="text-sm text-text">{label}</span>
        <span className="text-xs text-dim">{hint}</span>
      </div>
      {children}
    </div>
  )
}
