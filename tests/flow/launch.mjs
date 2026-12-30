// One synthetic launch. The controller supplies an external consent change, never routes a repair.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { example, exec, files, fixture, task, verify } from '../pdf/fixture.mjs'

const [mode, directory, ...options] = process.argv.slice(2)
const checked = options.includes('--checked')
const context = options.includes('--context')
if (!['--live','--offline'].includes(mode) || !directory || options.some(o => !['--checked','--context'].includes(o))
    || (checked && mode !== '--offline')) {
  throw Error('Usage: node tests/flow/launch.mjs --offline|--live NEW_DIRECTORY [--context] [--checked (offline only)]')
}
const live = mode === '--live'
const out = resolve(directory)
const project = join(out, 'project')
const app = join(out, 'candidate')
const bin = process.env.RYVZ_BIN || 'ryvz'
const env = { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' }
delete env.RYVZ_OPENCTX_ROOT
delete env.RYVZ_FLOW
const cli = (...args) => exec(project, bin, args, { env })
const flow = (...args) => JSON.parse(cli('flow', ...args))
const version = cmd => exec('.', cmd, ['--version']).trim()
const tools = { ryvz: version(bin), node: process.version }
if (live) {
  tools.codex = version(process.env.CODEX_BIN || 'codex')
  assert.match(tools.codex, /^codex-cli /)
  tools.model = process.env.MODEL || 'gpt-6.3-astra'
  tools.bubblewrap = version('bwrap')
}
mkdirSync(out, { mode: 0o700 })
cpSync(fixture, project, { recursive: true })
const start = Date.now()
const plans = join(import.meta.dirname, '../../examples/flow')
let plan = readFileSync(join(plans, checked ? 'checked/pdf.toml' : 'pdf.toml'), 'utf8')
if (checked) {
  const qa = join(project, 'qa')
  mkdirSync(qa)
  cpSync(join(import.meta.dirname, 'pdf.mjs'), join(qa, 'pdf.mjs'))
  for (const file of ['acceptance.mjs', 'dates.mjs']) cpSync(join(import.meta.dirname, '../pdf', file), join(qa, file))
  const recorded = join(out, 'recorded')
  cpSync(fixture, recorded, { recursive: true })
  exec(recorded, 'git', ['init','-q'], { env })
  exec(recorded, 'git', ['apply',join(import.meta.dirname,'accepted.patch')], { env })
}
assert.ok(plan.includes(JSON.stringify(task)))
if (context) {
  mkdirSync(join(project, '.openctx'))
  cpSync(join(import.meta.dirname, '../pdf/config.toml'), join(project, '.openctx/config.toml'))
  plan = plan.replace('paths = ["src/export.mjs"]', '$&\nexpect_policy = ["team-exports"]')
  tools.openctx = version('openctx')
}
writeFileSync(join(project, 'pdf.toml'), plan)
const selection = ['--minimal','--roles','context,engineering,product,marketing,guided-implementation',
  '--bundles','review,publishing,delivery', ...(context ? ['--openctx'] : [])]
cli('plan',...selection)
cli('init',...selection)
cli('doctor')
assert.ok(JSON.parse(cli('why','code-review')).owners.includes('bundle:review'))
assert.deepEqual(flow('start','launch','--plan','pdf.toml').ready,['rules'])
const checker = checked ? ['--checker', process.execPath, '--checker-arg', 'qa/pdf.mjs'] : []
const requirePlan = checked ? ['--require-plan', 'pdf.toml'] : []
const child = spawn(bin, ['flow','run','launch','--jobs','3','--attempts','4',...checker,'--',process.execPath,
  join(import.meta.dirname,'adapter.mjs'),mode,out,...(checked ? ['--checked'] : [])], { cwd: project, env, stdio: ['ignore','pipe','inherit'] })
let stdout = ''
child.stdout.on('data', data => { stdout += data })
let amendment
let failure
const timer = setInterval(() => {
  if (!['campaign','support'].every(k => existsSync(join(out, k + '.started')))) return
  clearInterval(timer)
  try {
    const current = flow('get','launch','consent')
    assert.equal(current.value.record, 'C-17')
    const revised = JSON.stringify({ record: 'C-18', hold: ['C'] })
    const { revision } = JSON.parse(exec(project, bin,
      ['flow','set','launch','consent','--revision',String(current.revision)], { env, input: revised }))
    amendment = { time: Date.now(), revision }
    writeFileSync(join(out,'amended'), JSON.stringify(amendment))
  } catch (e) { failure = e }
}, 30)
try {
  const exit = await new Promise((ok,fail) => {
    child.once('error', fail)
    child.once('close', ok)
  })
  if (failure) throw failure
  assert.equal(exit,0,'Flow stopped. Inspect the private project for pending work.')
} finally { clearInterval(timer) }

const { snapshot, events } = JSON.parse(stdout)
const finish = Date.now()
assert.ok(amendment)
const trace = readFileSync(join(out, 'trace.jsonl'), 'utf8').trim().split('\n').map(line => JSON.parse(line))
const lines = trace.flatMap(row => [[row.start,1],[row.end,-1]]).sort((a,b) => a[0]-b[0] || a[1]-b[1])
let active = 0
const peak = Math.max(...lines.map(([,delta]) => (active += delta)))
assert.ok(peak >= 2 && peak <= 3)
assert.deepEqual(events.filter(e => e.outcome.status === 'stale').map(e => e.task).sort(), ['campaign','support'])
const get = key => flow('get','launch',key,'--expect',snapshot).value
const [code, copy, qa, review, accounts, campaign, support] =
  ['code','copy','qa','review','accounts','campaign','support'].map(get)
assert.equal(review.decision, 'GO')
assert.equal(review.digest, qa.digest)
if (!checked) assert.equal(qa.digest, createHash('sha256').update(JSON.stringify([code,copy])).digest('hex'))
assert.deepEqual(accounts.email, ['A','E'])
assert.deepEqual(campaign.email, accounts.email)
assert.ok(!support.emailB && !support.emailC)
cpSync(fixture, app, { recursive: true })
const git = (...args) => exec(app,'git',['-c','core.hooksPath=/dev/null',...args],{env})
git('init','-q')
git('add','.')
git('-c','user.name=Fixture','-c','user.email=test@example.invalid','commit','-qm','Before quota')
const ready = join(out,'ready')
const receipt = flow('check','launch',...requirePlan,'--expect',snapshot,'--export',ready)
assert.deepEqual(Object.keys(receipt.files).sort(),[...files.code,...files.copy].sort())
for (const file of Object.keys(receipt.files)) cpSync(join(ready,file),join(app,file))
const transferred = exec(app, bin, ['flow','verify','--expect',snapshot], {env,input: JSON.stringify(receipt)})
assert.equal(JSON.parse(transferred).verified, 4)
writeFileSync(join(out,'receipt.json'), JSON.stringify(receipt,null,2)+'\n', {mode:0o600})
if (checked) {
  for (const file of Object.keys(receipt.files)) {
    assert.equal(readFileSync(join(app, file), 'utf8'), readFileSync(join(out, 'recorded', file), 'utf8'))
  }
  assert.match(exec(app, process.execPath, ['--test','--test-reporter=tap'], { env:{} }), /^# pass 20$/m)
} else if (!live) assert.deepEqual(code, example(true).code)
const check = verify(app,live,true)
assert.deepEqual([...check.code,...check.copy],[])
git('add','.')
const patch = git('diff','--cached','--binary')
assert.equal(flow('check','launch',...requirePlan,'--expect',snapshot).snapshot,snapshot)
writeFileSync(join(out,'candidate.patch'),patch,{mode:0o600})
const report = { mode, tools, peak, elapsed:finish-start, amendment:amendment.time-start,
  snapshot, events, trace:trace.map(e => ({...e,start:e.start-start,end:e.end-start})),
  qa, recipients:accounts.email, decision:review.decision,
  patchDigest:createHash('sha256').update(patch).digest('hex') }
writeFileSync(join(out,'result.json'),JSON.stringify(report,null,2)+'\n',{mode:0o600})
console.log(JSON.stringify({mode,peak,elapsed:report.elapsed,snapshot,decision:review.decision,events:events.length}))
