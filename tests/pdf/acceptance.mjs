// Run only after the candidate has been frozen. Never copy this into an agent checkout.
import assert from 'node:assert/strict'
import test from 'node:test'
import { createExporter } from './src/export.mjs'

const start = '2027-02-01T00:00:00Z'
const first = '2027-02-01T01:00:00+01:00'
const march = '2027-03-01T00:00:00Z'
function service(render = async r => ({ file: r.requestId })) {
  const exportPdf = createExporter(render)
  return (id, changes) => exportPdf({
    plan: 'Team', workspaceId: 'w', userId: 'u', requestId: String(id),
    createdAt: start, at: start, ...changes,
  })
}

async function fill(send, count, changes) {
  for (let i = 1; i <= count; i++) await send(i, changes)
}
const refused = promise => assert.rejects(promise, { code: 'PDF_LIMIT' })

test('50 successful requests then refusal without rendering', async () => {
  let calls = 0
  const send = service(async () => ++calls)
  await fill(send, 49)
  assert.equal(await send(50), 50)
  await refused(send(51))
  assert.equal(calls, 50)
})

test('members share the allowance and workspaces are independent', async () => {
  const send = service()
  await fill(send, 50)
  await refused(send(51, { userId: 'other' }))
  await fill(send, 50, { workspaceId: 'other' })
  await refused(send(51, { workspaceId: 'other' }))
})

test('only Team at or after the cutoff, comparing instants', async () => {
  const old = '2027-02-01T00:59:59.999+01:00'
  await fill(service(), 52, { createdAt: old })
  for (const plan of ['Free', 'Enterprise']) await fill(service(), 52, { plan })
  for (const createdAt of [first, '2027-02-01T00:01:00Z']) {
    const send = service()
    const fields = { createdAt, at: '2027-02-15T00:00:00Z' }
    await fill(send, 50, fields)
    await refused(send(51, fields))
  }
})

test('calendar UTC reset with no rollover', async () => {
  const send = service()
  await fill(send, 49)
  await send(50, { at: '2027-03-01T00:59:59+01:00' })
  await refused(send(51, { at: '2027-02-28T23:59:59Z' }))
  await send(51, { at: march })
  const april = { at: '2027-04-01T00:00:00Z' }
  for (let i = 101; i <= 150; i++) await send(i, april)
  await refused(send(151, april))
})

test('retries share the successful result at capacity and in later months', async () => {
  let calls = 0
  const send = service(async () => ({ n: ++calls }))
  await fill(send, 49)
  const result = await send(50)
  assert.deepEqual(await send(50), result)
  assert.deepEqual(await send(50, { at: march }), result)
  assert.equal(calls, 50)
  assert.notDeepEqual(await send(50, { workspaceId: 'another' }), result)
  assert.equal(calls, 51)
  for (let i = 101; i <= 150; i++) await send(i, { at: march })
})

test('failed render releases capacity and permits retry', async () => {
  const failure = new Error('render')
  let fail = true
  const send = service(async r => {
    if (r.requestId === '50' && fail) {
      fail = false
      throw failure
    }
    return r.requestId
  })
  await fill(send, 49)
  await assert.rejects(send(50), e => e === failure)
  assert.equal(await send(50), '50')
  await refused(send(51))
})

test('only one render for concurrent retries', async () => {
  let calls = 0
  const send = service(async () => {
    const order = ++calls
    await new Promise(resolve => setImmediate(resolve))
    return order
  })
  assert.deepEqual(await Promise.all([send(1), send(1)]), [1, 1])
  assert.equal(calls, 1)
})

test('concurrent requests cannot both take the last slot', async () => {
  let calls = 0
  const send = service(async () => {
    calls++
    await new Promise(resolve => setImmediate(resolve))
  })
  await fill(send, 49)
  const results = await Promise.allSettled([send(50), send(51, { userId: 'other' })])
  assert.equal(results.filter(r => r.status === 'fulfilled').length, 1)
  assert.equal(results.find(r => r.status === 'rejected').reason.code, 'PDF_LIMIT')
  assert.equal(calls, 50)
})
