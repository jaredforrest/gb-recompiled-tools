type Sample = [
  string,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
]
declare const INSERT_ROWS: Record<string, Sample[]>
const data = INSERT_ROWS
const el = (id: string) => document.getElementById(id) as HTMLInputElement,
  ms = (n: number) => (n / 1000).toFixed(2) + ' ms'
const subset = () =>
  data[el('extra').value].filter(
    (r) => r[0] === el('build').value && r[1] === +el('period').value && r[3] % 250 === 0,
  )
function render() {
  const rows = subset(),
    r = rows[Math.round(Number(el('delay').value) * 4)]
  el('value').textContent = ms(r[3])
  const ok = !r[4] && !r[7] && !r[17]
  el('status').textContent = ok ? 'Every modeled deadline met' : 'Some modeled deadlines missed'
  el('status').style.color = ok ? '#06725c' : '#ae411e'
  const x = (i: number) => 52 + 8 * i,
    y = (n: number) => 155 - (135 * Math.log10(1 + n)) / 3
  el('plot').innerHTML =
    [0, 9, 99, 999]
      .map(
        (n) =>
          '<path stroke="#e2e7df" d="M52 ' +
          y(n) +
          'H820"/><text x="5" y="' +
          (y(n) + 5) +
          '">' +
          n +
          '</text>',
      )
      .join('') +
    '<polyline stroke="#087762" stroke-width="3" fill="none" points="' +
    rows.map((v, i) => [x(i), y(v[4])].join(',')).join(' ') +
    '"/><path stroke="#c95423" stroke-width="2" d="M' +
    x(r[3] / 250) +
    ' 8V160"/>' +
    [0, 4, 8, 12, 16, 20, 24]
      .map((n) => '<text text-anchor="middle" x="' + x(n * 4) + '" y="182">' + n + ' ms</text>')
      .join('')
  explain(r)
}
function explain(r: Sample) {
  el('cards').innerHTML = [
    ['Late slices', r[4]],
    ['Missed display slots', r[7]],
    ['Late audio blocks', r[17]],
    ['Mean press to slot', ms(r[15])],
  ]
    .map(([label, v]) => '<section>' + label + '<b>' + v + '</b></section>')
    .join('')
  el('explain').textContent =
    'The busiest burst ends at frame ' +
    r[11] +
    '. Covering all slices needs ' +
    ms(r[10]) +
    '. At this alignment, the display alone needs ' +
    ms(r[12]) +
    '. Of ' +
    r[6].toLocaleString('en-US') +
    ' slots, ' +
    r[8] +
    ' repeated the last selection. Up to ' +
    r[9] +
    ' completed images awaited selection or replacement.'
  el('sound').textContent =
    'With 512-sample audio blocks delivered at slice end, the modeled minimum audio delay is ' +
    ms(r[13]) +
    '. Peak pending blocks at 45 ms is ' +
    r[18] +
    '.'
  el('latency').textContent =
    'Average age of the selected input sample is ' +
    ms(r[14]) +
    '. A randomly timed held press waits an estimated ' +
    ms(r[15]) +
    ' to reach a display slot, versus ' +
    ms(r[20]) +
    ' when always taking the latest completed image. This is a scheduling estimate,' +
    ' before game logic and physical display response.'
}
for (const id of ['build', 'period', 'extra', 'delay']) el(id).oninput = render
el('min').onclick = () => {
  el('delay').value = String(subset().find((r) => !r[4])![3] / 1000)
  render()
}
el('reset').onclick = () => {
  el('delay').value = '18'
  render()
}
render()
