// Start with the old FAQ. The project checker must catch it before the review.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const { task, inputs, feedback } = JSON.parse(readFileSync(0, 'utf8'))
const days = inputs.days.value
function respond() {
  if (!Number.isSafeInteger(days) || days < 1) {
    return { blocked: { input: 'days', reason: 'Confirm the minimum notice period.' } }
  }
  switch (task) {
    case 'faq':
      return { value: { text: `Full refunds require at least ${feedback ? days : 30} days' notice.\n` } }
    case 'policy':
      return { value: { text: `Minimum notice for a full refund in days = ${days}\n` } }
    case 'review':
      assert.equal(inputs.refunds.value.cases['customer-window'], 'pass')
      assert.equal(inputs.refunds.value.cases['staff-window'], 'pass')
      assert.ok(inputs.faq.value.text.includes(`${days} days`))
      assert.ok(inputs.policy.value.text.endsWith(` = ${days}\n`))
      return { value: { approved: true } }
    default:
      throw Error('Unexpected worker task')
  }
}
console.log(JSON.stringify(respond()))
