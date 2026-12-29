const fs=require('fs'),assert=require('node:assert/strict')
const fields={},document={getElementById:id=>fields[id]??={style:{}}}
for(const [key,value]of Object.entries({build:'fleck',period:33334,extra:250,delay:18}))document.getElementById(key).value=value
eval(fs.readFileSync('index.html','utf8').split('<script>')[1].split('</script>')[0]+`
for(const build of ['fleck','relay','wordpc'])for(const extra of Object.keys(data))for(const period of [33334,33485.413]){
 Object.assign(fields.build,{value:build});fields.extra.value=extra;fields.period.value=period
 assert.equal(subset().length,97)
 for(const delay of [0,4,15,18,24]){fields.delay.value=delay;render()
 assert(!/undefined|NaN/.test(JSON.stringify(fields)))}
 fields.min.onclick();assert(subset()[fields.delay.value*4][4]===0)
 fields.reset.onclick();assert.equal(fields.delay.value,18)
}
console.log('30 display, build and overhead combinations checked')`)
