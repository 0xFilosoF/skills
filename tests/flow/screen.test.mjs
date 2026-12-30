import assert from 'node:assert/strict'
import test from 'node:test'
import { plan, score } from './screen.mjs'

const pin = 'sha256:' + 'b'.repeat(64)
const models = ['fixture-strong', 'fixture-small'].map(id => ({ id, reasoning: 'default', client: 'fixture-1' }))
const protocol = { models, fixtures: { pdf: pin, amendment: pin, stock: pin } }
const key = plan(protocol, 'synthetic-only')
const blank = key => key.runs.map(({ id }) => ({ id, outcome: 'unstarted' }))
const points = { requirements: 30, correctness: 25, design: 15, changes: 15, tests: 10, documentation: 5 }
const pass = { approved: true, outcome: 'pass', critical: [], points, seconds: 12, tokens: 10 }

test('freeze all 126 slots and keep single-model questions separate', () => {
  assert.equal(key.runs.length, 126)
  assert.equal(new Set(key.runs.map(r => r.id)).size, 126)
  assert.deepEqual(plan(protocol, key.seed), key)
  assert.notDeepEqual(plan(protocol, 'another-seed').runs, key.runs)
  assert.throws(() => plan({ ...protocol, models: [models[0], models[0]] }, 'test'))
  const single = plan({ ...protocol, models: [models[0]] }, 'test')
  assert.equal(score(single, blank(single)).crossModel, 'unanswered')
})

test('critical defects override score, holds stay in the denominator and time is separate', () => {
  const rows = blank(key)
  function put(model, task, repeat, variant, changes = {}) {
    const index = key.runs.findIndex(r => r.model === models[model].id && r.task === task &&
      r.repeat === repeat && r.variant === variant)
    Object.assign(rows[index], pass, changes)
  }
  put(0, 'pdf', 1, 'A', { critical: ['protected-quota'] })
  put(0, 'pdf', 2, 'A', { outcome: 'justified-hold', approved: false, tokens: null })
  put(0, 'pdf', 3, 'A', { outcome: 'incomplete', approved: false })
  put(0, 'pdf', 1, 'G')
  put(1, 'pdf', 1, 'G')
  put(1, 'amendment', 1, 'E', { outcome: 'incomplete', approved: false, trigger: 'unreached', observations: [] })
  const { groups, comparisons } = score(key, rows)
  const first = groups[0]
  assert.equal(first.starts, 3)
  assert.equal(first.passes, 0)
  assert.equal(first.justifiedHolds, 1)
  assert.equal(first.falseApprovals, 1)
  assert.equal(first.incomplete, 1)
  assert.equal(first.diagnostic.sum, 300)
  assert.deepEqual(first.tokens, { sum: 20, reported: 2 })
  assert.equal(comparisons[0].wins, 1)
  assert.equal(comparisons[0].unpaired, 2)
  assert.equal(comparisons.find(c => c.model !== c.against && c.task === 'pdf').wins, 1)
  assert.equal(groups.find(g => g.unreached).task, 'amendment')
  assert.throws(() => score(key, rows.slice(1)))
  assert.throws(() => score(key, rows.map(() => rows[0])))
  assert.throws(() => score(key, rows.map(r => ({ ...r, variant: 'G' }))))
})
