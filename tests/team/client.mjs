// Copied into each worker's private directory as team.mjs.
// The host assigns the actor and scope. No caller-supplied path is sent to another worker.
import { randomUUID } from 'node:crypto'
import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { setTimeout as delay } from 'node:timers/promises'

const [command, key] = process.argv.slice(2)
if (!['read','post','wait'].includes(command)) throw Error('Usage: node team.mjs read | wait KEY | post')
const msg = { command, key }
if (command === 'post') {
  msg.value = JSON.parse(readFileSync('answer.json', 'utf8'))
  if (existsSync('invoice.mjs')) {
    msg.value.source = readFileSync('invoice.mjs', 'utf8')
    msg.value.tests = readFileSync('invoice.test.mjs', 'utf8')
  }
}
const path = '.team-' + randomUUID()
writeFileSync(path + '.tmp', JSON.stringify(msg))
renameSync(path + '.tmp', path + '.request')
const end = Date.now() + 300000
while (!existsSync(path + '.reply')) {
  if (Date.now() > end) throw Error('Team did not respond within five minutes')
  await delay(50)
}
const reply = JSON.parse(readFileSync(path + '.reply', 'utf8'))
if (reply.error) throw Error(reply.error)
console.log(JSON.stringify(reply, null, 2))
