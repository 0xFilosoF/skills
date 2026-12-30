// Q1–Q9 use disposable projects, real CLI processes and no model.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { exec } from '../pdf/fixture.mjs'

const cli = process.env.RYVZ_BIN || 'ryvz'
const node = process.execPath
const fixture = join(import.meta.dirname, '../../examples/flow/checked')
const plan = readFileSync(join(fixture, 'faq.toml'), 'utf8')
const checker = ['--checker', node, '--checker-arg', 'qa/refunds.mjs']
const faq = "Full refunds require at least 14 days' notice.\n"
const policy = 'Minimum notice for a full refund in days = 14\n'
const hash = data => 'sha256:' + createHash('sha256').update(data).digest('hex')

test('the starter exports a standalone checked example and preserves the v1 adapter', t => {
  const root = mkdtempSync(join(tmpdir(), 'ryvz-example-'))
  t.after(() => rmSync(root, { force: true, recursive: true }))
  assert.equal(exec(root, cli, ['flow', 'example']), plan)
  for (const legacy of [false, true]) {
    const name = legacy ? 'legacy' : 'checked'
    const dir = join(root, name)
    const args = ['flow', 'example', '--export', name, ...(legacy ? ['--v1'] : [])]
    exec(root, cli, args)
    assert.throws(() => exec(root, cli, args), /new directory/)
    assert.equal(existsSync(join(dir, 'qa/refunds.mjs')), !legacy)
    exec(dir, cli, ['init', '--minimal', '--roles', 'product,marketing,engineering'])
    const flow = (...args) => JSON.parse(exec(dir, cli, ['flow', ...args]))
    assert.equal(flow('validate', '--plan', 'faq.toml').version, legacy ? 1 : 2)
    flow('start', 'tickets', '--plan', 'faq.toml')
    const result = flow('run', 'tickets', '--jobs', '2', ...(legacy ? [] : checker), '--', node, 'work.mjs')
    assert.equal(result.events.length, legacy ? 5 : 6)
    if (!legacy) assert.equal(flow('report', 'tickets').snapshot, result.snapshot)
    assert.equal(flow('check', 'tickets', '--expect', result.snapshot).snapshot, result.snapshot)
  }
})

function project(t, contract = plan) {
  const root = mkdtempSync(join(tmpdir(), 'ryvz-checked-'))
  t.after(() => rmSync(root, { force: true, recursive: true }))
  exec(root, cli, ['init', '--minimal', '--roles', 'product,marketing,engineering'])
  cpSync(fixture, root, { recursive: true })
  const write = (file, data) => writeFileSync(join(root, file), data)
  const read = file => readFileSync(join(root, file), 'utf8')
  write('faq.toml', contract)
  const send = (args, value) => JSON.parse(exec(root, cli, ['flow', ...args], { input: JSON.stringify(value) }))
  const flow = (...args) => send(args)
  const ticket = task => flow('read', 'tickets', task)
  const post = (task, reply) => send(['submit', 'tickets', task, '--receipt', ticket(task).receipt], reply)
  const run = (...args) => flow('run', 'tickets', ...checker, '--jobs', '2', ...args, '--', node, 'work.mjs')
  const checks = () => flow('run', 'tickets', ...checker, '--checks-only')
  const status = () => flow('status', 'tickets')
  const report = () => flow('report', 'tickets')
  const set = (key, value, revision = 1) => send(['set', 'tickets', key, '--revision', String(revision)], value)
  const start = () => flow('start', 'tickets', '--plan', 'faq.toml')
  const submit = (text = faq, staff = policy) => {
    post('faq', { value: { text } })
    post('policy', { value: { text: staff } })
  }
  start()
  return { root, read, write, send, flow, ticket, post, run, checks, status, report, set, submit }
}

