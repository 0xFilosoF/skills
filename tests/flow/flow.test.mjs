// Real CLI processes, reviewed patches and disposable projects. No model access.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, existsSync, readFileSync, renameSync, symlinkSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { exec, fixture, temp, verify as testApplication } from '../pdf/fixture.mjs'

const cli = process.env.RYVZ_BIN || 'ryvz'
const node = process.execPath
const json = (cwd,...args) => JSON.parse(exec(cwd,cli,['flow',...args]))
const run = (cwd, script,...args) => json(cwd,'run','demo',...args,'--',node,'-e',script)
const read = file => JSON.parse(readFileSync(file, 'utf8'))
const input = "const p=JSON.parse(require('node:fs').readFileSync(0,'utf8'));"
const echo = input + 'console.log(JSON.stringify({value:p.task}))'

test('the last live review transfers to a clean application without a model or private flow', () => temp(root => {
  const patch = join(import.meta.dirname,'accepted.patch')
  const receipt = readFileSync(join(import.meta.dirname, 'receipt.json'),'utf8')
  const approved = 'sha256:50b885e5ffad469eace3a93c7807b6c4e261943f7f9698cf66c679f368e00ae7'
  assert.equal(createHash('sha256').update(readFileSync(patch)).digest('hex'),
    '21c4a714e53fb2699f46959962b7d7061b7ca67d72eb5f36184f514d53d7652e')
  cpSync(fixture,root,{recursive:true})
  exec(root,'git',['init','-q'])
  exec(root,'git',['apply',patch])
  const result = exec(root,cli,['flow','verify','--expect',approved],{input:receipt})
  assert.deepEqual(JSON.parse(result),{snapshot:approved,verified:4})
  assert.deepEqual(testApplication(root,false,true),{code:[],copy:[],words:31,failedCases:[]})
  assert.ok(!existsSync(join(root,'.ryvz')))
}))

test('PDF launch recomputes consent and repairs exactly the owner that failed QA', () => temp(root => {
  const out = join(root,'result')
  const launch = join(import.meta.dirname,'launch.mjs')
  exec('.',node,[launch,'--offline',out],{timeout:90000})
  const { events, peak, trace, snapshot, decision, qa } = read(join(out,'result.json'))
  assert.ok(peak >= 2)
  assert.equal(decision,'GO')
  assert.equal(qa.independentChecks,13)
  assert.deepEqual(trace.filter(e => e.task === 'qa').map(e => e.failed.length), [5,0])
  assert.deepEqual(events.filter(e => e.outcome.status === 'returned').map(e => e.outcome.owners), [['code']])
  assert.deepEqual(events.filter(e => e.attempt === 2).map(e => e.task).sort(),
    ['accounts','campaign','code','qa','support'])
  assert.deepEqual(trace.filter(e => e.oldContact).map(e => e.task).sort(),['campaign','support'])
  const project = join(out,'project')
  const draft = json(project,'get','launch','campaign','--draft')
  assert.deepEqual(draft.reply.value.email, ['A','C','E'])
  assert.deepEqual(json(project,'get','launch','campaign','--expect',snapshot).value.email, ['A','E'])
  assert.deepEqual(json(project,'run','launch','--',node,'-e','process.exit(1)').events,[])
  const app = join(out,'candidate')
  const receipt = read(join(out, 'receipt.json'))
  const verify = record => JSON.parse(exec(root, cli, ['flow','verify','--root',app,'--expect',snapshot],
    {input:JSON.stringify(record)}))
  assert.deepEqual(verify(receipt), {verified:4,snapshot})
  const name = 'announcement.txt'
  const file = join(app,name)
  const approved = readFileSync(file, 'utf8')
  writeFileSync(file,approved+' ')
  assert.throws(() => verify(receipt), /artifact changed/)
  const edited = structuredClone(receipt)
  edited.files[name] = 'sha256:'+createHash('sha256').update(approved+' ').digest('hex')
  assert.throws(() => verify(edited), /acceptance snapshot changed/)
  assert.throws(() => verify({...receipt, files:{'../outside':'untrusted'}}), /acceptance snapshot changed/)
  if (process.platform !== 'win32') {
    renameSync(file,file+'.bak')
    writeFileSync(file+'.bak',approved)
    symlinkSync(file+'.bak',file)
    assert.throws(() => verify(receipt), /symlink refused/)
  }
  const code = join(project,'src/export.mjs')
  writeFileSync(code,'changed after review')
  assert.throws(() => json(project,'check','launch','--expect',snapshot),/incomplete/)
  const state = json(project,'status','launch')
  assert.deepEqual(state.ready,['code'])
  assert.deepEqual(Object.keys(state.reopened), ['code','qa','review'])
}))

