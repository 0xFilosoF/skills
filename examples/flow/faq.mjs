// A local adapter for faq.toml. Replace a case with your own editor or test suite.
// The legacy FAQ template contains the wrong window. Reconcile it on review.
import { readFileSync } from 'node:fs'

const { task, inputs, feedback } = JSON.parse(readFileSync(0, 'utf8'))
const { days, venue, faq, policy } = Object.fromEntries(
  Object.entries(inputs).map(([name, entry]) => [name, entry.value])
)

function respond() {
  switch (task) {
    case 'faq': {
      const window = feedback ? days : 30
      return { value: { text: '# ' + venue + '\n\nFull refunds are available at least ' + window + ' days before the show.\n' } }
    }
    case 'policy':
      return { value: { text: 'Minimum notice for a full refund in days = ' + days + '\n' } }
    case 'review': {
      const issues = {}
      if (!faq.text.startsWith('# ' + venue + '\n') || !faq.text.includes('at least ' + days + ' days ')) {
        issues.faq = 'Correct the venue or use the approved ' + days + '-day window.'
      }
      if (!policy.text.endsWith(' = ' + days + '\n')) issues.policy = 'Correct the notice period.'
      return Object.keys(issues).length ? { return: issues } : { value: { approved: true } }
    }
    default: throw Error('Unsupported task')
  }
}

console.log(JSON.stringify(respond()))
