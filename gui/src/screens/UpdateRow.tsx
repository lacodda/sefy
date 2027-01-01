import { ChevronDown } from 'lucide-react'
import { Row } from '@/components/Row'
import { Button } from '@/components/ui/button'
import { compareVersions } from '@/components/ui/release-notes'
import { Select, SelectIcon, SelectItem, SelectItemText, SelectPopup, SelectTrigger, SelectValue } from '@/components/ui/select'
import type { Channel, Program } from '@/ipc'
import { text } from '@/text'
import { useUpdates, type Standing } from '@/updates'

const CHANNELS: Channel[] = ['stable', 'alpha']

/** Where this sefy stands. A question that got no answer is not "this is the
 * latest": said to somebody three versions behind, it tells them to stop
 * asking. */
function words(standing: Standing, program: Program): string {
  switch (standing.at) {
    case 'unasked':
      return text.updates.unasked
    case 'asking':
      return text.updates.asking
    case 'latest':
      return text.updates.latest
    case 'newer':
      return compareVersions(standing.newer.version, program.version) > 0
        ? text.updates.out(standing.newer.version)
        : text.updates.back(standing.newer.version)
    case 'failed':
      return text.updates.unknown(standing.message)
  }
}

/** Which sefy this is, and whether there is a newer one - once somebody asks. */
export function UpdateRow() {
  const { program, standing, look, offer } = useUpdates()
  if (program === null) return null
  return (
    <Row label={text.updates.sefy(program.version)} hint={<span role="status">{words(standing, program)}</span>}>
      {standing.at === 'newer' ? (
        <Button type="button" size="sm" variant="primary" onClick={offer}>
          {text.updates.see}
        </Button>
      ) : (
        <Button type="button" size="sm" disabled={standing.at === 'asking'} onClick={look}>
          {text.updates.check}
        </Button>
      )}
    </Row>
  )
}

/** Which releases the question is about. */
export function ChannelRow() {
  const { channel, choose, standing } = useUpdates()
  const items = CHANNELS.map((value) => ({ value, label: text.updates.channels[value] }))
  return (
    <Row label={text.updates.channel} hint={text.updates.channelHint}>
      <Select
        value={channel}
        items={items}
        disabled={standing.at === 'asking'}
        onValueChange={(next) => {
          if (next !== null && next !== channel) choose(next)
        }}
      >
        <SelectTrigger size="sm" aria-label={text.updates.channel} className="w-40 shrink-0">
          <SelectValue />
          <SelectIcon>
            <ChevronDown aria-hidden className="size-3.5 text-dim" />
          </SelectIcon>
        </SelectTrigger>
        <SelectPopup size="sm">
          {items.map(({ value, label }) => (
            <SelectItem key={value} value={value}>
              <SelectItemText>{label}</SelectItemText>
            </SelectItem>
          ))}
        </SelectPopup>
      </Select>
    </Row>
  )
}