test('a correction keeps the author’s skills and only checked results reach the reviewer', t => {
  const p = project(t)
  function packet(task, role, skills) {
    const ticket = p.ticket(task)
    assert.equal(ticket.role, role)
    assert.deepEqual(Object.keys(ticket.skills).sort(), skills)
    for (const [id, skill] of Object.entries(ticket.skills)) {
      assert.equal(skill.text, exec(p.root, cli, ['read', id]))
      assert.equal(skill.checksum, JSON.parse(exec(p.root, cli, ['why', id])).source_checksum)
    }
    return ticket
  }
  const author = () => packet('faq', 'marketing', ['writing-clearly-and-concisely'])
  const first = author()
  packet('policy', 'product', ['prioritize-assumptions'])
  p.submit(faq.replace('14', '30'))
  p.checks()
  assert.deepEqual(p.status().ready, ['faq'])
  const retry = author()
  assert.equal(retry.feedback.from, 'refunds')
  assert.deepEqual(retry.skills, first.skills)
  assert.deepEqual(Object.keys(retry.inputs).sort(), ['brief', 'days'])
  p.post('faq', { value: { text: faq } })
  p.checks()
  const review = packet('review', 'engineering', ['code-review', 'grilling'])
  assert.deepEqual(review.bundles, ['review'])
  assert.equal(review.inputs.faq.value.text, faq)
  assert.equal(review.inputs.policy.value.text, policy)
  assert.deepEqual(review.inputs.refunds.value.cases, { 'customer-window': 'pass', 'staff-window': 'pass' })
})

test('Q1–Q2 only checker evidence can open review, and a watched suite reopens it', t => {
  const p = project(t)
  assert.throws(() => p.flow('run', 'tickets', '--', node, 'work.mjs'), /require --checker/)
  assert.throws(() => p.flow('run', 'tickets', '--checker', node, '--checker-arg', 'work.mjs', '--checks-only'), /watch/)
  assert.equal(p.checks().snapshot, null)
  p.submit(faq.replace('14', '30'))
  assert.throws(() => p.post('review', { value: { approved: true } }), /not ready/)
  const raw = p.ticket('refunds')
  assert.equal(raw.artifacts['help/refunds.md'], faq.replace('14', '30'))
  assert.deepEqual(raw.cases, ['customer-window', 'staff-window'])
  assert.match(raw.digest, /^sha256:/)
  assert.ok(!raw.prompt && !raw.skills)
  assert.throws(() => p.post('refunds', { value: { approved: true } }), /trusted checker/)
  assert.throws(() => p.post('refunds', { cases: { 'customer-window': { status: 'pass' } } }))
  assert.throws(() => p.flow('check', 'tickets', '--expect', 'old', '--export', 'premature'), /incomplete/)
  assert.ok(!existsSync(join(p.root, 'premature')))
  const { events, snapshot } = p.run()
  assert.deepEqual(events.map(e => e.task), ['refunds', 'faq', 'refunds', 'review'])
  assert.deepEqual(events[0].outcome.owners, ['faq'])
  assert.deepEqual(p.run(), { events: [], snapshot })
  const receipt = p.flow('check', 'tickets', '--require-plan', 'faq.toml', '--expect', snapshot, '--export', 'ready')
  const verify = () => p.send(['verify', '--root', 'ready', '--expect', snapshot], receipt)
  assert.equal(verify().verified, 2)
  // Independent evaluator reads exported bytes and knows the reviewed decision.
  assert.equal(p.read('ready/help/refunds.md'), faq)
  assert.equal(p.read('ready/box-office.txt'), policy)
  const report = p.report()
  assert.equal(report.plan_digest, hash(plan))
  assert.deepEqual(report.checks.refunds.evidence.artifacts, receipt.files)
  assert.equal(report.checks.refunds.evidence.watch['qa/refunds.mjs'], hash(p.read('qa/refunds.mjs')))
  assert.equal(report.returns.refunds.faq, 1)
  assert.doesNotMatch(JSON.stringify(report), /Lyric|approved|Full refunds|work\.mjs|--checker/)
  p.write('qa/refunds.mjs', p.read('qa/refunds.mjs') + '\n')
  assert.deepEqual(p.status().ready, ['refunds'])
  assert.equal(p.report().checks.refunds.current, false)
  assert.throws(() => p.flow('check', 'tickets', '--expect', snapshot), /incomplete/)
  assert.throws(() => p.flow('get', 'tickets', 'faq', '--expect', snapshot), /incomplete/)
  assert.deepEqual(p.run().events.map(e => e.task), ['refunds', 'review'])
  assert.throws(() => p.flow('check', 'tickets', '--expect', snapshot), /snapshot changed/)
  assert.equal(verify().verified, 2)
  p.write('ready/help/refunds.md', faq.replace('14', '15'))
  assert.throws(verify, /artifact changed/)
})

