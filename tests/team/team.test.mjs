import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { exec, temp } from '../pdf/fixture.mjs'
import { Board } from './board.mjs'
import { jobs } from './case.mjs'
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
