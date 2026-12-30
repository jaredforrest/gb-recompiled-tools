import assert from 'node:assert/strict'
import { load } from '../check.ts'

const { fields, read } = load({ build: 'fleck', period: '33334', extra: '250', delay: '18' })
const subset = read<() => number[][]>('subset')
const render = read<() => void>('render')
const costs = Object.keys(read<object>('data'))
assert.equal(costs.length, 5)
for (const build of ['fleck', 'relay', 'wordpc']) {
  for (const extra of costs) {
    for (const period of [33334, 33485.413]) {
      fields.build.value = build
      fields.extra.value = extra
      fields.period.value = String(period)
      assert.equal(subset().length, 97)
      for (const delay of [0, 4, 15, 18, 24]) {
        fields.delay.value = String(delay)
        render()
        assert(!/undefined|NaN/.test(JSON.stringify(fields)))
      }
      fields.min.onclick()
      assert(subset()[Number(fields.delay.value) * 4][4] === 0)
      fields.reset.onclick()
      assert.equal(Number(fields.delay.value), 18)
    }
  }
}
console.log('30 display, build and overhead combinations checked')