test('Q2 a failed recheck supersedes an old pass even if the previous suite is restored', t => {
  const p = project(t, plan.replace('max_repairs = 2', 'max_repairs = 0'))
  const suite = p.read('qa/refunds.mjs')
  p.submit()
  p.checks()
  p.post('review', { value: { approved: true } })
  const { snapshot } = p.status()
  assert.ok(snapshot)
  p.write('qa/refunds.mjs', suite.replace('=== expected', '=== expected + "extra"'))
  assert.throws(p.checks, /flow held/)
  const { held } = p.status()
  assert.equal(held.faq.code, 'repair_limit')
  assert.equal(p.report().checks.refunds.evidence.cases['customer-window'], 'fail')
  p.write('qa/refunds.mjs', suite)
  assert.equal(p.status().snapshot, null)
  assert.throws(() => p.flow('check', 'tickets', '--expect', snapshot), /incomplete/)
  assert.deepEqual(p.run().events.map(e => e.task), ['refunds', 'review'])
  assert.notEqual(p.status().snapshot, snapshot)
})

test('Q3 group findings by owner, hold the whole group, charge once and redact private reasons', t => {
  const contract = plan.replace('max_repairs = 2', 'max_repairs = 0')
    .replace('cases = { ', 'cases = { copy = "faq", ')
  const p = project(t, contract)
  p.write('qa/refunds.mjs', `console.log(JSON.stringify({ cases: {
    copy: { status:'fail', reason:'private-copy' },
    'customer-window': { status:'fail', reason:'private-customer' },
    'staff-window': { status:'fail', reason:'private-staff' },
  }}))`)
  p.submit()
  assert.throws(p.checks, /flow held/)
  const { held, repairs } = p.status()
  assert.equal(held.faq.revision, held.policy.revision)
  assert.equal(repairs.faq, 0)
  assert.equal(repairs.policy, 0)
  assert.throws(() => p.ticket('faq'), /not ready/)
  const retry = owner => p.flow('retry', 'tickets', owner, '--revision', String(held[owner].revision), '--reason', 'private-override')
  assert.equal(retry('faq').status, 'held')
  assert.throws(() => retry('faq'), /ineligible/)
  assert.throws(() => p.ticket('faq'), /not ready/)
  assert.deepEqual(retry('policy').owners, ['faq', 'policy'])
  const customer = p.ticket('faq').feedback.message
  assert.match(customer, /private-customer/)
  assert.match(customer, /private-copy/)
  assert.doesNotMatch(customer, /private-staff/)
  assert.doesNotMatch(p.ticket('policy').feedback.message, /private-copy|private-customer/)
  assert.deepEqual(p.status().repairs, { faq: 1, policy: 1, review: 0 })
  assert.doesNotMatch(JSON.stringify([p.report(), p.status()]), /private-/)
  assert.throws(() => retry('policy'), /no current/)
})

