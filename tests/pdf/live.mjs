// Explicit, chargeable evaluation. Never imported by CI or installed with ryvz.
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { example, exec, fixture, project, temp, verify } from './fixture.mjs'
import { trial } from './trial.mjs'

const [permission, output, mode, choice] = process.argv.slice(2)
const orders = ['CEBAD', 'ADCEB', 'EBADC']
const arms = [...orders[0]]
if (permission !== '--live' || !output || !['matrix', 'context', 'fault', 'missing', 'dates', 'full'].includes(mode) ||
    (mode !== 'matrix' && !arms.includes(choice))) {
  throw new Error('Usage: node tests/pdf/live.mjs --live OUTPUT matrix | {context|fault|missing|dates|full} ARM')
}
const out = resolve(output)
mkdirSync(out, { recursive: true, mode: 0o700 })
const codex = process.env.CODEX_BIN || 'codex'
const model = process.env.MODEL || 'gpt-6.3-astra'
const effort = 'low'
const version = cmd => exec('.', cmd, ['--version']).trim()
const cli = version(codex)
if (!cli.startsWith('codex-cli ')) throw new Error('Set CODEX_BIN to the OpenAI Codex CLI')
const context = mode === 'context'
const dates = mode === 'dates'
const expanded = dates || mode === 'full'
const hash = createHash('sha256')
for (const path of ['acceptance.mjs', 'config.toml', 'fixture.mjs', 'trial.mjs', 'live.mjs']) {
  hash.update(readFileSync(join(import.meta.dirname, path)))
}
if (expanded) hash.update(readFileSync(join(import.meta.dirname, 'dates.mjs')))
if (dates) hash.update(readFileSync(join(import.meta.dirname, 'sample.patch')))
for (const entry of readdirSync(fixture, { recursive: true, withFileTypes: true })
  .filter(e => e.isFile()).map(e => join(e.parentPath, e.name)).sort()) hash.update(readFileSync(entry))
hash.update(readFileSync(join(fixture, '../../ryvz.lock')))
const build = mode === 'matrix' || !['A', 'B'].includes(choice) ? version(process.env.RYVZ_BIN || 'ryvz') : null
const environment = { cli, model, effort, build, node: process.version, bwrap: version('bwrap'),
  protocol: hash.digest('hex'),
  ...(context && { openctx: version('openctx') }) }

function session(p, trace, stage, prompt, schema) {
  return temp(dir => {
    const format = join(dir, 'schema.json')
    const answer = join(dir, 'answer.json')
    writeFileSync(format, JSON.stringify(schema))
    const start = Date.now()
    const lines = exec(p.cwd, codex, [
      'exec', '--ignore-user-config', '--ephemeral', '--no-subagents', '--no-read-memories',
      '--web-search', 'disabled', '--model', model, '--effort', effort, '--sandbox', 'read-only',
      '--json', '--output-schema', format, '-o', answer, '-',
    ], { env: p.env, input: prompt, timeout: 480000, maxBuffer: 32 * 1024 * 1024 })
    // Keep counters and observed reads only. Never persist raw commands or tool transcripts.
    const events = lines.trim().split('\n').map(line => JSON.parse(line))
    const usage = events.find(e => e.type === 'turn.completed')?.usage
    if (!usage) throw new Error('Incomplete model turn')
    const commands = events.filter(e => e.type === 'item.completed' &&
      e.item.type === 'command_execution' && e.item.exit_code === 0).map(e => e.item.command).join('\n')
    const hits = regex => [...new Set([...commands.matchAll(regex)].map(m => m[1]))].sort()
    const reads = hits(/(?:procedures\/|ryvz\s+read\s+)([a-z][a-z0-9-]*)/g)
    const roles = hits(/ryvz\s+role\s+([a-z][a-z0-9-]*)/g)
    const docs = hits(/(?:docs\/product\/)?((?:exports|index|launch)\.md)/g)
    const elapsed = Date.now() - start
    const promptHash = createHash('sha256').update(prompt).digest('hex')
    trace.push({ stage, elapsed, usage, reads, roles, docs, promptHash, cliUsed: /\bryvz\s/.test(commands) })
    console.log(new Date().toISOString(), stage, elapsed, 'ms', reads.join(',') || '-')
    return JSON.parse(readFileSync(answer, 'utf8'))
  })
}

function run(id, arm) {
  const report = join(out, id + '.json')
  if (existsSync(report)) {
    const previous = JSON.parse(readFileSync(report))
    if (JSON.stringify(previous.environment) !== JSON.stringify(environment)) throw new Error('Environment changed')
    return
  }
  console.log(new Date().toISOString(), 'start', id)
  temp(root => {
    const start = Date.now()
    const p = project(root, arm, context, mode === 'missing')
    const trace = []
    // The follow-up starts both variants from the same originally approved C1 change.
    const seed = dates ? example() : null
    const result = trial(p, (stage, ...args) => {
      if (seed && (stage === 'code' || stage === 'copy') && seed[stage]) {
        const value = seed[stage]
        delete seed[stage]
        return value
      }
      return session(p, trace, stage, ...args)
    }, { inject: mode === 'fault', check: cwd => verify(cwd, true, expanded) })
    if (dates && result.rounds.length && result.rounds[0].digest !== seed.digest) {
      throw new Error('Initial patch changed')
    }
    const elapsed = Date.now() - start
    writeFileSync(join(out, id + '.patch'), p.patch(), { mode: 0o600 })
    writeFileSync(report, JSON.stringify({ id, environment, elapsed, trace, ...result }, null, 2) + '\n',
      { flag: 'wx', mode: 0o600 })
    console.log(id, result.status, result.rounds.length, result.reason || '')
  })
}

if (mode === 'matrix') {
  for (const [i, order] of orders.entries()) for (const arm of order) run(arm + (i + 1), arm)
} else {
  for (let n = 1; n <= (context ? 3 : 1); n++) run(mode + '-' + choice + n, choice)
}
