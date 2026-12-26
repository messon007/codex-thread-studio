import test from 'node:test'
import assert from 'node:assert/strict'
import { SessionReceipts, hasSessionReply, resultToView } from './session-receipts.mjs'
import { codexLifecycleStreamMessage } from './codex-lifecycle-diagnostics.mjs'

const key = 'codex:one'
const native = (revision, turnId) => ({ revision, firstUnread: turnId ? { type: 'turn', turnId } : null })

test('live receipts take precedence over stale list snapshots and delayed acknowledgements', () => {
  const receipts = new SessionReceipts(assert.fail)
  const before = receipts.generation
  receipts.observe(key, native('a', 'first'), 23)
  const first = receipts.get(key)
  assert.equal(receipts.observe(key, native('old'), 21, before), false)
  assert.equal(receipts.observe(key, native('a', 'first'), 45), false)
  assert.equal(receipts.complete(key, 'first', false), false)
  receipts.observe(key, native('b', 'first'), 27)
  assert.equal(receipts.acknowledge(key, first, native('c')), false)
  assert.equal(receipts.get(key).revision, 'b')
  assert.equal(receipts.get(key).since, 23)
  receipts.observe(key, native('d'), 50)
  assert.equal(receipts.get(key), undefined)
})

test('fallback persists only local result identity, ignores repeats and protects the next result', () => {
  const writes = []
  const receipts = new SessionReceipts((...args) => writes.push(args))
  receipts.complete(key, 'first', false)
  const first = receipts.get(key)
  receipts.complete(key, 'next', true)
  assert.equal(receipts.acknowledge(key, first), false)
  assert.equal(receipts.get(key).failed, true)
  const rebooted = new SessionReceipts((...args) => writes.push(args))
  rebooted.restore({ [key]: writes[1][1] })
  assert.equal(rebooted.acknowledge(key, rebooted.get(key)), true)
  assert.equal(rebooted.complete(key, 'next', true), false)
  assert.equal(writes.length, 3)
  assert.equal(writes[2][2], true)
})

test('native read covers latest completion, skipping ongoing or stopped follow-ups', () => {
  const turns = ['completed', 'failed', 'interrupted', 'inProgress'].map((status, i) => ({ id: String(i), status }))
  const receipt = { turnId: '0', revision: 'a' }
  assert.equal(resultToView(turns, receipt, true), turns[1])
  assert.equal(resultToView(turns, { turnId: '0' }, true), turns[0])
  assert.equal(resultToView(turns, { turnId: 'missing', revision: 'b' }, true), null)
  assert.equal(resultToView(turns, { turnId: '3' }, true), null)
})

test('cross-backend lifecycle stream delivers read receipts', () => {
  const message = { method: 'thread/readState/changed', params: { threadId: 'one', readState: native('b') } }
  assert.deepEqual(codexLifecycleStreamMessage({ method: 'studio/codexLifecycle/event', params: { message, backend: 'work' } }),
    { type: 'event', backend: 'work', message })
})

test('progress, reasoning and tool output alone never create a reply', () => {
  const items = [{ type: 'agentMessage', phase: 'commentary', text: 'Checking' },
    { type: 'reasoning', text: 'why' }, { type: 'commandExecution', text: 'output' }]
  assert.equal(hasSessionReply({ items }), false)
  items.push({ type: 'agentMessage', text: 'Done' })
  assert.equal(hasSessionReply({ items }), true)
})

test('a stale read snapshot cannot overwrite a completion that arrived during loading', () => {
  const receipts = new SessionReceipts(() => {})
  const before = receipts.generation
  receipts.complete(key, 'late', true)
  assert.equal(receipts.observe(key, native('earlier'), 10, before), false)
  receipts.observe(key, native('new', 'late'), 20)
  assert.equal(receipts.get(key).failed, true)
  receipts.observe(key, native('read'), 30)
  assert.equal(receipts.get(key), undefined)
})
