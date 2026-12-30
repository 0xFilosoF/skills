// A project-owned check. Only the dispatcher decides who receives a correction.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const { check, inputs, artifacts } = JSON.parse(readFileSync(0, 'utf8'))
assert.equal(check, 'refunds')
const days = inputs.days.value
assert.ok(Number.isSafeInteger(days) && days > 0)
function checkText(path, expected) {
  return artifacts[path] === expected
    ? { status: 'pass' }
    : { status: 'fail', reason: `Use the approved ${days}-day notice period and template in ${path}.` }
}
const cases = {
  'customer-window': checkText('help/refunds.md', `Full refunds require at least ${days} days' notice.\n`),
  'staff-window': checkText('box-office.txt', `Minimum notice for a full refund in days = ${days}\n`),
}
console.log(JSON.stringify({ cases }))
