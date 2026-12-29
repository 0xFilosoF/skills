import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { isDeepStrictEqual as same } from 'node:util'
import { Board } from './board.mjs'
import { jobs } from './case.mjs'
import { invoice } from './invoice.mjs'

// Fixed business oracles, independent of the model's arithmetic and the generated function.
const initial = { A: 1200, B: 1450, C: 2200, D: 1200, E: 1200, H: 1700 }
const revised = { A: 1500, B: 1750, D: 1500, E: 1500, H: 2000 }

export function audit(events, result, execute = false) {
  const b = new Board()
  const records = {}
  const observations = []
  const sessions = new Map()
  const tests = {}
  const check = (name, condition) => { tests[name] = Boolean(condition) }
  for (const e of events) {
    if (e.action === 'start') {
      assert.ok(!sessions.has(e.session))
      sessions.set(e.session, { owner: e.owner })
    }
    if (e.action === 'read') {
      const view = b.read(e.session, e.owner)
      assert.deepEqual(b.reads.get(e.session).seen, e.seen)
      if (e.owner === 'invoice' && execute) observations.push(invoice(view))
    }
    if (e.action === 'publish') {
      const { key, version, basedOn, value } = e
      if (version > 2) {
        if (key === 'terms') b.amend()
        else {
          const reader = [...b.reads].find(([, v]) => v.owner === key)
          assert.ok(reader, 'No receipt for ' + key)
          assert.equal(b.post(reader[0], key, value).status, 'published')
        }
      }
      assert.deepEqual(b.latest[key], { version, basedOn, value })
      ;(records[key] ??= []).push(value)
    }
    if (e.action === 'stale') {
      assert.equal(b.post(e.session, e.owner, e.value).status, 'stale')
      assert.deepEqual(b.proposals.at(-1).changed, e.changed)
    }
    if (e.action === 'finish') {
      const row = sessions.get(e.session)
      assert.equal(row.owner, e.owner)
      Object.assign(row, e)
    }
  }
  assert.deepEqual(b.latest, result.final)
  assert.deepEqual(b.proposals, result.proposals)
  assert.deepEqual([...sessions.values()].sort((a,b) => a.end - b.end), result.clients.map(c =>
    events.find(e => e.action === 'finish' && e.session === c.session)))
  assert.ok(Object.keys(b.latest).every(k => b.current(k)))
  if (execute) assert.deepEqual(observations, records.invoice)
  const { accounts, analytics, engineering, finance, marketing, support, release, product } =
    Object.fromEntries(Object.entries(b.latest).map(([k, row]) => [k, row.value]))
  check('all seats posted', Object.keys(jobs).every(k => records[k]?.length))
  check('metering', same(analytics.minutes, { A: 120, B: 121, C: 301, D: 60, F: 120, H: 171, J: 15 }))
  check('analyst to engineer', engineering.boundaryMinutes === 121 && /121/.test(engineering.tests))
  check('opening roster', same(records.accounts[0].bill, Object.keys(initial)) &&
    same(records.accounts[0].email, ['A','C','D','E','H']))
  check('opening quote', same(records.finance[0].amounts, initial) &&
    same(['baseCents','revenueCents','costCents','marginBps'].map(k => records.finance[0][k]), [1200,8950,2919,6738]))
  check('two superseded submissions', same(b.proposals.map(p => p.owner).sort(), ['marketing','support']))
  check('updated roster', same(accounts.bill, Object.keys(revised)) && same(accounts.email, ['A','D','E','H']))
  check('updated quote', same(finance.amounts, revised) &&
    same([finance.baseCents,finance.revenueCents,finance.costCents,finance.marginBps], [1500,8250,2860,6533]))
  check('invoice reconciliation', same(records.invoice.map(i => i.amounts), [initial, revised]) &&
    records.invoice.every(i => i.passed > 0 && i.probes === 8))
  check('launch audience and amount', same(marketing.email, accounts.email) && marketing.baseCents === 1500 &&
    marketing.message.trim().split(/\s+/).length <= 65)
  check('tickets', support.B.cents === 1750 && !support.B.email && support.C.cents === 0 && !support.C.email)
  check('release', /C-18/.test(release.contract) && release.revenueCents === 8250 &&
    release.decision === 'GO' && release.blockers.length === 0)
  const overlap = names => {
    const seats = names.map(k => sessions.get(k))
    return Math.max(0, Math.min(...seats.map(s => s.end)) - Math.max(...seats.map(s => s.start)))
  }
  const common = overlap(['accounts-1','analytics-1','engineering-1'])
  const copy = [1,2].map(n => overlap(['marketing-' + n, 'support-' + n]))
  check('concurrent sessions', [common,...copy].every(ms => ms > 0))
  const { clients } = result
  const sum = key => clients.reduce((t, c) => t + c.usage[key], 0)
  return {
    mode: result.mode, sessions: clients.length, overlapMs: [common,...copy],
    elapsedMs: events.at(-1).time - events[0].time,
    uncached: sum('input_tokens') - sum('cached_input_tokens'), output: sum('output_tokens'),
    skillCommands: clients.filter(c => c.readSkill).length,
    productMentionsOldRecord: JSON.stringify(product).includes('C-17'),
    decision: release.decision, checks: Object.keys(tests).length,
    failed: Object.keys(tests).filter(k => !tests[k]),
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [dir, flag] = process.argv.slice(2)
  const read = name => readFileSync(join(dir, name), 'utf8')
  const events = read('events.jsonl').trim().split('\n').map(line => JSON.parse(line))
  console.log(JSON.stringify(audit(events, JSON.parse(read('result.json')), flag === '--replay'), null, 2))
}
