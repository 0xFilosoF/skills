import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { example, exec, files, ids, project, roles, temp, verify } from './fixture.mjs'
import { handoff, trial } from './trial.mjs'

const plan = {
  blocked: '', sources: ['docs/product/exports.md'], criteria: ['Use approved decisions'],
  code: { role: 'engineering', skills: ['evidence-driven-engineering'], brief: 'Implement and test.' },
  copy: { role: 'marketing', skills: ['writing-clearly-and-concisely'], brief: 'Write copy.' },
  review: { role: 'engineering', skills: ['code-review'], brief: 'Review the diff.' },
}

// Only this reviewed, checked-in example runs without the live sandbox.
const sample = { plan, ...example() }
const quotes = Object.fromEntries(['date', 'audience', 'sharedAllowance', 'period', 'carryover', 'existing']
  .map(k => [k, sample.copy.announcement.trim()]))
const approval = { code: [], copy: [], quotes }
const clean = () => ({ code: [], copy: [] })

test('native links and both CLI selections expose the same 45 procedure bodies', () => temp(root => {
  const b = project(join(root, 'native'), 'B')
  const d = project(join(root, 'roles'), 'D')
  const e = project(join(root, 'direct'), 'E')
  const selected = roles.flatMap(role => JSON.parse(d.ryvz('role', role)).skills.map(s => s.id))
  assert.equal(ids.length, 45)
  assert.deepEqual([...new Set(selected)].sort(), ids)
  assert.equal(e.ryvz('index').trim(), 'skills\t' + ids.join(', '))
  for (const id of ids) {
    const original = readFileSync(join(b.cwd, 'procedures', id, 'SKILL.md'), 'utf8')
    assert.equal(d.ryvz('read', id), original, id)
    assert.equal(e.ryvz('read', id), original, id)
  }
}))

test('only the guidance mechanism changes between direct, structured handoffs', () => temp(root => {
  const messages = {}
  for (const arm of ['A', 'B', 'C', 'D', 'E']) {
    const p = project(join(root, arm), arm)
    messages[arm] = handoff(p, plan, 'code', [], p.digest())
    assert.equal(messages[arm].includes('ryvz read'), !p.native)
    assert.equal(messages[arm].includes('Handoff from the planner'), 'BDE'.includes(arm))
    assert.equal(messages[arm].includes('Use the `engineering` role'), arm === 'D')
  }
  const transfer = msg => msg.slice(msg.indexOf('Handoff from the planner'))
  assert.equal(transfer(messages.B), transfer(messages.E))
  assert.equal(transfer(messages.D), transfer(messages.E))
  assert.doesNotMatch(messages.A, /exports\.md|Use approved decisions/)
}))

test('a broken service and false promise return to both owners before a fresh review', () => temp(root => {
  const p = project(root, 'B')
  const stages = []
  const result = trial(p, (stage, prompt) => {
    if (stages.includes(stage) && stage !== 'review') {
      assert.match(prompt, stage === 'code' ? /Acceptance failed/ : /Unverified announcement/)
      assert.doesNotMatch(prompt, stage === 'code' ? /Unverified announcement/ : /Acceptance failed/)
    }
    stages.push(stage)
    return stage === 'review' ? approval : sample[stage]
  }, { inject: true, check: cwd => verify(cwd, false) })
  assert.equal(result.status, 'accepted')
  assert.deepEqual(stages, ['plan', 'code', 'copy', 'review', 'code', 'copy', 'review'])
  const [broken, corrected] = result.rounds
  assert.equal(broken.qa.failedCases.length, 8)
  assert.notEqual(broken.digest, corrected.digest)
  assert.equal(corrected.digest, sample.digest)
  assert.deepEqual(corrected.qa.code, [])
  assert.deepEqual(corrected.qa.copy, [])
}))

test('a copy blocker never rewrites code and stops after two repair rounds', () => temp(root => {
  const p = project(root, 'A')
  const result = trial(p, stage => stage === 'review' ? { ...approval, copy: ['Unsupported offer'] } : sample[stage],
    { check: clean })
  assert.equal(result.reason, 'repair limit')
  assert.deepEqual(result.rounds.map(r => r.owners), [['code', 'copy'], ['copy'], ['copy']])
}))