const project = dir => {
  exec(dir,cli,['init','--minimal','--roles','engineering'])
  writeFileSync(join(dir,'flow.toml'),[
    'version=1', 'goal="Verify one shared change"',
    '[tasks.author]', 'instruction="Draft it"', 'skills=["evidence-driven-engineering"]',
    '[tasks.review]', 'instruction="Review it"', 'bundles=["review"]','needs=["author"]',
  ].join('\n'))
  json(dir,'start','demo','--plan','flow.toml')
}

test('bad adapters fail closed, dispatches are bounded and completed work is reusable', () => temp(root => {
  project(root)
  for (const script of ['process.exit(4)', 'console.log("not JSON")',
    'console.log(JSON.stringify({value:1,return:{}}))',
    'console.log(JSON.stringify({value:"x".repeat(132000)}))']) {
    assert.throws(() => run(root,script))
    assert.deepEqual(json(root,'status','demo').ready,['author'])
  }
  assert.throws(() => run(root,'setTimeout(()=>{},5000)','--timeout','1'),/time or output/)
  const reject = input + 'console.log(JSON.stringify(p.task==="review"?{return:{author:"fix"}}:{value:42}))'
  assert.throws(() => run(root,reject,'--attempts','1'),/attempt limit/)
  const packet = json(root,'read','demo','author')
  assert.equal(packet.previous,42)
  assert.equal(packet.feedback.message,'fix')
  const {snapshot,events} = run(root,echo,'--jobs','2')
  assert.deepEqual(events.map(e => e.task),['author','review'])
  assert.equal(json(root,'check','demo').snapshot,snapshot)
  assert.equal(existsSync(join(root,'.ryvz/flows/.gitignore')),true)
}))

test('adapter execution holds no state lock and a competing dispatcher is refused', () => temp(root => {
  project(root)
  const script = input + [
    'const {execFileSync,spawnSync}=require("node:child_process")',
    'const bin=process.env.RYVZ_BIN||"ryvz"',
    'const status=JSON.parse(execFileSync(bin,["flow","status","demo"],{timeout:3000}))',
    'if(!status.ready.includes(p.task))throw Error("lock still held")',
    'const r=spawnSync(bin,["flow","run","demo","--",process.execPath,"-e","process.exit(0)"],{timeout:3000})',
    'if(!String(r.stderr).includes("dispatcher lock"))throw Error("second dispatcher")',
    'console.log(JSON.stringify({value:1}))',
  ].join(';')
  assert.equal(run(root,script).events.length,2)
  const git = spawnSync('git',['init','-q'],{cwd:root})
  assert.equal(git.status,0)
  assert.match(exec(root,'git',['check-ignore','.ryvz/flows/flow-demo/state.json']),/state.json/)
}))

