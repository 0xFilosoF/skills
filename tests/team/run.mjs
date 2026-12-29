import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { setTimeout as delay } from 'node:timers/promises'
import { exec } from '../pdf/fixture.mjs'
import { Board } from './board.mjs'
import { worker } from './worker.mjs'
import { invoice } from './invoice.mjs'

export async function run(mode, emit, act = worker, calculate = invoice) {
  const board = new Board(emit)
  const pending = new Map()
  const arrivals = new Map()
  const clients = []
  let failure
  async function seat(owner, retry = false) {
    const session = owner + (retry ? '-2' : '-1')
    const start = Date.now()
    const beforeChange = !retry && ['marketing', 'support'].includes(owner)
    let receipt
    let snapshot
    emit({ action: 'start', session, owner })
    async function receive({ command, key, value }) {
      if (receipt) throw Error('This session has finished')
      if (command === 'post') {
        if (!value || Array.isArray(value) || typeof value !== 'object') throw Error('Expected object')
        receipt = board.post(session, owner, value)
        return receipt
      }
      if (command === 'wait') {
        if (owner !== 'engineering' || key !== 'analytics') throw Error('Unknown dependency')
        const end = Date.now() + 260000
        while (!board.current(key) && !failure && Date.now() < end) await delay(50)
        if (!board.current(key)) throw Error('Missing analyst contribution')
      } else if (command !== 'read') throw Error('Unknown command')
      if (!beforeChange) return board.read(session, owner)
      if (snapshot) return snapshot
      // Give both writers the same version. Supersede it while their work is in flight.
      snapshot = board.read(session, owner)
      arrivals.set(owner, snapshot)
      if (arrivals.size === 2) {
        board.amend()
        for (const resolve of pending.values()) resolve()
      } else {
        await new Promise(resolve => pending.set(owner, resolve))
      }
      return snapshot
    }
    try {
      const result = await act(mode, owner, retry, receive)
      if (!receipt) throw Error(session + ' did not submit an answer')
      if (receipt.status !== (beforeChange ? 'stale' : 'published')) throw Error('Unexpected receipt for ' + session)
      const info = { action: 'finish', session, owner, start, end: Date.now(), receipt, ...result }
      emit(info)
      clients.push(info)
    } catch (error) {
      failure = error
      for (const resolve of pending.values()) resolve()
      throw error
    }
  }
  async function parallel(...seats) {
    const result = await Promise.allSettled(seats)
    const error = result.find(r => r.status === 'rejected')
    if (error) throw error.reason
  }
  function reconcile() {
    const session = 'test-' + board.latest.finance.version
    const view = board.read(session, 'invoice')
    board.post(session, 'invoice', calculate(view))
  }

  await seat('product')
  await parallel(seat('engineering'), seat('analytics'), seat('accounts'))
  await seat('finance')
  reconcile()
  await parallel(seat('marketing'), seat('support'))
  await seat('accounts', true)
  await seat('finance', true)
  reconcile()
  await parallel(seat('marketing', true), seat('support', true))
  await seat('release')
  return { mode, clients, proposals: board.proposals, final: board.latest }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [permission, mode, dir] = process.argv.slice(2)
  if (permission !== '--live' || !['native','ryvz'].includes(mode) || !dir) {
    throw Error('Usage: node tests/team/run.mjs --live native|ryvz NEW_DIRECTORY')
  }
  const cwd = resolve(dir)
  mkdirSync(cwd, { mode: 0o700 })
  const cli = exec('.', process.env.CODEX_BIN || 'codex', ['--version']).trim()
  if (!cli.startsWith('codex-cli ')) throw Error('Use the OpenAI Codex CLI')
  const env = { cli, model: process.env.MODEL || 'gpt-6.3-astra', effort: 'low', node: process.version,
    ryvz: mode === 'ryvz' ? exec('.', process.env.RYVZ_BIN || 'ryvz', ['--version']).trim() : null }
  const emit = event => {
    const time = Date.now()
    appendFileSync(join(cwd, 'events.jsonl'), JSON.stringify({ time, ...event }) + '\n', { mode: 0o600 })
    console.log(new Date(time).toISOString(), event.action, event.session || event.key || event.affected.join(','))
  }
  const result = await run(mode, emit)
  writeFileSync(join(cwd, 'result.json'), JSON.stringify({ env, ...result }, null, 2), { mode: 0o600 })
  console.log(mode, result.final.release.value.decision, result.clients.length, 'sessions')
}
