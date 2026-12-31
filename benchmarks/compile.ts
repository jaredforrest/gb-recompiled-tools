// Node 24 can erase TypeScript syntax without an installed dependency tree.
import { readFileSync, writeFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'

const code = stripTypeScriptTypes(readFileSync('dashboard.ts', 'utf8')).replace(/[ \t]+$/gm, "").trim()
const css = readFileSync('dashboard.css', 'utf8').trim().replaceAll('\n', '\n    ')
const layout = readFileSync('layout.html', 'utf8').replace('/*DASHBOARD_CSS*/', () => css)
if (!layout.includes('/*DASHBOARD_CODE*/')) throw new Error('Missing dashboard marker')
const generated = '<!-- @generated from layout.html and dashboard.ts -->'
writeFileSync('template.html', generated + '\n' + layout.replace('/*DASHBOARD_CODE*/', () => code))
