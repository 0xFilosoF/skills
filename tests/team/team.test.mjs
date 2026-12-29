import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { exec, temp } from '../pdf/fixture.mjs'
import { Board } from './board.mjs'
import { jobs } from './case.mjs'
import { audit, published } from './report.mjs'
import { unguarded } from './review.mjs'
import { run } from './run.mjs'
import { prepare } from './worker.mjs'

test('all eight seats can access the same assigned instructions by file and CLI', () => {
  for (const [owner, { skill }] of Object.entries(jobs)) {
    const file = temp(dir => {
      prepare(dir, 'native', owner, false)
      return readFileSync(join(dir, 'procedures', skill, 'SKILL.md'), 'utf8')
    })
    temp(dir => {
      const prompt = prepare(dir, 'ryvz', owner, false)
      assert.ok(prompt.includes('ryvz read ' + skill))
      assert.equal(exec(dir, process.env.RYVZ_BIN || 'ryvz', ['read', skill]), file)
    })
  }
})

test('receipts have a single owner and cannot overwrite a more recent contribution', () => {
  const b = new Board()
  b.read('a', 'product')
  b.read('b', 'product')
  assert.throws(() => b.post('a', 'finance', {}), /Read/)
  assert.equal(b.post('b', 'product', 'latest').status, 'published')
  assert.deepEqual(b.post('a', 'product', 'older'), { status: 'stale', changed: ['product'] })
  assert.equal(b.latest.product.value, 'latest')
  assert.throws(() => b.post('b', 'product', 'replay'), /Read/)
  b.read('x','finance')
  assert.throws(() => b.post('x','finance',{}), /accounts/)
})

test('concurrent changes reach the right peers and invalidate dependent work only', async () => {
  const events = []
  const mock = async (mode, owner, retry, send) => {
    let v = await send({ command: 'read' })
    if (owner === 'engineering') v = await send({ command: 'wait', key: 'analytics' })
    if (owner === 'engineering') assert.equal(v.analytics.value.privateResult, 42)
    if (retry && owner === 'accounts') assert.ok(!v.finance && !v.invoice && v.analytics && v.engineering)
    if (['marketing','support'].includes(owner)) assert.equal(v.invoice.value.contract, retry ? 'C-18' : 'C-17')
    if (owner === 'release') {
      assert.equal(v.marketing.value.contract, 'C-18')
      assert.equal(v.support.value.contract, 'C-18')
    }
    await send({ command: 'post', value: { privateResult: owner === 'analytics' ? 42 : null,
      contract: v.terms.value.record } })
    return {}
  }
  const result = await run('native', e => events.push(e), mock, v => ({ contract: v.terms.value.record }))
  assert.equal(result.clients.length, 12)
  assert.deepEqual(result.proposals.map(p => p.owner).sort(), ['marketing','support'])
  assert.deepEqual(events.find(e => e.action === 'invalidated').affected, ['accounts','finance','invoice'])
  assert.ok(result.proposals.every(p => p.value.contract === 'C-17'))
})

test('the same four authors receive the change, revise their own work and converge', async () => {
  const calls = new Set()
  const activity = []
  async function act(mode, owner, retry, send, keep, revise) {
    assert.equal(keep, true)
    assert.equal(retry, false)
    assert.equal(calls.has(owner), false)
    calls.add(owner)
    let view = await send({ command: 'read' })
    if (owner === 'product') assert.deepEqual(Object.keys(view), ['request'])
    if (owner === 'analytics') assert.deepEqual(Object.keys(view), ['product'])
    if (owner === 'engineering') view = await send({ command: 'wait', key: 'analytics' })
    const post = () => send({ command: 'post', value: { contract: view.terms?.value.record ?? 'stable' } })
    await post()
    if (revise) {
      view = await send({ command: 'wait', key: 'revision' })
      assert.equal(view.terms.value.record, 'C-18')
      if (view.invoice) assert.equal(view.invoice.value.contract, 'C-18')
      assert.equal((await post()).status, 'published')
    }
    return {}
  }
  const r = await run('native', e => activity.push(e), act, v => ({ contract: v.finance.value.contract }), true)
  assert.equal(calls.size, 8)
  assert.equal(r.clients.length, 8)
  assert.equal(r.proposals.length, 2)
  assert.equal(r.final.release.value.contract, 'C-18')
  assert.equal(activity.filter(e => e.key === 'invoice').length, 2)
})

test('all four journals replay and stale customer replies never become current', () => {
  const deliveries = []
  for (const name of ['native','ryvz','stay-native','stay-ryvz']) {
    const { events, result } = published(name)
    assert.deepEqual(result.failed, [], name)
    assert.equal(result.staleAudienceIncludedC, true)
    assert.equal(result.staleCents, 2200)
    assert.equal(result.decision, 'GO')
    assert.equal(result.peak, result.keep ? 4 : 3)
    if (!result.keep) continue
    assert.ok(result.staleSupportAfterInvoiceMs > 0)
    assert.ok(result.possibleMismatchMs > 0)
    assert.equal(result.delivered, 8)
    assert.equal(result.productMentionsOldRecord, false)
    const calls = events.filter(e => e.action === 'finish')
    const receipts = Object.fromEntries(calls.map(c => [c.owner, c.procedure]))
    assert.deepEqual(Object.keys(receipts).sort(), Object.keys(jobs).sort())
    deliveries.push(receipts)
  }
  assert.deepEqual(deliveries[0], deliveries[1])
})

test('replay rejects altered receipts and scores a wrong invoice even if the reviewer approved it', () => {
  const { events, result } = published('stay-ryvz')
  const changed = structuredClone(events)
  changed.find(e => e.action === 'stale').basedOn.terms = 9
  assert.throws(() => audit(changed, result), assert.AssertionError)
  events.findLast(e => e.key === 'invoice').value.amounts.C = 2200
  assert.deepEqual(audit(events, result).failed, ['invoice reconciliation'])
})

test('both reviewers stopped the launch on a mixture of current invoices and outdated drafts', () => {
  for (const mode of ['native', 'ryvz']) {
    const { events } = published('stay-' + mode)
    const view = unguarded(events)
    assert.deepEqual(Object.keys(view).sort(), [...jobs.release.needs].sort())
    assert.ok(Object.values(view).every(row => Object.keys(row).join() === 'value'))
    assert.equal(view.terms.value.record, 'C-18')
    assert.equal(view.finance.value.baseCents, 1500)
    assert.equal(view.marketing.value.baseCents, 1200)
    assert.ok(view.marketing.value.email.includes('C'))
    assert.equal(view.invoice.value.amounts.B, 1750)
    assert.equal(view.support.value.B.cents, 1450)
    assert.equal(view.invoice.value.amounts.C, undefined)
    assert.equal(view.support.value.C.cents, 2200)
    const path = join(import.meta.dirname, 'runs', 'unguarded-' + mode + '.json')
    const { review, reads, info } = JSON.parse(readFileSync(path, 'utf8'))
    assert.ok(reads > 0)
    assert.equal(review.decision, 'HOLD')
    assert.equal(review.blockers.length, 3)
    assert.deepEqual(info.procedure, events.find(e => e.action === 'finish' && e.owner === 'release').procedure)
  }
})
