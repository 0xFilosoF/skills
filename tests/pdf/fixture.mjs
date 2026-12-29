// Each trial has its own synthetic Git repository. The host writes only the four deliverables.
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'

export const fixture = resolve(import.meta.dirname, '../../examples/pdf-team')
export const task = readFileSync(join(fixture, 'task.txt'), 'utf8').trim()
export const files = {
  code: ['src/export.mjs', 'test/quota.test.mjs'],
  copy: ['docs/help.md', 'announcement.txt'],
}

export function temp(run) {
  const root = mkdtempSync(join(tmpdir(), 'atlas-'))
  try { return run(root) } finally { rmSync(root, { force: true, recursive: true }) }
}

export function exec(cwd, cmd, args, options = {}) {
  const r = spawnSync(cmd, args, {
    cwd, encoding: 'utf8', timeout: 30000, maxBuffer: 8 * 1024 * 1024, ...options,
  })
  if (r.error) throw r.error
  if (r.status !== 0) throw new Error(`${cmd} ${args[0]} failed: ${r.signal || r.stderr.slice(-1200)}`)
  return r.stdout
}

// Native controls must work even when ryvz is absent. Check the selection against the
// five project roles in an offline test, never by calling ryvz in the control arm.
const library = resolve(fixture, '../../skills')
const omitted = ['ryvz', 'dispatching-parallel-agents', 'caveman', 'ponytail']
const procedures = new Map(readdirSync(library).flatMap(group =>
  readdirSync(join(library, group), { withFileTypes: true })
    .filter(entry => entry.name !== 'README.md' && !omitted.includes(entry.name))
    .map(entry => [entry.name, join(library, group, entry.name)])))
export const ids = [...procedures.keys()].sort()
export const roles = ['context', 'engineering', 'guided-implementation', 'marketing', 'product']

