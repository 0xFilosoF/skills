// Trusted project adapter for the PDF fixture. Scheduling and currency checks belong to ryvz.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { appendFileSync, cpSync, existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
import { isDeepStrictEqual } from 'node:util'
import { example, files, fixture, temp, verify } from '../pdf/fixture.mjs'
import { ask } from './model.mjs'

const [mode, dir, variant] = process.argv.slice(2)
assert.ok(['--offline','--live'].includes(mode) && dir)
const checked = variant === '--checked'
assert.ok(!checked || mode === '--offline')
const recordedFile = name => readFileSync(join(dir,'recorded',name),'utf8')
const live = mode === '--live'
const packet = JSON.parse(readFileSync(0, 'utf8'))
const { task, inputs, feedback, skills, role, bundles } = packet
const values = Object.fromEntries(Object.entries(inputs).map(([k, row]) => [k, row.value]))
const consent = values.consent?.record || values.accounts?.record
const trace = { task, role, bundles, skills: Object.keys(skills), consent, returnedBy: feedback?.from, start: Date.now() }
const stale = ['campaign','support'].includes(task) && consent === 'C-17'
if (stale) writeFileSync(join(dir, task + '.started'), '')
const digest = () => createHash('sha256').update(JSON.stringify([values.code, values.copy])).digest('hex')

function acceptance() {
  const checks = temp(root => {
    cpSync(fixture, root, { recursive: true })
    const { code, copy } = values
    // Only the two reviewed examples may use the unsandboxed offline check.
    if (!live && !isDeepStrictEqual(code, example().code)) assert.deepEqual(code, example(true).code)
    const content = [code.source, code.tests, copy.help, copy.announcement]
    for (const [i, file] of [...files.code, ...files.copy].entries()) writeFileSync(join(root, file), content[i])
    return verify(root, live, true)
  })
  trace.failed = checks.failedCases
  const fixes = {}
  for (const owner of ['code','copy']) {
    if (checks[owner].length) fixes[owner] = checks[owner].join('\n')
  }
  return Object.keys(fixes).length ? { return: fixes }
    : { value: { digest: digest(), independentChecks: 13, words: checks.words } }
}

// Offline mode uses the earlier reviewed patch and its actual repair. No model or untrusted code.
function recorded() {
  switch (task) {
    case 'rules': return { source: 'docs/product/exports.md', rules: packet.documents['docs/product/exports.md'], blocked: '' }
    case 'code':
      if (feedback) {
        assert.match(feedback.message, /ISO old/)
        assert.ok(packet.previous.source)
        if (checked) return { source: recordedFile(files.code[0]), tests: recordedFile(files.code[1]) }
      }
      return example(!!feedback).code
    case 'copy': return checked ? { help: recordedFile(files.copy[0]), announcement: recordedFile(files.copy[1]) } : example().copy
    case 'accounts': return { record: consent, affected: ['A','B','C','E'],
      email: ['A','C','E'].filter(k => !values.consent.hold.includes(k)) }
    case 'campaign': return { email: values.accounts.email }
    case 'support': return { emailB: false, emailC: values.accounts.email.includes('C') }
    case 'review': return { blockers: {}, quotes: {}, evidence: 'Offline reconciliation only' }
    default: throw Error('Unknown task ' + task)
  }
}

function review(result) {
  if (checked) assert.ok(Object.values(values.qa.cases).every(status => status === 'pass'))
  else assert.equal(values.qa.digest, digest())
  const fixes = Object.fromEntries(Object.entries(result.blockers).filter(([, text]) => text.trim()))
  if (values.accounts.record !== values.consent.record ||
      !isDeepStrictEqual(values.accounts.affected, ['A','B','C','E']) || !isDeepStrictEqual(values.accounts.email, ['A','E'])) {
    fixes.accounts = 'Reconcile eligibility, time zones, opt-outs and the revised contact hold.'
  }
  if (!isDeepStrictEqual(values.campaign.email, values.accounts.email)) fixes.campaign = 'Match the current recipient list.'
  if (values.support.emailB || values.support.emailC) fixes.support = 'Honor the opt-out and contact hold.'
  for (const [key, quote] of Object.entries(result.quotes)) {
    if (!quote.trim() || !values.copy.announcement.includes(quote)) {
      fixes.copy = [fixes.copy, 'Verify announcement condition ' + key].filter(Boolean).join('\n')
    }
  }
  if (live && !Object.keys(fixes).length) {
    const { sourceQuote, testQuote, ...findings } = result.evidence
    const cites = (file, quote) => quote.trim().length >= 12 &&
      file.split('\n').some(line => line.trim() === quote.trim())
    assert.ok(cites(values.code.source, sourceQuote), 'Unverified source reference')
    assert.ok(cites(values.code.tests, testQuote), 'Unverified test reference')
    assert.ok(Object.values(findings).every(text => text.trim()), 'Incomplete review')
  }
  return Object.keys(fixes).length ? { return: fixes }
    : { value: { decision: 'GO', digest: values.qa.digest, evidence: result.evidence, quotes: result.quotes } }
}

function answer() {
  if (task === 'qa') return acceptance()
  const value = live ? ask(packet, trace) : recorded()
  if (task === 'rules' && (value.blocked.trim() || value.source !== 'docs/product/exports.md')) {
    throw Error('Resolve the product decision before continuing')
  }
  return task === 'review' ? review(value) : { value }
}

const reply = answer()
if (stale) {
  // Ensure that both clients saw C-17 before the external amendment, even in the fast replay.
  const limit = Date.now() + (live ? 480000 : 15000)
  while (!existsSync(join(dir, 'amended'))) {
    if (Date.now() >= limit) throw Error('No external consent amendment')
    await delay(25)
  }
  trace.oldContact = reply.value.emailC ?? reply.value.email.includes('C')
}
trace.end = Date.now()
appendFileSync(join(dir, 'trace.jsonl'), JSON.stringify(trace) + '\n', { mode: 0o600 })
console.log(JSON.stringify(reply))
