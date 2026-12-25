// Exercise the adapter with a simulated v2 registration and a real ryvz process.
import { readFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import assert from 'node:assert/strict'
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const bin = dirname(resolve(process.env.RYVZ_BIN ?? root + '/target/debug/ryvz'))
process.env.PATH = bin + ':' + process.env.PATH
const text = readFileSync(root+'/hooks/opencode.ts','utf8')
  .replace('import { Plugin } from "@opencode/plugin"','const Plugin = { define: value => value }')
const js = stripTypeScriptTypes(text)
const {default:plugin} = await import('data:text/javascript;base64,'+Buffer.from(js).toString('base64'))
let handle
await plugin.setup({session:{hook:async (type,fn)=>{assert.equal(type,'context'); handle=fn}}})
const system=[]
const event = { system, get messages(){throw Error("adapter read the transcript")} }
await handle(event)
assert.equal(system.length,1)
assert.match(system[0].text,/engineering\t[^\n]+Bundles: review/)
assert.match(system[0].text,/ryvz role <id>/)
assert.doesNotMatch(system[0].text,/read code-review/)
await handle(event)
assert.equal(system.length,1)
console.log("OpenCode simulation passed without accessing the transcript or duplicating the index.")