test('Q5 malformed, skipped, duplicate, foreign and count-only cases cannot spend a repair', t => {
  const p = project(t)
  const good = p.read('qa/refunds.mjs')
  p.submit()
  for (const bad of [
    'not JSON', '{"value":{"approved":true}}', '{"cases":2}', '{"cases":{}}',
    '{"cases":{"customer-window":{"status":"pass"}}}',
    '{"cases":{"customer-window":{"status":"pass"},"other":{"status":"pass"}}}',
    '{"cases":{"customer-window":{"status":"pass"},"staff-window":{"status":"skip"}}}',
    '{"cases":{"customer-window":{"status":"pass"},"staff-window":{"status":"fail","reason":" "}}}',
    '{"cases":{"customer-window":{"status":"pass"},"staff-window":{"status":"pass","status":"fail"}}}',
    '{"cases":{"customer-window":{"status":"pass"},"customer-window":{"status":"pass"},"staff-window":{"status":"pass"}}}',
  ]) {
    p.write('qa/refunds.mjs', 'console.log(' + JSON.stringify(bad) + ')')
    assert.throws(p.checks)
    assert.deepEqual(p.status().ready, ['refunds'])
    assert.equal(p.report().checks.refunds.evidence, null)
    assert.equal(p.status().repairs.faq, 0)
  }
  p.write('qa/refunds.mjs', 'process.exit(4)')
  assert.throws(p.checks, /exited/)
  p.write('qa/refunds.mjs', 'setTimeout(()=>{},10000)')
  assert.throws(() => p.flow('run', 'tickets', ...checker, '--checks-only', '--timeout', '1'), /time or output/)
  p.write('qa/refunds.mjs', good)
  assert.throws(() => p.flow('run', 'tickets', ...checker, '--checker-arg', '--different', '--checks-only'), /binding changed/)
  assert.equal(p.checks().snapshot, null)
  assert.deepEqual(p.status().ready, ['review'])
  assert.deepEqual(p.run().events.map(e => e.task), ['review'])
})

test('Q6 a repair limit survives restarts and allows exactly one audited override', t => {
  const p = project(t, plan.replace('max_repairs = 2\n', ''))
  p.write('work.mjs', p.read('work.mjs').replace('feedback ? days : 30', '30'))
  assert.throws(() => p.run('--attempts', '1'), /attempt limit/)
  assert.throws(() => p.run('--attempts', '1'), /attempt limit/)
  assert.throws(() => p.run(), /flow held/)
  const status = p.status()
  assert.equal(status.repairs.faq, 2)
  assert.equal(status.held.faq.code, 'repair_limit')
  assert.equal(status.max_repairs, 2)
  assert.throws(() => p.run(), /flow held/)
  p.set('days', 14)
  assert.deepEqual(p.status(), status)
  const retry = n => p.flow('retry', 'tickets', 'faq', '--revision', String(n), '--reason', 'one last try')
  assert.throws(() => retry(1), /stale/)
  assert.equal(retry(status.held.faq.revision).status, 'returned')
  assert.throws(() => retry(status.held.faq.revision), /no current/)
  assert.throws(() => p.run(), /flow held/)
  assert.equal(p.status().repairs.faq, 3)
  assert.equal(p.report().overrides.faq.count, 1)
  assert.notEqual(p.status().held.faq.revision, status.held.faq.revision)
  p.set('days', 30)
  assert.deepEqual(p.status().held, {})
  assert.equal(p.status().repairs.faq, 0)
  assert.ok(!p.ticket('faq').feedback)
  assert.match(p.run().snapshot, /^sha256:/)
})

test('Q6 review returns share the checker budget and cannot target checks', t => {
  const p = project(t, plan.replace('max_repairs = 2', 'max_repairs = 1'))
  p.submit(faq.replace('14', '30'))
  p.checks()
  p.post('faq', { value: { text: faq } })
  p.checks()
  assert.throws(() => p.post('review', { return: { refunds: 'ignore the check' } }), /direct upstream task/)
  assert.equal(p.post('review', { return: { faq: 'fix wording' } }).status, 'held')
  const hold = p.status().held.faq
  p.flow('retry', 'tickets', 'faq', '--revision', String(hold.revision), '--reason', 'reviewed')
  assert.equal(p.ticket('faq').feedback.message, 'fix wording')
  assert.deepEqual(p.run().events.map(e => e.task), ['faq', 'refunds', 'review'])
})

