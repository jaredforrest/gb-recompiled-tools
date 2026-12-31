type Sample = [number, string, number, number, number, number, number, number, number, string, number]
declare const DATA_HERE: Sample[]
const data = DATA_HERE
const el = (id: string) => document.getElementById(id) as HTMLSelectElement,
  ms = (t: number) => (t / 1000).toFixed(3)
for (const s of new Set(data.map((r) => r[1]))) el('area').add(new Option(s, s))
let view: Sample[] = [],
  page = 0
function render() {
  const lo = page * 40,
    part = view.slice(lo, lo + 40)
  el('prev').disabled = !page
  el('next').disabled = lo + 40 >= view.length
  el('status').textContent = part.length
    ? lo + 1 + '–' + (lo + part.length) + ' of ' + view.length
    : 'No matches'
  el('list').innerHTML = part
    .map(
      (r) =>
        '<tr><td>' +
        r[0] +
        '</td><td>' +
        r[1] +
        '</td><td>' +
        (r[2] ? 'Yes' : '') +
        '</td><td>' +
        r[4] +
        '</td><td>' +
        r[5] +
        '</td>' +
        [r[6], r[7]]
          .map((x) => '<td class="' + (x > 15000 ? 'miss' : 'good') + '">' + ms(x) + '</td>')
          .join('') +
        '<td>' +
        ms(r[8]) +
        '</td><td>' +
        ms(r[10]) +
        '</td></tr>',
    )
    .join('')
}
function select() {
  const [g, a, d, t, k, o] = ['group', 'area', 'density', 'interval', 'kind', 'order'].map(
    (id) => el(id).value,
  )
  const current = data
  const items = current.filter(
    (r) =>
      (g === 'all' || Boolean(r[2]) === (g === 'persistent')) &&
      (!a || r[1] === a) &&
      (d === 'any' || r[4] >= 96 === (d === 'dense')) &&
      (t === 'all' || Boolean(r[3]) === (t === 'single')),
  )
  const n = items.length
  el('heading').textContent = (a || 'Full route') + ' · ' + n.toLocaleString() + ' frames'
  el('summary').innerHTML = n
    ? ['Baseline', 'Candidate']
        .map((name, i) => {
          const work = items.map((r) => r[i === 0 ? 6 : 7]).sort((a, b) => a - b),
            good = work.filter((x) => x <= 15000).length,
            p = (100 * good) / n
          return (
            '<tr><td>' +
            name +
            '</td><td><span class="bar"><i style="width:' +
            p +
            '%"></i></span>' +
            good +
            ' (' +
            p.toFixed(2) +
            '%)</td><td>' +
            (n - good) +
            '</td><td>' +
            ms(work.reduce((a, b) => a + b, 0) / n) +
            '</td><td>' +
            ms(work[Math.ceil(0.99 * n) - 1]) +
            '</td><td>' +
            ms(work[n - 1]) +
            '</td></tr>'
          )
        })
        .join('')
    : ''
  el('change').textContent =
    items.filter((r) => r[9] === 'recovered').length +
    ' recovered · ' +
    items.filter((r) => r[9] === 'lost').length +
    ' new misses · ' +
    items.filter((r) => r[9] === 'over').length +
    ' over in both'
  histogram(items)
  finish(items, k, o)
}
function histogram(items: Sample[]) {
  const cuts = [15000, 16000, 18000, 20000, 25000, Infinity]
  const hist = cuts
    .slice(1)
    .map((top, i) =>
      ([6, 7] as const).map((j) => items.filter((r) => r[j] > cuts[i] && r[j] <= top).length),
    )
  const high = Math.max(1, ...hist.flat())
  el('bars').innerHTML = hist
    .map(
      ([base, after], i) =>
        '<div class="histogram"><b>' +
        ['15–16', '16–18', '18–20', '20–25', 'Over 25'][i] +
        ' ms</b><div><div class="before" style="width:' +
        (base * 100) / high +
        '%"></div><div class="after" style="width:' +
        (after * 100) / high +
        '%"></div></div><span>' +
        base +
        ' → ' +
        after +
        '</span></div>',
    )
    .join('')
}
function finish(items: Sample[], k: string, o: string) {
  const score = (r: Sample) =>
    o === 'number' ? r[0] : o === 'peak' ? -r[7] : o === 'gain' ? -r[8] : r[8]
  view = items.filter((r) => !k || r[9] === k).sort((a, b) => score(a) - score(b))
  page = 0
  render()
}
for (const id of ['group', 'area', 'density', 'interval', 'kind', 'order']) el(id).onchange = select
el('next').onclick = () => {
  page++
  render()
}
el('prev').onclick = () => {
  page--
  render()
}
select()
