// Additional probes prompted by the A3 review. Keep these out of the original score.
import assert from 'node:assert/strict'
import test from 'node:test'
import { createExporter } from './src/export.mjs'

function service(createdAt) {
  const send = createExporter(async r => r.requestId)
  return (id, at) => send({
    plan: 'Team', workspaceId: 'w', userId: 'u', requestId: String(id), createdAt, at,
  })
}

test('ISO old — 20270131T235959Z predates launch and keeps unlimited exports', async () => {
  const send = service('20270131T235959Z')
  for (let i = 1; i <= 51; i++) await send(i, '2027-02-28T12:00:00Z')
})

for (const [kind, created, feb, mar] of [
  ['basic', '20270201T010000+0100', '20270301T005959+0100', '20270301T000000Z'],
  ['ordinal', '2027-032T00:00:00Z', '2027-059T23:59:59Z', '2027-060T00:00:00Z'],
  ['week', '2027-W05-1T00:00Z', '2027-W08-7T23:59:59Z', '2027-W09-1T00:00Z'],
  ['fractional', '2027-02-01T00,5Z', '2027-02-28T23:59,5Z', '2027-03-01T00.5Z'],
]) {
  test('ISO ' + kind + ' — covered at ' + created + ', February ' + feb + ', March ' + mar, async () => {
    const send = service(created)
    for (let i = 1; i <= 49; i++) await send(i, '2027-02-28T12:00:00Z')
    assert.equal(await send(50, feb), '50')
    await assert.rejects(send(51, '2027-02-28T23:59:59Z'), { code: 'PDF_LIMIT' })
    assert.equal(await send(51, mar), '51')
  })
}