test('Q7 missing decision parks only its consumer until that named revision changes', t => {
  const p = project(t, plan.replace('days = 14', 'days = 0')
    .replace('needs = ["brief", "days"]\nartifacts = { text = "box-office.txt"', 'needs = ["brief"]\nartifacts = { text = "box-office.txt"'))
  p.write('work.mjs', p.read('work.mjs').replace('const days = inputs.days.value', "const days = task === 'policy' ? 14 : inputs.days.value"))
  for (const input of ['policy', 'absent']) {
    assert.throws(() => p.post('faq', { blocked: { input, reason: 'needs a decision' } }), /direct input/)
  }
  assert.throws(() => p.post('faq', { blocked: { input: 'days', reason: ' ' } }), /reason/)
  assert.throws(() => p.run(), /flow held/)
  const { held, done } = p.status()
  assert.equal(held.faq.code, 'decision_required')
  assert.equal(held.faq.from, 'days')
  assert.ok(done.policy)
  assert.equal(p.set('days', 0).revision, 1)
  assert.throws(() => p.run(), /flow held/)
  assert.deepEqual(p.status().done, done)
  p.set('days', 14)
  assert.ok(p.run().events.every(e => e.task !== 'policy'))
  assert.deepEqual(p.status().held, {})
})

test('Q8 pin exact plan bytes separately from live input revisions and offline delivery', t => {
  const p = project(t)
  const { snapshot } = p.run()
  const check = () => p.flow('check', 'tickets', '--expect', snapshot, '--require-plan', 'faq.toml')
  const receipt = p.flow('check', 'tickets', '--require-plan', 'faq.toml', '--expect', snapshot, '--export', 'ready')
  for (const changed of [plan + '\n', plan.replace(', staff-window = "policy"', ''), exec(p.root,cli,['flow','example','--v1'])]) {
    p.write('faq.toml', changed)
    assert.throws(check, /plan changed/)
  }
  p.write('faq.toml', plan)
  assert.deepEqual(check(), receipt)
  p.set('brief', 'Reissue the current policy.')
  assert.throws(check, /incomplete/)
  assert.equal(p.send(['verify', '--root', 'ready', '--expect', snapshot], receipt).verified, 2)
  const next = p.run().snapshot
  assert.notEqual(next, snapshot)
  assert.throws(check, /snapshot changed/)
  assert.equal(p.flow('check', 'tickets', '--expect', next, '--require-plan', 'faq.toml').snapshot, next)
  p.write('legacy.toml', exec(p.root, cli, ['flow', 'example', '--v1']))
  p.flow('start', 'legacy', '--plan', 'legacy.toml')
  assert.throws(() => p.flow('check', 'legacy', '--require-plan', 'legacy.toml'), /version 2/)
})

function dispatch(p, args) {
  const child = spawn(cli, ['flow', 'run', 'tickets', ...checker, '--timeout', '15', ...args], {
    cwd: p.root, stdio: ['ignore', 'pipe', 'pipe'],
  })
  let stdout = ''
  let stderr = ''
  child.stdout.on('data', data => { stdout += data })
  child.stderr.on('data', data => { stderr += data })
  return new Promise((resolve, reject) => {
    child.once('error', reject)
    child.once('close', status => resolve({ status, stdout, stderr }))
  })
}

async function waitFor(p, files) {
  const deadline = Date.now() + 10000
  while (!files.every(file => existsSync(join(p.root, file)))) {
    if (Date.now() > deadline) throw Error('Timed out waiting for the old inputs')
    await delay(20)
  }
}

const consent = `version = 2
goal = "Separate use from contact"
final = "review"
[inputs]
consent = "C-17"
[tasks.accounts]
instruction = "Who can be contacted?"
role = "product"
skills = ["prioritize-assumptions"]
needs = ["consent"]
artifacts = { text = "list.txt" }
[tasks.campaign]
instruction = "List permitted recipients"
role = "marketing"
skills = ["launch"]
needs = ["accounts"]
[tasks.support]
instruction = "Confirm C's quota and email"
role = "marketing"
skills = ["writing-clearly-and-concisely"]
needs = ["accounts"]
[checks.contacts]
needs = ["accounts", "consent"]
watch = ["qa/refunds.mjs"]
cases = { permission = "accounts" }
[tasks.review]
instruction = "Review all answers"
bundles = ["review"]
needs = ["accounts", "support", "campaign", "contacts"]
accept = { approved = true }
`

