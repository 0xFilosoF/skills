// The same pinned openctx as the workspace tests. All records are synthetic.
import assert from 'node:assert/strict'
import { cpSync, existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { exec, temp } from '../pdf/fixture.mjs'

test('private guides require authorized citations and the exact policy for each audience',
  { skip: !process.env.RYVZ_TEST_CONTEXT }, () => temp(root => {
    cpSync(join(import.meta.dirname, '../../examples/flow/wiki'), root, { recursive: true })
    const cli = process.env.RYVZ_BIN || 'ryvz'
    const flow = (...args) => JSON.parse(exec(root, cli, ['flow', ...args]))
    const wiki = (args, input) => exec(root, 'openctx', [
      '--config', 'workspace.toml', '--format', 'json', 'wiki', ...args, '--permissions', 'permissions.toml',
    ], { input })
    const check = () => JSON.parse(exec(root, 'python3', ['check.py', '--drafts', 'ready']))
    const run = (...args) => flow('run', 'guides', '--jobs', '2', '--checker', 'python3',
      '--checker-arg', 'check.py', ...args, '--', 'python3', 'work.py')
    exec(root, cli, ['init', '--minimal', '--roles', 'product,marketing,engineering'])
    flow('start', 'guides', '--plan', 'plan.toml')
    for (const id of ['support', 'settlement']) {
      const input = wiki(['draft', '--page', id, '--locale', 'en'])
      assert.doesNotMatch(input, id === 'support' ? /ledger/ : /14 days/)
      exec(root, cli, ['flow', 'set', 'guides', id + '-brief', '--revision', '1'], { input })
    }
    assert.throws(() => run('--attempts', '1'), /attempt limit reached for support/)
    const first = flow('report', 'guides')
    assert.equal(first.snapshot, null)
    assert.deepEqual(first.checks.guides.evidence.cases, {
      'support-en-citations': 'pass', 'support-en-wording': 'fail',
      'settlement-en-citations': 'pass', 'settlement-en-wording': 'pass',
    })
    assert.deepEqual(first.returns, { guides: { support: 1 } })
    assert.doesNotMatch(JSON.stringify(first), /ledger|days' notice/)
    const { events, snapshot } = run()
    assert.deepEqual(events.map(e => e.task), ['support', 'guides', 'review'])
    assert.deepEqual(run(), { events: [], snapshot })
    const pin = ['--require-plan', 'plan.toml', '--expect', snapshot]
    flow('check', 'guides', ...pin, '--export', 'ready')
    assert.deepEqual(check(), { pages: 2, requires_human_review: true })

    const path = join(root, 'ready/support.en.json')
    const original = readFileSync(path, 'utf8')
    const wrong = original.replace('14 days', '30 days')
    // Claim ranges are still valid even when the words contradict the cited rule.
    const validation = JSON.parse(wiki(['validate', '--draft', '-'], wrong))
    assert.ok(validation.valid && validation.requires_human_review)
    writeFileSync(path, wrong)
    assert.throws(check, /Unapproved wording/)
    writeFileSync(path, JSON.stringify({ ...JSON.parse(original), claims: [] }))
    assert.throws(check, /OpenCtx refused/)
    writeFileSync(path, original)
    renameSync(path, join(root, 'outside'))
    assert.throws(check, /inventory mismatch/)
    renameSync(join(root, 'outside'), path)

    // Revocation must also stop the independent recheck of an existing export.
    writeFileSync(join(root, 'permissions.toml'), 'grants = []\n')
    assert.throws(check, /Blocked or empty/)
    assert.equal(flow('status', 'guides').snapshot, null)
    assert.throws(run, /exited/)
    assert.throws(() => flow('check', 'guides', ...pin, '--export', 'unsafe'), /incomplete/)
    assert.ok(!existsSync(join(root, 'unsafe')))
    assert.deepEqual(flow('report', 'guides').returns, first.returns)
  }))
