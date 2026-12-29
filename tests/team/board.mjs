import { dependencies, request, terms } from './case.mjs'

// A single parent process serializes writes from independent agent clients.
// A read receipt pins what this session actually saw, not whatever is current at submission time.
export class Board {
  constructor(emit = () => {}) {
    this.emit = emit
    this.latest = {}
    this.reads = new Map()
    this.proposals = []
    this.seq = 0
    this.commit('request', request, {})
    this.commit('terms', terms[0], {})
  }

  current(key) {
    const row = this.latest[key]
    return !!row && Object.entries(row.basedOn).every(([k, v]) => this.latest[k]?.version === v && this.current(k))
  }

  commit(key, value, basedOn) {
    const row = { version: ++this.seq, basedOn, value }
    this.latest[key] = row
    this.emit({ action: 'publish', key, ...row })
    return row
  }

  read(session, owner, scoped = false) {
    const view = {}
    for (const [k, row] of Object.entries(this.latest)) {
      if (this.current(k) && (!scoped || dependencies[owner].includes(k))) view[k] = row
    }
    const seen = Object.fromEntries(Object.entries(view).map(([k, row]) => [k, row.version]))
    this.reads.set(session, { owner, seen })
    this.emit({ action: 'read', session, owner, seen, scoped })
    return view
  }

  post(session, owner, value) {
    const read = this.reads.get(session)
    if (!read || read.owner !== owner || !Object.hasOwn(dependencies, owner)) throw Error('Read your project first')
    const keys = dependencies[owner]
    const missing = keys.filter(k => !read.seen[k])
    if (missing.length) throw Error('Read current dependencies first: ' + missing.join(', '))
    const basedOn = Object.fromEntries(keys.map(k => [k, read.seen[k]]))
    const changed = keys.filter(k => !this.current(k) || read.seen[k] !== this.latest[k].version)
    if (read.seen[owner] !== (this.current(owner) ? this.latest[owner].version : undefined)) changed.push(owner)
    this.reads.delete(session)
    if (changed.length) {
      const row = { action: 'stale', session, owner, changed, basedOn, value }
      this.proposals.push(row)
      this.emit(row)
      return { status: 'stale', changed }
    }
    const { version } = this.commit(owner, value, basedOn)
    return { status: 'published', version }
  }

  amend() {
    this.commit('terms', terms[1], {})
    const affected = Object.keys(this.latest).filter(k => !this.current(k))
    this.emit({ action: 'invalidated', affected })
    return affected
  }
}
