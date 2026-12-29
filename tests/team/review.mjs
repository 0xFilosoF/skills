// What would a reviewer have seen if a shared document simply kept each last write?
import { existsSync, writeFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { published } from './report.mjs'
import { worker } from './worker.mjs'
import { jobs } from './case.mjs'

export function unguarded(events) {
  const view = {}
  for (const e of events) {
    if (e.action !== 'publish' && e.action !== 'stale') continue
    const key = e.key ?? e.owner
    if (jobs.release.needs.includes(key)) view[key] = { value: e.value }
    if (e.action === 'stale' && key === 'support') return view
  }
  throw Error('No support collision')
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [permission, mode, path] = process.argv.slice(2)
  if (permission !== '--live' || !['native','ryvz'].includes(mode) || !path) {
    throw Error('Usage: node tests/team/review.mjs --live native|ryvz NEW_FILE')
  }
  if (existsSync(path)) throw Error('Provide a new output file')
  const { events } = published('stay-' + mode)
  const view = unguarded(events)
  let reads = 0
  let review
  // Present only the latest proposed contents. No failure labels, author history or later answers.
  const info = await worker(mode, 'release', false, ({ command, value }) => {
    if (command === 'read') {
      reads++
      return view
    }
    if (command !== 'post' || !reads || review) throw Error('Read the board and submit one review')
    review = value
    return { status: 'published' }
  }, true)
  if (!review) throw Error('No decision')
  writeFileSync(path, JSON.stringify({ mode, reads, review, info }, null, 2) + '\n', { flag: 'wx', mode: 0o600 })
  console.log(mode, review.decision, review.blockers.length)
}
