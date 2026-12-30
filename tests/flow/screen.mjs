// Generate a study key or score independently reviewed outcomes. Never start a model.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

const tasks = ['pdf', 'amendment', 'stock']
const variants = [...'ABCDEFG']
const rubric = { requirements: 30, correctness: 25, design: 15, changes: 15, tests: 10, documentation: 5 }
const errors = ['wrong-charge', 'disallowed-contact', 'protected-quota', 'superseded-decision', 'other-critical']
const hash = data => createHash('sha256').update(JSON.stringify(data)).digest('hex')
const present = value => typeof value === 'string' && value.trim().length > 0

export function plan({ models, fixtures }, seed) {
  assert.ok(present(seed), 'use a private randomization seed')
  assert.ok([1, 2].includes(models.length))
  assert.equal(new Set(models.map(model => model.id)).size, models.length, 'pin distinct model IDs')
  for (const model of models) assert.ok([model.id, model.reasoning, model.client].every(present))
  for (const task of tasks) assert.match(fixtures[task], /^sha256:[a-f0-9]{64}$/)
  const runs = []
  for (const { id: model } of models) for (const task of tasks) for (let repeat = 1; repeat <= 3; repeat++) {
    for (const variant of variants) {
      const id = hash([seed, fixtures[task], model, task, repeat, variant]).slice(0, 24)
      runs.push({ id, model, task, repeat, variant })
    }
  }
  runs.sort((a, b) => a.id.localeCompare(b.id, 'en'))
  return { version: 1, models, fixtures, seed, runs }
}

function grade(task, score) {
  const { approved, outcome, critical, points, seconds, tokens } = score
  assert.ok(['pass', 'fail', 'justified-hold', 'unnecessary-hold', 'incomplete'].includes(outcome))
  assert.equal(typeof approved, 'boolean')
  assert.ok(Array.isArray(critical) && critical.every(item => errors.includes(item)))
  for (const cost of [seconds, tokens]) assert.ok(cost === null || (Number.isFinite(cost) && cost >= 0))
  assert.ok(tokens === null || Number.isSafeInteger(tokens))
  if (task === 'amendment') {
    assert.ok(['delivered', 'unreached'].includes(score.trigger))
    assert.ok(Array.isArray(score.observations))
    for (const entry of score.observations) {
      assert.ok(present(entry.actor) && ['C-17', 'C-18'].includes(entry.revision))
    }
    if (score.trigger === 'delivered') assert.ok(score.observations.some(item => item.revision === 'C-17'))
  }
  let diagnostic = 0
  for (const [field, max] of Object.entries(rubric)) {
    assert.ok(Number.isInteger(points[field]) && points[field] >= 0 && points[field] <= max)
    diagnostic += points[field]
  }
  const success = outcome === 'pass' && critical.length === 0
  return { success, falseApproval: approved && !success, diagnostic, seconds, tokens, outcome,
    critical: critical.length > 0, unreached: score.trigger === 'unreached' }
}

export function score(key, reviews) {
  assert.deepEqual(key, plan(key, key.seed), 'study key changed')
  const rows = new Map(reviews.map(entry => [entry.id, entry]))
  assert.equal(rows.size, reviews.length, 'duplicate blind ID')
  assert.equal(rows.size, key.runs.length, 'account for every slot, including unstarted slots')
  const runs = key.runs.map(run => {
    const row = rows.get(run.id)
    assert.ok(row, 'missing blind ID')
    assert.ok(!['model', 'variant'].some(field => field in row), 'score blind')
    return { ...run, grade: row.outcome === 'unstarted' ? null : grade(run.task, row) }
  })
  const groups = []
  const comparisons = []
  const [strong, small] = key.models.map(model => model.id)
  for (const { id: model } of key.models) for (const task of tasks) {
    const find = (variant, who = model) => runs.filter(r => r.model === who && r.task === task && r.variant === variant)
      .sort((a, b) => a.repeat - b.repeat).map(r => r.grade)
    for (const variant of variants) {
      const starts = find(variant).filter(Boolean)
      const count = test => starts.filter(test).length
      const totals = field => {
        const reported = starts.map(s => s[field]).filter(n => n !== null)
        return { sum: reported.reduce((a, b) => a + b, 0), reported: reported.length }
      }
      const passes = count(s => s.success)
      groups.push({ model, task, variant, starts: starts.length, unstarted: 3 - starts.length, passes,
        passRate: starts.length ? passes / starts.length : null,
        falseApprovals: count(s => s.falseApproval), critical: count(s => s.critical),
        justifiedHolds: count(s => s.outcome === 'justified-hold'),
        unnecessaryHolds: count(s => s.outcome === 'unnecessary-hold'),
        incomplete: count(s => s.outcome === 'incomplete'), unreached: count(s => s.unreached),
        diagnostic: totals('diagnostic'), seconds: totals('seconds'), tokens: totals('tokens') })
    }
    const pairs = [['G', 'A'], ['G', 'E'], ['G', 'F'], ['C', 'B'], ['D', 'C']]
    if (model === small) pairs.push(['G', 'A', strong])
    for (const [a, b, against = model] of pairs) {
      const stats = { model, task, a, b, against, wins: 0, ties: 0, losses: 0, unpaired: 0 }
      const baseline = find(b, against)
      find(a).forEach((value, i) => {
        if (!value || !baseline[i]) stats.unpaired++
        else if (value.success === baseline[i].success) stats.ties++
        else if (value.success) stats.wins++
        else stats.losses++
      })
      comparisons.push(stats)
    }
  }
  return { crossModel: small ? 'paired where available' : 'unanswered', groups, comparisons }
}

if (import.meta.main) {
  const [command, file, arg] = process.argv.slice(2)
  assert.ok(['plan', 'score'].includes(command) && file && arg,
    'screen.mjs plan protocol.json SEED | score key.json reviews.json')
  const read = path => JSON.parse(readFileSync(path, 'utf8'))
  console.log(JSON.stringify(command === 'plan' ? plan(read(file), arg) : score(read(file), read(arg)), null, 2))
}
