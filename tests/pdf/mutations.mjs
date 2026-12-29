// Exploratory only. Run each generated regression suite against the same reviewed
// implementation and eight separately broken copies. Never modify a candidate.
import assert from 'node:assert/strict'
import { cpSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { exec, files, fixture, temp, verify } from './fixture.mjs'

const faults = {
  cap: ['MONTHLY_LIMIT = 50', 'MONTHLY_LIMIT = 51'],
  perMember: ['workspaceId, requestId, at } = request',
    'requestId, at } = request\n    const workspaceId = JSON.stringify([request.workspaceId, request.userId])'],
  existing: [' || Date.parse(createdAt) < TEAM_CUTOFF', ''],
  localMonth: ['new Date(at).toISOString().slice(0, 7)', 'at.slice(0, 7)'],
  replay: ['requestId, at } = request',
    "at } = request\n    const requestId = new Date(at).toISOString().slice(0, 7) + request.requestId"],
  failedCharge: ['months.set(month, months.get(month) - 1)', ''],
  duplicate: ['requests.set(requestId, pending)', 'pending.then(() => requests.set(requestId, pending), () => {})'],
  lastSlot: ['months.set(month, used + 1)', 'queueMicrotask(() => months.set(month, used + 1))'],
}
const expected = {
  cap: '50 successful', perMember: 'members share', existing: 'only Team', localMonth: 'calendar UTC',
  replay: 'retries share', failedCharge: 'failed render', duplicate: 'only one render', lastSlot: 'concurrent requests',
}

const directory = process.argv[2]
const runs = directory ? readdirSync(directory).filter(name => /^[A-E][1-3]\.json$/.test(name)).sort() : []
const suite = files.code[1]
const publicFailure = qa => qa.code.some(failure => failure.startsWith('Public tests failed'))
const skipped = (id, reason) => console.log([id, reason, ...Object.keys(faults).map(() => '-')].join('\t'))
temp(root => {
  cpSync(fixture, root, { recursive: true })
  exec(root, 'git', ['init', '-q'])
  exec(root, 'git', ['apply', join(import.meta.dirname, 'sample.patch')])
  const file = join(root, files.code[0])
  const service = readFileSync(file, 'utf8')
  function measure(id) {
    writeFileSync(file, service)
    const control = verify(root)
    assert.deepEqual(control.failedCases, [])
    if (publicFailure(control)) {
      skipped(id, 'incompatible')
      return
    }
    const caught = Object.entries(faults).map(([name, [from, to]]) => {
      assert.equal(service.split(from).length, 2, name)
      writeFileSync(file, service.replace(from, to))
      const qa = verify(root)
      assert.ok(qa.failedCases.some(test => test.startsWith(expected[name])), 'Acceptance suite missed ' + name)
      return Number(publicFailure(qa))
    })
    console.log([id, caught.reduce((a, b) => a + b), ...caught].join('\t'))
  }
  console.log(['id', 'caught', ...Object.keys(faults)].join('\t'))
  if (!directory) return measure('sample')
  assert.ok(runs.length, 'No matrix reports')
  for (const name of runs) {
    const { status, id } = JSON.parse(readFileSync(join(directory, name)))
    assert.equal(name, id + '.json')
    if (status !== 'accepted') {
      skipped(id, 'blocked')
      continue
    }
    rmSync(join(root, suite))
    const input = readFileSync(join(directory, id + '.patch'))
    exec(root, 'git', ['apply', '--include=' + suite, '-'], { input })
    measure(id)
  }
})
