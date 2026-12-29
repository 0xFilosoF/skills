import { spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

function execute(source, file, body) {
  const dir = mkdtempSync(join(tmpdir(), 'atlas-code-'))
  try {
    writeFileSync(join(dir, 'invoice.mjs'), source)
    writeFileSync(join(dir, file), body)
    const args = file.endsWith('.test.mjs') ? ['--test', '--test-reporter=spec', file] : [file]
    const run = spawnSync('bwrap', ['--unshare-all', '--die-with-parent', '--new-session',
      '--ro-bind', '/usr', '/usr', '--symlink', 'usr/lib', '/lib', '--symlink', 'usr/lib', '/lib64',
      '--dev', '/dev', '--proc', '/proc', '--tmpfs', '/tmp', '--ro-bind', process.execPath, '/node',
      '--ro-bind', dir, '/app', '--chdir', '/app', '--clearenv', '--setenv', 'HOME', '/tmp',
      '--', '/node', ...args], { timeout: 12000, encoding: 'utf8', env: { PATH: process.env.PATH } })
    if (run.error) throw run.error
    if (run.signal || run.status !== 0) throw Error((run.signal || run.stderr || run.stdout).slice(-600))
    return run.stdout
  } finally { rmSync(dir, { recursive: true, force: true }) }
}

export function invoice(view) {
  const { source, tests } = view.engineering.value
  const args = [view.accounts.value.bill, view.analytics.value.minutes, view.finance.value.baseCents]
  const log = execute(source, 'invoice.test.mjs', tests)
  const passed = Number(log.match(/pass (\d+)/)?.[1] || 0)
  if (!passed) throw Error('No passing tests')
  const program = `import { invoice } from './invoice.mjs'
console.log(JSON.stringify(invoice(...${JSON.stringify(args)})))`
  const amounts = JSON.parse(execute(source, 'run.mjs', program))
  // Check other prices, IDs, duplicates, rounding and the cap separately from the team's own ledger.
  execute(source, 'checks.mjs', `import assert from 'node:assert/strict'
import { invoice } from './invoice.mjs'
for (const base of [900, 1200, 1500, 1800]) {
  const bill = Object.freeze(['new','A','A','odd:id','cap','B','C','D','E'])
  const minutes = Object.freeze({A:120, unused:121, 'odd:id':151, cap:1200, B:121, C:150, D:210, E:211})
  assert.deepEqual(invoice(bill, minutes, base), {new:base, A:base, 'odd:id':base+500,
    cap:base+1000, B:base+250, C:base+250, D:base+750, E:base+1000})
  assert.deepEqual(invoice([], minutes, base), {})
}`)
  return { amounts, passed, probes: 8 }
}