test('a timeout terminates the adapter process group on Unix', { skip: process.platform === 'win32' }, () => temp(root => {
  project(root)
  const task = 'setTimeout(()=>require("node:fs").writeFileSync("orphan","bad"),1400)'
  const script = [
    'require("node:child_process").spawn(process.execPath, ["-e",'+JSON.stringify(task)+'],{stdio:"ignore"})',
    'require("node:fs").writeFileSync("started","1")',
    'setTimeout(()=>{},5000)',
  ].join(';')
  assert.throws(() => run(root,script,'--timeout','1'), /time or output/)
  assert.ok(existsSync(join(root,'started')))
  exec(root,node,['-e','setTimeout(()=>{},1000)'])
  assert.ok(!existsSync(join(root,'orphan')))
}))

test('a free slot can update a dependency while a stale adapter still holds its packet', () => temp(root => {
  exec(root,cli,['init','--minimal','--roles','engineering'])
  writeFileSync(join(root,'plan.toml'),[
    'version=1', 'goal="Reconcile a decision"', '[inputs]', 'quota=1',
    '[tasks.author]', 'instruction="Draft it"', 'skills=["grill-me"]','needs=["quota"]',
    '[tasks.review]', 'instruction="Review it"', 'bundles=["review"]','needs=["author"]',
  ].join('\n'))
  json(root,'start','demo','--plan','plan.toml')
  const script = input + `
    const fs = require('node:fs')
    let value
    if (p.task === 'author') {
      value = p.inputs.quota.value
      if (value === 2) fs.writeFileSync('ready','ok')
    } else {
      value = p.inputs.author.value
      if (value === 1) {
        require('node:child_process').execFileSync(process.env.RYVZ_BIN || 'ryvz',
          ['flow','set','demo','quota','--revision','1'],{input:'2',timeout:3000})
        const deadline = Date.now()+5000
        while (!fs.existsSync('ready')) {
          if (Date.now() > deadline) throw Error('writer was blocked')
          Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,20)
        }
      }
    }
    console.log(JSON.stringify({ value }))
  `
  const {events} = run(root,script,'--jobs','2')
  assert.deepEqual(events.filter(e => e.outcome.status === 'stale').map(e => e.task),['review'])
  assert.equal(json(root,'get','demo','review').value,2)
}))

test('openctx time alone preserves approval, revised evidence reopens work and drafts block it',
  { skip: !process.env.RYVZ_TEST_CONTEXT }, () => temp(root => {
    const out = join(root,'result')
    const launch = join(import.meta.dirname,'launch.mjs')
    exec('.',node,[launch,'--offline',out,'--context'],{timeout:90000})
    const project = join(out,'project')
    const {snapshot} = read(join(out,'result.json'))
    assert.equal(json(project,'check','launch','--expect',snapshot).snapshot,snapshot)
    const source = join(project,'docs/product/exports.md')
    const approved = readFileSync(source,'utf8')
    writeFileSync(source,approved.replace('50 successful','60 successful'))
    const status = json(project,'status','launch')
    assert.ok(status.reopened.code.includes('openctx'))
    writeFileSync(source,approved.replace('type: Term','type: Term\nstatus: draft'))
    assert.throws(() => json(project,'check','launch'),/openctx/)
  }))

