// Replay every final snapshot, including a rejected one, against the new checks.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { cpSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { exec, fixture, temp, verify } from './fixture.mjs'

const dir = process.argv[2]
const files = readdirSync(dir).filter(name => /^(?:(?:dates|context|fault|full)-)?[A-E][1-3]\.json$/.test(name)).sort()
assert.ok(files.length, 'No reports')
const probes = ['old', 'basic', 'ordinal', 'week', 'fractional']
console.log(['id', ...probes].join('\t'))
for (const file of files) {
  const { id, rounds, reason } = JSON.parse(readFileSync(join(dir, file)))
  assert.equal(file, id + '.json')
  if (!rounds.length || reason === 'handoff') continue
  temp(root => {
    cpSync(fixture, root, { recursive: true })
    exec(root, 'git', ['init', '-q'])
    const input = readFileSync(join(dir, id + '.patch'))
    assert.equal(createHash('sha256').update(input).digest('hex'), rounds.at(-1).digest)
    exec(root, 'git', ['apply', '-'], { input })
    const qa = verify(root, true, true)
    const failures = qa.failedCases.map(name => name.split(' ')[1])
    assert.ok(failures.every(key => probes.includes(key)), id + ' failed an original check')
    assert.equal(qa.code.length, Number(failures.length > 0), id + ' failed to replay')
    console.log([id, ...probes.map(key => Number(!failures.includes(key)))].join('\t'))
  })
}
