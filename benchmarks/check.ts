import { readFileSync } from 'node:fs'
import { createContext, runInContext } from 'node:vm'

class Field {
  value = ''
  style = {}
  innerHTML = ''
  add() {}
  onclick() {
    throw Error('Missing handler')
  }
}

export function load(defaults: Record<string, string>) {
  const fields: Record<string, Field> = {}
  const getElementById = (id: string) => (fields[id] ??= new Field())
  for (const [id, value] of Object.entries(defaults)) getElementById(id).value = value
  const context = createContext({ document: { getElementById }, Option: class {} })
  const source = readFileSync('index.html', 'utf8').split('<script>')[1].split('</script>')[0]
  const read = <T>(name: string): T => runInContext(name, context)
  runInContext(source, context)
  return { fields, read }
}