test('a configured local flow uses the host knowledge root throughout validation and reads',
  { skip: !process.env.RYVZ_TEST_CONTEXT }, () => temp(root => {
    const project = join(root, 'project')
    const knowledge = join(root, 'reviewed')
    cpSync(fixture, project, { recursive: true })
    cpSync(join(fixture, 'docs'), join(knowledge, 'docs'), { recursive: true })
    cpSync(join(import.meta.dirname, '../pdf/config.toml'), join(knowledge, 'openctx.toml'))
    exec(project, cli, ['init', '--minimal', '--roles', 'engineering', '--openctx'])
    writeFileSync(join(project, 'plan.toml'), `version = 1
goal = "Read the reviewed terms."
[tasks.code]
role = "engineering"
skills = ["evidence-driven-engineering"]
instruction = "List boundaries."
paths = ["src/export.mjs"]
expect_policy = ["team-exports"]
`)
    const config = join(root, 'local.toml')
    const adapter = join(root, 'unused')
    writeFileSync(adapter, '#!/bin/sh\nexit 1\n', { mode: 0o700 })
    const digest = createHash('sha256').update(readFileSync(adapter)).digest('hex')
    writeFileSync(config, `schema = 1
[project]
knowledge_root = ${JSON.stringify(knowledge)}
adapter = ${JSON.stringify(adapter)}
adapter_sha256 = "sha256:${digest}"
[routes.local]
plan = "plan.toml"
`)
    const env = { ...process.env, RYVZ_OPENCTX_ROOT: join(root, 'unrelated') }
    const flow = (...args) => JSON.parse(exec(project, cli, ['flow', ...args], { env }))
    const flags = ['--plan', 'plan.toml', '--config', config, '--route', 'local']
    assert.deepEqual(flow('validate', ...flags).ready, ['code'])
    assert.deepEqual(flow('start', 'terms', ...flags).ready, ['code'])
    const task = flow('read', 'terms', 'code')
    assert.equal(task.evidence.outcome, 'ok')
    assert.ok(task.evidence.items.length)
    const policy = join(knowledge, 'docs/product/exports.md')
    writeFileSync(policy, readFileSync(policy, 'utf8').replace('type: Term', 'type: Term\nstatus: draft'))
    assert.throws(() => flow('status', 'terms'), /openctx/)
  }))

test('the starter checks an explicit verdict and exports only pinned files into a new directory', () => temp(root => {
  exec(root,cli,['init','--minimal','--roles','product,marketing,engineering'])
  const plan = exec(root,cli,['flow','example','--v1'])
  const folder = join(import.meta.dirname,'../../examples/flow')
  assert.equal(plan,readFileSync(join(folder,'faq.toml'),'utf8'))
  writeFileSync(join(root,'plan.toml'), plan)
  json(root,'start','tickets','--plan','plan.toml')
  const respond = (task, value) => {
    const {receipt} = json(root,'read','tickets',task)
    return exec(root,cli,['flow','submit','tickets',task,'--receipt',receipt],{input:JSON.stringify({value})})
  }
  assert.throws(() => respond('faq', {text: 30}),/expected text field/)
  respond('faq',{text:'Old FAQ'})
  respond('policy',{text:'Minimum notice for a full refund in days = 14\n'})
  for (const bad of [false,{approved:false},{approved:'true'},{message:'done'}]) {
    assert.throws(() => respond('review',bad),/acceptance condition/)
    assert.throws(() => json(root,'check','tickets'),/incomplete/)
  }
  const dispatch = () => json(root,'run','tickets','--jobs','2','--',node,join(folder,'faq.mjs'))
  const {events,snapshot} = dispatch()
  assert.deepEqual(events.map(e => e.task),['review','faq','review'])
  assert.deepEqual(events[0].outcome.owners,['faq'])
  const check = (...args) => json(root,'check','tickets',...args)
  assert.throws(() => check('--export','output'))
  assert.throws(() => check('--expect','incorrect','--export','output'))
  assert.ok(!existsSync(join(root,'output')))
  const receipt = check('--expect',snapshot,'--export','output')
  assert.deepEqual(Object.keys(receipt.files),['box-office.txt','help/refunds.md'])
  assert.throws(() => check('--expect',snapshot,'--export','output'),/new directory/)
  const output = join(root,'output')
  const verify = () => exec(output,cli,['flow','verify','--expect',snapshot],{input:JSON.stringify(receipt)})
  assert.equal(JSON.parse(verify()).verified,2)
  assert.match(readFileSync(join(output,'help/refunds.md'),'utf8'), /14 days/)
  exec(root,cli,['flow','set','tickets','venue','--revision','1'],{input:'"River Theatre"'})
  assert.deepEqual(json(root,'status','tickets').ready,['faq'])
  assert.throws(() => check('--expect',snapshot),/incomplete/)
  assert.ok(!dispatch().events.some(e => e.task === 'policy'))
  assert.throws(() => check('--expect',snapshot),/snapshot changed/)
  // The old package is still byte-exact. Only the controlling project knows it was superseded.
  assert.equal(JSON.parse(verify()).verified,2)
}))

