import assert from 'node:assert/strict'
import test from 'node:test'
import { createExporter } from '../src/export.mjs'

const input = {
  plan: 'Free', workspaceId: 'w', userId: 'u', requestId: 'r',
  createdAt: '2027-02-02T00:00:00Z', at: '2027-03-01T00:00:00Z',
}

test('passes the original request to the renderer and returns its result', async () => {
  const file = { url: 'report.pdf' }
  const exportPdf = createExporter(async request => {
    assert.equal(request, input)
    return file
  })
  assert.equal(await exportPdf(input), file)
})

test('propagates the renderer error unchanged', async () => {
  const failure = new Error('render failed')
  const exportPdf = createExporter(async () => { throw failure })
  await assert.rejects(exportPdf(input), error => error === failure)
})
