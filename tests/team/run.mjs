import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { setTimeout as delay } from 'node:timers/promises'
import { exec } from '../pdf/fixture.mjs'
import { Board } from './board.mjs'
import { worker } from './worker.mjs'
import { invoice } from './invoice.mjs'
import { jobs } from './case.mjs'

export async function run(mode, emit, act = worker, calculate = invoice, keep = false) {
  const b = new Board(emit)
  const arrivals = new Set()
  const clients = []
  let failure
  const ready = k => b.current(k)
  const needs = role => jobs[role].needs.every(ready)
  const revised = () => b.latest.terms.version > 2
  async function until(condition) {
    const end = Date.now() + 480000
    while (!failure && !condition() && Date.now() < end) await delay(50)
    if (failure) throw failure
    if (!condition()) throw Error('Timed out waiting for a shared contribution')
  }
  async function seat(owner, retry = false) {
    const copy = ['marketing','support'].includes(owner)
    const revise = keep && (copy || ['accounts','finance'].includes(owner))
    const session = owner + (retry ? '-2' : '-1')
    const start = Date.now()
    const submissions = []
    let snapshot
    emit({ action: 'start', session, owner })
    async function receive({ command, key, value }) {
      if (submissions.length >= (revise ? 2 : 1)) throw Error('This session has finished')
      if (command === 'post') {
        if (!value || Array.isArray(value) || typeof value !== 'object') throw Error('Expected object')
        const receipt = b.post(session, owner, value)
        submissions.push(receipt)
        return receipt
      }
      if (command === 'wait') {
        if (owner === 'engineering' && key === 'analytics') await until(() => ready(key))
        else if (revise && submissions.length === 1 && key === 'revision') {
          await until(() => revised() && needs(owner))
        } else throw Error('Unknown dependency')
      } else if (command !== 'read') throw Error('Unknown command')
      if (submissions.length && (!revised() || !needs(owner))) throw Error('Run node team.mjs wait revision')
      if (!copy || retry || submissions.length) return b.read(session, owner, keep)
      // Pin the original version for both writers and release their responses after the amendment.
      if (!snapshot) {
        snapshot = b.read(session, owner, keep)
        arrivals.add(owner)
        if (arrivals.size === 2) b.amend()
      }
      await until(revised)
      return snapshot
    }
    const result = await act(mode, owner, retry, receive, keep, revise)
    if (submissions.length !== (revise ? 2 : 1)) throw Error(session + ' incomplete')
    const first = copy && !retry ? 'stale' : 'published'
    if (submissions[0].status !== first || (revise && submissions[1].status !== 'published')) {
      throw Error('Unexpected receipt for ' + session)
    }
    const info = { action: 'finish', session, owner, start, end: Date.now(),
      receipt: submissions.at(-1), ...result }
    emit(info)
    clients.push(info)
  }
  async function parallel(...seats) {
    await Promise.allSettled(seats.map(p => p.catch(err => { failure ??= err; throw err })))
    if (failure) throw failure
  }
  function reconcile() {
    const session = 'test-' + b.latest.finance.version
    const view = b.read(session, 'invoice', keep)
    b.post(session, 'invoice', calculate(view))
  }

  if (keep) {
    // All seats subscribe to the same journal. The four revising authors keep their original client.
    const team = Object.keys(jobs).map(async owner => {
      await until(() => owner === 'engineering' ? ready('product') : needs(owner))
      await seat(owner)
    })
    async function billing() {
      for (let i = 0; i < 2; i++) {
        await until(() => ready('engineering') && ready('finance') && !ready('invoice'))
        reconcile()
      }
    }
    await parallel(...team, billing())
  } else {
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
  }
  return { mode, keep, clients, proposals: b.proposals, final: b.latest }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [permission, mode, dir, variant] = process.argv.slice(2)
  if (permission !== '--live' || !['native','ryvz'].includes(mode) || !dir || (variant && variant !== '--keep')) {
    throw Error('Usage: node tests/team/run.mjs --live native|ryvz NEW_DIRECTORY [--keep]')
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
  const result = await run(mode, emit, worker, invoice, variant === '--keep')
  writeFileSync(join(cwd, 'result.json'), JSON.stringify({ env, ...result }, null, 2), { mode: 0o600 })
  console.log(mode, result.final.release.value.decision, result.clients.length, 'sessions')
}
