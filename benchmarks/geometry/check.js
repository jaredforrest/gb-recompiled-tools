const html=require('fs').readFileSync('index.html','utf8')
const field={},defaults={group:'all',area:'',density:'any',interval:'all',kind:'',order:'peak'}
const document={getElementById(id){return field[id]??={value:defaults[id],add(){}}}}
class Option{}
eval(html.split('<script>')[1].split('</script>')[0]+
`
if(view.length!==26366||!el('summary').innerHTML.includes("24766"))throw Error('route')
el('group').value='persistent';select()
if(view.length!==1302||view.some(r=>r[6]<=15000))throw Error('persistent')
el('density').value='dense';select()
if(view.length!==1200)throw Error('density')
el('next').onclick();if(page!==1)throw Error('next');el('prev').onclick()
for(const k of ['held','over','lost','recovered']){
 el('kind').value=k;select();if(view.some(r=>r[9]!==k))throw Error(k)
}
el('kind').value='';el('group').value='all';el('density').value='any'
for(const a of new Set(data.map(r=>r[1])))for(const i of ['single','multi']){
 el('area').value=a;el('interval').value=i;select()
 if(view.some(r=>r[1]!==a||Boolean(r[3])!==(i==='single')))throw Error(a)
}
console.log('Dashboard checked')
`)