test('a missing decision, draft citation or invalid route stops before implementation', () => temp(root => {
  const p = project(root, 'D', false, true)
  assert.match(readFileSync(join(p.cwd, plan.sources[0]), 'utf8'), /undecided cutoff/)
  for (const [reason, override] of [
    ['decision', { blocked: 'Unknown cutoff' }],
    ['authority', { sources: ['docs/product/launch.md'] }],
    ['handoff', { code: { ...plan.code, role: 'marketing' } }],
  ]) {
    const result = trial(p, stage => {
      assert.equal(stage, 'plan')
      return { ...plan, ...override }
    })
    assert.equal(result.reason, reason)
    assert.equal(p.patch(), '')
  }
}))

test('reject changes between acceptance checks and review', () => temp(root => {
  const p = project(root, 'B')
  assert.throws(() => trial(p, stage => stage === 'review' ? approval : sample[stage], {
    check() {
      p.write('copy', ['Stale', 'Changed'])
      return clean()
    },
  }), /Stale QA or review/)
}))

test('OpenCtx requires the approved decision and leaves the direct arm role-free', {
  skip: process.env.RYVZ_TEST_CONTEXT !== '1',
}, () => temp(root => {
  const p = project(root, 'E', true)
  const prompt = () => handoff(p, plan, 'review', [], p.digest())
  const first = prompt()
  assert.match(first, /local:exports/)
  assert.doesNotMatch(first, /first month free/)
  assert.equal(p.ryvz('index').trim(), 'skills\t' + ids.join(', '))
  const record = join(p.cwd, plan.sources[0])
  writeFileSync(record, readFileSync(record, 'utf8').replace('50 successful', '100 successful'))
  const changed = prompt()
  assert.match(changed, /100 successful/)
  const snapshot = text => text.match(/Snapshot .([a-f0-9]{64})/)[1]
  assert.notEqual(snapshot(first), snapshot(changed))
  writeFileSync(record, readFileSync(record, 'utf8').replace('type: Term', 'type: Term\nstatus: draft'))
  assert.throws(prompt, /failed/)
}))

test('the recorded repair fixes the missed eligibility defect on the reviewed snapshot', () => temp(root => {
  const data = readFileSync(join(import.meta.dirname, 'results.tsv'), 'utf8').trim().split('\n')
  const header = data[0].split('\t')
  const digest = id => data.find(line => line.startsWith(id + '\taccepted\t')).split('\t')[header.indexOf('digest')]
  const p = project(root, 'A')
  const apply = (...args) => exec(p.cwd, 'git', ['apply', '--index', ...args])
  const repair = join(import.meta.dirname, 'date-repair.patch')
  apply(join(import.meta.dirname, 'sample.patch'))
  assert.equal(p.digest(), digest('C1'))
  apply('--include=test/quota.test.mjs', repair)
  assert.ok(verify(p.cwd, false).code.some(message => message.startsWith('Public tests failed')))
  apply('--include=src/export.mjs', repair)
  assert.equal(p.digest(), digest('dates-B1'))

  // An approving reviewer alone cannot bypass a failed business check.
  const [source, tests] = files.code.map(path => readFileSync(join(p.cwd, path), 'utf8'))
  const replay = project(join(root, 'receiver'), 'E')
  const result = trial(replay, (stage, prompt) => {
    if (stage === 'review') return approval
    if (stage === 'code' && prompt.includes('ISO old')) return { source, tests }
    return sample[stage]
  }, { check: cwd => verify(cwd, false, true) })
  assert.equal(result.status, 'accepted')
  assert.deepEqual(result.rounds.map(r => r.owners), [['code', 'copy'], ['code']])
  assert.deepEqual(result.rounds.map(r => r.digest), [digest('C1'), digest('dates-B1')])
  assert.deepEqual(result.rounds.map(r => r.qa.failedCases.length), [5, 0])
}))
