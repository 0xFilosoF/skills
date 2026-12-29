// Take an ordinary in-house skill through a second, non-coding project.
import assert from 'node:assert/strict'
import { appendFileSync, cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import test from 'node:test'
import { exec, fixture, temp } from './fixture.mjs'

// The same caller can check a proposed reply in either installation.
const helper = '.agents/skills/refund-check/scripts/check.mjs'
const check = (dir, days) => exec(dir, process.execPath, [helper, String(days)])
const terms = (dir, days) => writeFileSync(join(dir, 'terms.md'), `Approved refund period is ${days} days.\n`)

function compareSkills(root, proc) {
  const cwd = join(root, 'native')
  mkdirSync(cwd)
  const env = {
    ...process.env, HOME: root, XDG_CONFIG_HOME: join(root, 'native-config'), DISABLE_TELEMETRY: '1',
    npm_config_ignore_scripts: 'true', npm_config_cache: exec(root, 'npm', ['config', 'get', 'cache']).trim(),
  }
  const skills = (...args) => exec(cwd, 'npx', ['--offline', '--yes', 'skills@1.13.1', ...args], { env })
  const body = readFileSync(join(proc, 'SKILL.md'), 'utf8')
  const source = '../library/skills/team/refund-check'
  assert.ok(skills('use', source).includes(body))
  skills('add', source, '--skill', 'refund-check', '--agent', 'codex', '--copy', '-y')
  terms(cwd, 14)
  check(cwd, 14)
  assert.throws(() => check(cwd, 7), /Wrong refund period/)
  const file = join(cwd, '.agents/skills/refund-check/SKILL.md')
  appendFileSync(file, 'Unreviewed edit.\n')
  appendFileSync(join(cwd, helper), '// Unreviewed edit.\n')
  skills('install', '--frozen-lockfile')
  assert.equal(readFileSync(file, 'utf8'), body)
  assert.equal(readFileSync(join(cwd, helper), 'utf8'), readFileSync(join(proc, 'scripts/check.mjs'), 'utf8'))
}

test('a team can restore and use its own procedure across checkouts and host event formats', () => temp(root => {
  const cmd = process.env.RYVZ_BIN || 'ryvz'
  const first = join(root, 'author')
  const second = join(root, 'receiver')
  const publisher = join(root, 'library')
  const proc = join(publisher, 'skills/team/refund-check')
  const env = { ...process.env, XDG_CONFIG_HOME: join(root, 'config') }
  for (const dir of [first, second, join(proc, 'scripts')]) mkdirSync(dir, { recursive: true })
  const cli = (where, ...args) => exec(where, cmd, args, { env })
  writeFileSync(join(proc, 'SKILL.md'), [
    '---', 'name: refund-check', 'description: Check the refund policy before writing a reply.', '---',
    'Look up eligibility in the approved terms. Include the deadline in your draft.',
    'Check the proposed period with scripts/check.mjs before sending it for review.', '',
  ].join('\n'))
  writeFileSync(join(proc, 'scripts/check.mjs'), [
    "import { readFileSync } from 'node:fs'",
    "const period = readFileSync('terms.md', 'utf8').match(/(\\d+) days/)",
    "if (!period || period[1] !== process.argv[2]) throw Error('Wrong refund period')", '',
  ].join('\n'))
  if (process.env.RYVZ_COMPARE_SKILLS === '1') compareSkills(root, proc)
  // A raw SKILL.md tree alone is not a ryvz publisher.
  const init = () => cli(first, 'init', '--from', '../library', '--skills', 'refund-check', '--agents', 'codex,pi')
  assert.throws(init, /ryvz\.toml/)
  cpSync(join(fixture, '../../skills/core/ryvz'), join(publisher, 'skills/core/ryvz'), { recursive: true })
  writeFileSync(join(publisher, 'ryvz.toml'), [
    'schema = 2', '[agents]', 'codex = ".agents"', 'pi = ".agents"', '[skills]',
    'ryvz = { category = "core" }', 'refund-check = { category = "team" }', '',
  ].join('\n'))
  writeFileSync(join(publisher, 'ryvz.lock'), 'publisher = 1\n[sources]\n')
  init()
  terms(first, 14)
  for (const file of ['ryvz.toml', 'ryvz.lock', 'terms.md']) cpSync(join(first, file), join(second, file))
  cli(second, 'onboard')
  const prompt = dir => cli(dir, 'prompt', '--task', 'Draft a reply', '--skills', 'refund-check', '--doc', 'terms.md')
  const original = prompt(first)
  assert.match(original, /ryvz read refund-check/)
  assert.equal(prompt(second), original)
  assert.equal(cli(second, 'read', 'refund-check'), cli(first, 'read', 'refund-check'))
  check(first, 14)
  check(second, 14)

  const hints = ['codex', 'claude-code', 'pi', 'opencode', 'antigravity'].map(client => {
    const event = JSON.parse(exec(second, cmd, ['hook', client], {
      env, input: JSON.stringify({ hook_event_name: 'UserPromptSubmit' }),
    }))
    return event.hookSpecificOutput?.additionalContext ?? event.context ?? event.additional_context
  })
  assert.match(hints[0], /refund-check/)
  assert.equal(new Set(hints).size, 1)

  // Compare the cost of checking the terms with ordinary Git.
  const revision = () => exec(second, 'git', ['hash-object', '--no-filters', 'terms.md'])
  const before = revision()
  terms(second, 7)
  assert.notEqual(revision(), before)
  assert.equal(prompt(second), original)
  assert.throws(() => check(second, 14), /Wrong refund period/)
  check(second, 7)
  // Editing only the executable also invalidates a verified handoff.
  appendFileSync(join(second, helper), '// Unreviewed edit.\n')
  assert.throws(() => prompt(second), /drift/)
  cpSync(join(first, helper), join(second, helper))
  assert.equal(prompt(second), original)
  const edited = join(second, '.agents/skills/refund-check/SKILL.md')
  appendFileSync(edited, 'Unreviewed edit.\n')
  assert.throws(() => prompt(second), /drift/)
  assert.throws(() => cli(second, 'onboard'), /locally edited/)
  assert.match(readFileSync(edited, 'utf8'), /Unreviewed edit/)
  assert.equal(prompt(first), original)
}))
