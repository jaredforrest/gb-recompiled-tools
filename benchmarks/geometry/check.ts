import assert from 'node:assert/strict'
import { load } from '../check.ts'

type Sample = [number, string, number, number, number, number, number, number, number, string, number]
const { fields, read } = load({
  group: 'all',
  area: '',
  density: 'any',
  interval: 'all',
  kind: '',
  order: 'peak',
})
const select = read<() => void>('select')
const view = () => read<Sample[]>('view')
assert.equal(view().length, 26366)
assert.match(fields.summary.innerHTML, /24766/)
fields.group.value = 'persistent'
select()
assert.equal(view().length, 1302)
assert(view().every((r) => r[6] > 15000))
fields.density.value = 'dense'
select()
assert.equal(view().length, 1200)
fields.next.onclick()
assert.equal(read<number>('page'), 1)
fields.prev.onclick()
assert.equal(read<number>('page'), 0)
for (const kind of ['held', 'over', 'lost', 'recovered']) {
  fields.kind.value = kind
  select()
  assert(view().every((r) => r[9] === kind))
}
fields.kind.value = ''
fields.group.value = 'all'
fields.density.value = 'any'
for (const area of new Set(read<Sample[]>('data').map((r) => r[1]))) {
  for (const interval of ['single', 'multi']) {
    fields.area.value = area
    fields.interval.value = interval
    select()
    assert(view().every((r) => r[1] === area && Boolean(r[3]) === (interval === 'single')))
  }
}
console.log('Dashboard checked')
