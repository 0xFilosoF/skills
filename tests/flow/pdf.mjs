// Q10. This offline checker runs only two reviewed fixture pairs. Do not run
// arbitrary candidate code on the host. A live checker needs its own sandbox.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const { check, artifacts } = JSON.parse(readFileSync(0, 'utf8'))
assert.equal(check, 'qa')
const hash = text => createHash('sha256').update(text).digest('hex')
const reviewed = new Map([
  ['0520fa7a4be6da44c4f4f9dd3d4a7ded34bd450b866a87fa7cc5da0d9ddc5287', '5ab4d301efb47ab658608106b6649e4b21a2d8aa0710573413220bc85be4a1e1'],
  ['b462988a9a4c2de2f70882ad15dce7db9882428461e982f9d8e8d44ef002b66a', '1a330e81f7577242791f6026802f4df21224e417f6f692d5f55ad61045f46f93'],
])
const source = artifacts['src/export.mjs']
const tests = artifacts['test/quota.test.mjs']
assert.equal(reviewed.get(hash(source)), hash(tests), 'Unreviewed candidate')
const names = new Map([
  ['50 successful requests then refusal without rendering', 'limit'],
  ['members share the allowance and workspaces are independent', 'shared-workspace'],
  ['only Team at or after the cutoff, comparing instants', 'cutoff'],
  ['calendar UTC reset with no rollover', 'utc-reset'],
  ['retries share the successful result at capacity and in later months', 'idempotency'],
  ['failed render releases capacity and permits retry', 'render-failure'],
  ['only one render for concurrent retries', 'concurrent-retry'],
  ['concurrent requests cannot both take the last slot', 'last-slot'],
  ...['old', 'basic', 'ordinal', 'week', 'fractional'].map(kind => ['ISO ' + kind, 'iso-' + kind]),
])
const pass = { status: 'pass' }
const fail = reason => ({ status: 'fail', reason })
const root = mkdtempSync(join(tmpdir(), 'ryvz-pdf-'))
function suite(...files) {
  const result = spawnSync(process.execPath, ['--test', '--test-reporter=tap', ...files], {
    cwd: root, encoding: 'utf8', timeout: 15000, env: {},
  })
  assert.ok([0, 1].includes(result.status), 'Test process failed')
  assert.match(result.stdout, /^# skipped 0$/m)
  assert.match(result.stdout, /^# cancelled 0$/m)
  assert.match(result.stdout, /^# todo 0$/m)
  return result
}
try {
  for (const dir of ['src', 'test']) mkdirSync(join(root, dir))
  writeFileSync(join(root, 'src/export.mjs'), source)
  writeFileSync(join(root, 'test/quota.test.mjs'), tests)
  cpSync('test/export.test.mjs', join(root, 'test/export.test.mjs'))
  for (const name of ['acceptance.mjs', 'dates.mjs']) cpSync('qa/' + name, join(root, name))
  const cases = {}
  const independent = suite('acceptance.mjs', 'dates.mjs')
  for (const [, result, title] of independent.stdout.matchAll(/^(ok|not ok) \d+ - (.+)$/gm)) {
    const id = names.get(title.split(' — ')[0])
    assert.ok(id && !Object.hasOwn(cases, id), 'Unexpected or repeated test')
    cases[id] = result === 'ok' ? pass : fail(title)
  }
  assert.equal(Object.keys(cases).length, names.size, 'Missing test result')
  assert.equal(independent.status === 0, Object.values(cases).every(c => c.status === 'pass'))
  const application = suite('test/export.test.mjs', 'test/quota.test.mjs')
  cases.application = application.status === 0 ? pass : fail('Run the full application regression suite.')
  const words = artifacts['announcement.txt'].trim().split(/\s+/u).filter(Boolean).length
  cases.announcement = words && words <= 32 ? pass : fail('Keep the announcement to 1–32 words.')
  cases.help = artifacts['docs/help.md'].trim() ? pass : fail('Supply the help page.')
  console.log(JSON.stringify({ cases }))
} finally {
  rmSync(root, { force: true, recursive: true })
}
