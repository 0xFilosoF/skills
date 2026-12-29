// Real CLI processes, reviewed patches and disposable projects. No model access.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { exec, temp } from '../pdf/fixture.mjs'

const cli = process.env.RYVZ_BIN || 'ryvz'
const node = process.execPath
const json = (cwd,...args) => JSON.parse(exec(cwd,cli,['flow',...args]))
const run = (cwd, script,...args) => json(cwd,'run','demo',...args,'--',node,'-e',script)
const read = file => JSON.parse(readFileSync(file, 'utf8'))
const input = "const p=JSON.parse(require('node:fs').readFileSync(0,'utf8'));"
const echo = input + 'console.log(JSON.stringify({value:p.task}))'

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