export function project(root, arm, context = false, missing = false) {
  const cwd = join(root, 'app')
  const env = { ...process.env, XDG_CONFIG_HOME: join(root, 'config') }
  // An inherited personal override would point at a different project's rules.
  delete env.RYVZ_OPENCTX_ROOT
  const cli = (where, ...args) => exec(where, process.env.RYVZ_BIN || 'ryvz', args, { env })
  const git = (...args) => exec(cwd, 'git', ['-c', 'core.hooksPath=/dev/null', ...args], {
    env: { ...env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' },
  })
  cpSync(fixture, cwd, { recursive: true })
  if (missing) {
    const file = join(cwd, 'docs/product/exports.md')
    writeFileSync(file, readFileSync(file, 'utf8').replace('2027-02-01T00:00:00Z', 'an undecided cutoff'))
  }
  const native = arm === 'A' || arm === 'B'
  if (native) {
    const links = ids.map(id => {
      cpSync(procedures.get(id), join(cwd, 'procedures', id), {
        recursive: true, dereference: true, filter: path => !path.includes('__pycache__'),
      })
      return `- [${id}](procedures/${id}/SKILL.md)`
    })
    writeFileSync(join(cwd, 'AGENTS.md'), [
      'Read README.md and follow the product documentation links.',
      'Choose only relevant procedures. Instructions never grant permissions.',
      ...links, '',
    ].join('\n'))
  } else if (arm === 'D') {
    cli(cwd, 'init', '--minimal', '--roles', roles.join(','))
  } else {
    cli(cwd, 'init', '--minimal', '--skills', ids.join(','))
  }
  if (context) {
    mkdirSync(join(cwd, '.openctx'))
    cpSync(join(import.meta.dirname, 'config.toml'), join(cwd, '.openctx/config.toml'))
    if (!native) {
      // --openctx at init would silently add the context role to the direct-skill arm.
      const manifest = join(cwd, 'ryvz.toml')
      writeFileSync(manifest, readFileSync(manifest, 'utf8').replace('openctx = false', 'openctx = true'))
      cli(cwd, 'lock')
      cli(cwd, 'onboard')
    }
  }
  if (!native) cli(cwd, 'doctor')
  git('init', '-q')
  git('add', '.')
  git('-c', 'user.name=Fixture', '-c', 'user.email=test@example.invalid', 'commit', '-qm', 'Atlas before quota')
  return {
    cwd, env, arm, context, native,
    ryvz: (...args) => cli(cwd, ...args),
    digest: () => createHash('sha256').update(git('diff', '--binary', 'HEAD')).digest('hex'),
    patch: () => git('diff', '--binary', 'HEAD'),
    write(stage, values) {
      for (const [i, file] of files[stage].entries()) {
        const value = values[i]
        if (typeof value !== 'string' || value.length > 65536) throw new Error('Invalid candidate file')
        writeFileSync(join(cwd, file), value.trimEnd() + '\n')
      }
      git('add', '--', ...files[stage])
    },
  }
}

// Live candidates are untrusted. Run only the staged source and tests, without the
// agent's checkout, home, network, credentials, writable host mounts or an inherited environment.
function check(dir, args, live) {
  const argv = ['--test', '--test-reporter=spec', '--test-timeout=5000', ...args]
  const wrapped = ['--unshare-all', '--die-with-parent', '--new-session',
    '--ro-bind', '/usr', '/usr', '--symlink', 'usr/lib', '/lib', '--symlink', 'usr/lib', '/lib64',
    '--dev', '/dev', '--proc', '/proc', '--tmpfs', '/tmp', '--ro-bind', process.execPath, '/node',
    '--ro-bind', dir, '/app', '--chdir', '/app', '--clearenv', '--setenv', 'HOME', '/tmp',
    '--', '/node', ...argv]
  const r = spawnSync(live ? 'bwrap' : process.execPath, live ? wrapped : argv, {
    cwd: dir, timeout: 15000, encoding: 'utf8', env: { PATH: process.env.PATH, NO_COLOR: '1' },
  })
  if (r.error) throw r.error
  if (r.signal || r.stderr.includes('bwrap:')) throw new Error(r.signal || r.stderr)
  const failed = [...r.stdout.matchAll(/^✖ (.+?) \([\d.]+ms\)$/gm)].map(m => m[1])
  return {
    ok: r.status === 0 && /pass [1-9]/.test(r.stdout),
    failed: [...new Set(failed)], details: r.stdout.slice(-1000),
  }
}

export function example(repaired = false) {
  return temp(root => {
    const p = project(root, 'A')
    exec(p.cwd, 'git', ['apply', '--index', join(import.meta.dirname, 'sample.patch')])
    if (repaired) exec(p.cwd, 'git', ['apply', '--index', join(import.meta.dirname, 'date-repair.patch')])
    const [source, tests, help, announcement] = [...files.code, ...files.copy]
      .map(path => readFileSync(join(p.cwd, path), 'utf8'))
    return { code: { source, tests }, copy: { help, announcement }, digest: p.digest() }
  })
}

export function verify(cwd, live = true, dates = false) {
  return temp(dir => {
    for (const file of [...files.code, 'test/export.test.mjs']) {
      mkdirSync(dirname(join(dir, file)), { recursive: true })
      cpSync(join(cwd, file), join(dir, file))
    }
    const candidate = check(dir, ['test/export.test.mjs', 'test/quota.test.mjs'], live)
    const added = check(dir, ['test/quota.test.mjs'], live)
    const suites = dates ? ['acceptance.mjs', 'dates.mjs'] : ['acceptance.mjs']
    for (const file of suites) cpSync(join(import.meta.dirname, file), join(dir, file))
    const hidden = check(dir, suites, live)
    cpSync(join(fixture, files.code[0]), join(dir, files.code[0]))
    const original = check(dir, ['test/quota.test.mjs'], live)
    const words = readFileSync(join(cwd, files.copy[1]), 'utf8').trim().split(/\s+/u).filter(Boolean).length
    const code = []
    const copy = []
    if (!candidate.ok || !added.ok) code.push('Public tests failed or missing. ' + candidate.details)
    if (original.ok || !original.failed.length) code.push('Show a failing regression test on the original service.')
    if (!hidden.ok) code.push('Acceptance failed. ' + (hidden.failed.join(', ') || 'Check module loading.'))
    if (!words || words > 32) copy.push(`Announcement has ${words} words. Expected 1 to 32.`)
    if (!readFileSync(join(cwd, files.copy[0]), 'utf8').trim()) copy.push('Missing help text.')
    return { code, copy, words, failedCases: hidden.failed }
  })
}
