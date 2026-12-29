// Summarize the counters and validate saved snapshots without executing candidate code.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const [directory, format] = process.argv.slice(2)
const priority = [...'ABCED']
const sum = values => values.reduce((a, b) => a + b, 0)
const median = values => {
  if (!values.length) return null
  const v = values.toSorted((a, b) => a - b)
  return Math.round((v[Math.floor(v.length / 2)] + v[Math.floor((v.length - 1) / 2)]) / 2)
}
function measured(directory) {
  const files = readdirSync(directory).filter(f => /^(?:context-|fault-|missing-|dates-|full-)?[A-E][1-3]\.json$/.test(f)).sort()
  assert.ok(files.length, 'No results')
  const versions = new Set()
  const rows = files.map(file => {
    const r = JSON.parse(readFileSync(join(directory, file), 'utf8'))
    const { id, arm, environment, rounds, trace } = r
    assert.equal(file, id + '.json')
    assert.equal(arm, id.at(-2))
    const { model, effort, protocol, cli, node, bwrap } = environment
    versions.add(JSON.stringify({ model, effort, protocol, cli, node, bwrap }))
    const last = rounds.at(-1)
    const patch = readFileSync(join(directory, id + '.patch'))
    if (last && r.reason !== 'handoff') assert.equal(createHash('sha256').update(patch).digest('hex'), last.digest)
    if (r.reason === 'decision') assert.equal(patch.length, 0)
    if (r.status === 'accepted') {
      assert.ok(rounds.length >= 1 && rounds.length <= 3)
      assert.deepEqual([...last.qa.code, ...last.qa.copy, ...last.review.code, ...last.review.copy], [])
      assert.equal(trace.at(-1).stage, 'review')
    }
    const tokens = name => sum(trace.map(t => t.usage[name]))
    const reads = trace.flatMap(t => t.reads)
    const planned = ['code', 'copy', 'review'].flatMap(stage => r.plan[stage]?.skills ?? [])
    const selected = new Set(planned)
    const recipients = trace.filter(t => t.stage !== 'plan' && r.plan[t.stage])
    const requested = t => r.plan[t.stage].skills
    return {
      id, result: r.reason || r.status, rounds: rounds.length,
      qaCode: sum(rounds.map(x => x.qa.code.length)), qaCopy: sum(rounds.map(x => x.qa.copy.length)),
      reviewCode: sum(rounds.map(x => x.review.code.length)), reviewCopy: sum(rounds.map(x => x.review.copy.length)),
      words: last?.qa.words || 0, ms: r.elapsed, turns: trace.length,
      input: tokens('input_tokens'), cached: tokens('cached_input_tokens'), output: tokens('output_tokens'),
      planned: selected.size, observed: new Set(reads).size,
      requestedReads: sum(recipients.map(t => requested(t).length)),
      matchedReads: sum(recipients.map(t => requested(t).filter(id => t.reads.includes(id)).length)),
      otherReads: sum(recipients.map(t => t.reads.filter(id => !requested(t).includes(id)).length)),
      cliTurns: trace.filter(t => t.cliUsed).length, roleTurns: trace.filter(t => t.roles.length).length,
      digest: last?.digest || '-',
    }
  })
  assert.equal(versions.size, 1, 'Mixed protocols or model environments')
  return rows
}

function published() {
  const table = name => readFileSync(join(import.meta.dirname, name), 'utf8')
    .trim().split('\n').map(line => line.split('\t'))
  const [header, ...lines] = table('results.tsv')
  const [, ...audit] = table('date-audit.tsv')
  const scores = new Map(audit.map(([id, ...checks]) => {
    assert.equal(checks.length, 5)
    assert.ok(checks.every(check => check === '1' || check === '0'))
    return [id, sum(checks.map(Number))]
  }))
  const rows = lines.map(cells => {
    assert.equal(cells.length, header.length)
    const row = Object.fromEntries(header.map((k, i) =>
      [k, ['id', 'result', 'digest'].includes(k) ? cells[i] : Number(cells[i])]))
    if (row.digest !== '-') assert.ok(scores.has(row.id), 'Missing audit for ' + row.id)
    return { ...row, dates: scores.get(row.id) }
  })
  assert.equal(new Set(rows.map(r => r.id)).size, rows.length)
  assert.equal(audit.length, rows.filter(r => r.digest !== '-').length)
  return rows
}

const rows = directory ? measured(directory) : published()
if (format === '--tsv') {
  console.log(Object.keys(rows[0]).join('\t'))
  for (const row of rows) console.log(Object.values(row).join('\t'))
} else {
  const arms = priority.map(arm => {
    const group = rows.filter(r => r.id.startsWith(arm))
    const accepted = group.filter(r => r.result === 'accepted')
    return {
      arm, n: group.length, first: accepted.filter(r => r.rounds === 1).length, final: accepted.length,
      ...(!directory && { audited: accepted.filter(r => r.dates === 5).length }),
      repairs: sum(group.map(r => Math.max(0, r.rounds - 1))),
      seconds: median(accepted.map(r => r.ms / 1000)), totalSeconds: Math.round(sum(group.map(r => r.ms)) / 1000),
      input: median(group.map(r => r.input)),
      cached: median(group.map(r => r.cached)), uncached: median(group.map(r => r.input - r.cached)),
      output: median(group.map(r => r.output)),
    }
  })
  if (format === '--best') {
    assert.ok(arms.every(a => a.n === 3), 'Incomplete matrix')
    assert.ok(arms.some(a => a.final), 'No accepted variant')
    console.log(arms.sort((a, b) => b.final - a.final || b.first - a.first || a.repairs - b.repairs)[0].arm)
  } else {
    if (!directory) console.log('Original approvals (final) and those that also passed all five new date checks (audited)')
    if (arms.some(a => a.n)) console.table(arms.filter(a => a.n))
    const extras = rows.filter(r => r.id.includes('-'))
    if (extras.length) console.table(extras.map(({ id, result, rounds, qaCode, qaCopy, dates }) =>
      ({ id, result, rounds, qaCode, qaCopy, ...(!directory && { dates: dates === undefined ? '—' : dates + '/5' }) })))
  }
}