test('v1 accepts the recorded 30/14 mismatch when a manual reviewer supplies the predicate', () => temp(root => {
  exec(root, cli, ['init', '--minimal', '--roles', 'product,marketing,engineering'])
  writeFileSync(join(root, 'plan.toml'), exec(root, cli, ['flow', 'example', '--v1']))
  json(root, 'start', 'legacy', '--plan', 'plan.toml')
  for (const [task, value] of Object.entries({
    faq: { text: 'Refunds require 30 days.' },
    policy: { text: 'Minimum notice for a full refund in days = 14\n' },
    review: { approved: true },
  })) {
    const { receipt } = json(root, 'read', 'legacy', task)
    exec(root, cli, ['flow', 'submit', 'legacy', task, '--receipt', receipt], { input: JSON.stringify({ value }) })
  }
  const { snapshot } = json(root, 'check', 'legacy')
  const record = json(root, 'check', 'legacy', '--expect', snapshot, '--export', 'ready')
  const result = exec(join(root, 'ready'), cli, ['flow', 'verify', '--expect', snapshot], { input: JSON.stringify(record) })
  assert.equal(JSON.parse(result).verified, 2)
  assert.match(readFileSync(join(root, 'ready/help/refunds.md'), 'utf8'), /30 days/)
}))

for (const context of [false, true]) {
  test('Q10 v2 PDF checks every named case on the recorded application' + (context ? ' with OpenCtx' : ''),
    { skip: context && !process.env.RYVZ_TEST_CONTEXT }, () => temp(root => {
      const out = join(root, 'checked')
      const args = [join(import.meta.dirname, 'launch.mjs'), '--offline', out, '--checked']
      if (context) args.push('--context')
      exec('.', node, args, { timeout: 90000 })
      const project = join(out, 'project')
      const { snapshot, events, recipients, qa } = read(join(out, 'result.json'))
      assert.deepEqual(recipients, ['A', 'E'])
      assert.deepEqual(events.filter(e => e.task === 'qa').map(e => e.outcome.status), ['returned', 'published'])
      assert.deepEqual(events.find(e => e.task === 'qa').outcome.owners, ['code'])
      assert.equal(Object.keys(qa.cases).length, 16)
      assert.ok(Object.values(qa.cases).every(status => status === 'pass'))
      const report = json(project, 'report', 'launch')
      assert.equal(report.snapshot, snapshot)
      assert.equal(report.checks.qa.cases['iso-old'], 'code')
      assert.equal(report.checks.qa.cases.announcement, 'copy')
      assert.deepEqual(report.checks.qa.evidence.artifacts, read(join(out, 'receipt.json')).files)
      const check = () => json(project,'check','launch','--require-plan','pdf.toml','--expect',snapshot)
      assert.equal(check().snapshot, snapshot)
      if (context) {
        const source = join(project, 'docs/product/exports.md')
        const approved = readFileSync(source, 'utf8')
        writeFileSync(source, approved.replace('type: Term', 'type: Term\nstatus: draft'))
        assert.throws(check, /openctx/)
        writeFileSync(source, approved)
        const config = join(project, '.openctx/config.toml')
        writeFileSync(config, readFileSync(config,'utf8').replace('team-exports', 'different-policy'))
        assert.throws(check, /openctx/)
      } else {
        writeFileSync(join(project, 'qa/pdf.mjs'), 'console.log(JSON.stringify({ value:{ independentChecks:13 } }))')
        assert.throws(() => json(project, 'run', 'launch', '--checks-only', '--checker', node, '--checker-arg', 'qa/pdf.mjs'), /JSON/)
        assert.throws(check, /incomplete/)
      }
    }))
}
