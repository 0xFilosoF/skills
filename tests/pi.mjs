import { readFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import assert from 'node:assert/strict'
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const bin = dirname(resolve(process.env.RYVZ_BIN ?? root + '/target/debug/ryvz'))
process.env.PATH = bin + ':' + process.env.PATH
const js = stripTypeScriptTypes(readFileSync(root+'/hooks/pi.ts','utf8'))
const { default:register } = await import('data:text/javascript;base64,'+Buffer.from(js).toString('base64'))
let handle
register({on(name,callback){ assert.equal(name,"before_agent_start"); handle=callback }})
const output=await handle({systemPrompt:"Original",get prompt(){throw Error("read prompt")}}, {cwd:root})
assert.ok(output.systemPrompt.startsWith("Original"))
assert.match(output.systemPrompt,/engineering\t[^\n]+Bundles: review/)
assert.equal(await handle(output,{cwd:root}),undefined)
console.log("Pi event simulation passed")