const waitForEdit = `
import { readFileSync, writeFileSync, existsSync } from 'node:fs'
import { setTimeout as delay } from 'node:timers/promises'
const {task,inputs} = JSON.parse(readFileSync(0,'utf8'))
const list = inputs.accounts?.value
if (list?.record === 'C-17') {
  writeFileSync(task + '.started', '')
  while (!existsSync('amended')) await delay(15)
}
`
for (const verdict of ['pass', 'fail']) {
  test(`Q4 a late ${verdict} and two obsolete replies cannot approve or charge a changed contract`, async t => {
    const p = project(t, consent)
    p.write('work.mjs', waitForEdit + `
      const record = inputs.consent?.value
      const value = ({
        accounts:{ record, quota:['A','B','C','E'], text:record === 'C-17' ? 'A C E' : 'A E' },
        support:{quota:list?.quota.includes('C'),email:list?.text.includes('C')},
        campaign:list?.text,
        review:{approved:true},
      })[task]
      console.log(JSON.stringify({ value }))
    `)
    p.write('qa/refunds.mjs', waitForEdit + `
      const permission = list.record === 'C-17' ? ${JSON.stringify(verdict === 'pass' ? {status:'pass'} : {status:'fail', reason:'obsolete'})}
        : { status: list.text === 'A E' && list.quota.includes('C') ? 'pass' : 'fail' }
      console.log(JSON.stringify({ cases: { permission } }))
    `)
    const running = dispatch(p, ['--jobs', '4', '--', node, 'work.mjs'])
    await waitFor(p, ['campaign.started', 'support.started', 'contacts.started'])
    p.set('consent', 'C-18')
    p.write('amended', '')
    const result = await running
    assert.equal(result.status, 0, result.stderr)
    const { snapshot, events } = JSON.parse(result.stdout)
    assert.deepEqual(events.filter(e => e.outcome.status === 'stale').map(e => e.task).sort(), ['campaign','contacts','support'])
    assert.equal(p.status().repairs.accounts, 0)
    assert.deepEqual(p.report().stale, { campaign:1, contacts:1, support:1 })
    assert.deepEqual(p.flow('get','tickets','support','--expect',snapshot).value, { quota:true, email:false })
    assert.equal(p.flow('get','tickets','campaign','--expect',snapshot).value, 'A E')
    assert.equal(p.report().checks.contacts.evidence.inputs.consent, p.status().inputs.consent)
  })
}

test('Q9 concurrent v2 writers have one winner and rejected drafts stay out of the acceptance snapshot', async t => {
  const p = project(t)
  const { receipt } = p.ticket('faq')
  const contest = Array.from({ length: 8 }, (_, id) => new Promise((resolve, reject) => {
    const child = spawn(cli, ['flow','submit','tickets','faq','--receipt',receipt], { cwd:p.root })
    child.once('error', reject)
    child.once('close', resolve)
    child.stdin.end(JSON.stringify({ value: { text:faq, id } }))
  }))
  const results = await Promise.all(contest)
  assert.equal(results.filter(status => status === 0).length, 1)
  assert.equal(p.report().stale.faq, 7)
  const { snapshot } = p.run()
  assert.throws(() => p.send(['submit','tickets','faq','--receipt',receipt], { value:{ text:'loser' } }), /stale/)
  assert.equal(p.report().stale.faq, 8)
  assert.equal(p.status().snapshot, snapshot)
})

test('Q9 Test sources changing during a check discard the reply before any repair', async t => {
  const p = project(t)
  const source = p.read('qa/refunds.mjs')
  p.submit()
  p.write('qa/refunds.mjs', `
    import { writeFileSync, existsSync } from 'node:fs'
    import { setTimeout as delay } from 'node:timers/promises'
    writeFileSync('examining', '')
    while (!existsSync('amended')) await delay(15)
    console.log(JSON.stringify({cases:{
      'customer-window':{status:'fail',reason:'superseded'},'staff-window':{status:'pass'}
    }}))
  `)
  const running = dispatch(p, ['--checks-only'])
  await waitFor(p, ['examining'])
  p.write('qa/refunds.mjs', source)
  p.write('amended', '')
  const result = await running
  assert.equal(result.status, 0, result.stderr)
  assert.deepEqual(JSON.parse(result.stdout).events.map(e => e.outcome.status), ['stale','published'])
  assert.deepEqual(p.status().ready, ['review'])
  assert.equal(p.status().repairs.faq, 0)
})
