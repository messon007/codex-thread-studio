import assert from 'node:assert/strict'
import test from 'node:test'
import { createActiveCodexConnection } from './active-codex-connection.mjs'
import { PendingRpcRequests } from './rpc-lifecycle.mjs'
import { createCodexViewModel } from './codex-native.mjs'

function fixture() {
  const composerStates = []
  const calls = [], state = {
    backend: 'codex', ready: false, selectedId: null, socketGeneration: 1,
    model: createCodexViewModel(), threadModels: new Map(), threadLoads: new Map(), appServerGenerations: {},
  }
  const loads = new Map(), services = {
    pendingRpcRequests: { settle: () => false, rejectAll: () => {} },
    $: () => ({ textContent: '' }), backendDescriptor: () => ({ name: 'Codex' }),
    codexBackendsNeedingRestartRecovery: new Set(), sessionDispatch: { clearPrepared: b => calls.push(['clear', b]) },
    clearStartedThreadsForBackend: b => calls.push(['clear-started', b]), setBackendState: () => {}, setNativeError: () => {},
    loadBackendModels: async () => {}, loadThreads: async () => calls.push(['load']),
    sessionManagement: { archive: { isOpen: () => false } }, backendSelectionLoads: loads,
    handleThreadCatalogFailure: () => {}, threadCatalogKey: (b, id) => `${b}:${id}`,
    refreshSelectedThread: async () => { calls.push(['refresh']); return true },
    toast: () => {}, t: s => s,
    renderComposerState: () => composerStates.push(state.ready),
  }
  return { state, services, calls, loads, composerStates, controller: () => createActiveCodexConnection(state, services) }
}
const ready = { method: 'studio/appServer/status', params: { state: 'ready', generation: 1 } }
test('ready refreshes cached Composer controls before catalog/history settles', async () => {
  const f = fixture()
  f.state.selectedId = 'cached'
  let finish
  f.services.loadThreads = () => new Promise(resolve => { finish = resolve })
  f.services.freshThreadModel = () => true
  f.controller().handleAppServerMessage(ready)
  assert.deepEqual(f.composerStates, [true])
  f.state.selectedId = null
  finish(); await Promise.all(f.loads.values())
})
for (const status of ['starting', 'stopped', 'error']) {
  test(`${status} immediately revokes ready and updates Composer`, () => {
    const f = fixture(); f.state.ready = true
    f.controller().handleAppServerMessage({ method: 'studio/appServer/status', params: { state: status } })
    assert.equal(f.state.ready, false)
    assert.deepEqual(f.composerStates, [false])
  })
}
test('each new frontend initialization loads its catalog; duplicate ready does not', async () => {
  for (let refresh = 0; refresh < 3; refresh++) {
    const f = fixture(), c = f.controller()
    c.handleAppServerMessage(ready)
    c.handleAppServerMessage(ready)
    await Promise.all(f.loads.values())
    assert.equal(f.calls.filter(([n]) => n === 'load').length, 1)
    assert.equal(f.state.ready, true)
  }
})
test('App Server generation change invalidates preparation independently of first-ready loading', () => {
  const f = fixture()
  f.state.ready = true
  f.state.appServerGenerations.codex = 1
  f.controller().handleAppServerMessage({ ...ready, params: { state: 'ready', generation: 2 } })
  assert.deepEqual(f.calls, [['clear', 'codex'], ['clear-started', 'codex']])
})
test('lag recovery never refreshes a selection that changed while awaiting history', async () => {
  const f = fixture(); f.state.ready = true; f.state.selectedId = 'a'
  let resolve
  f.state.threadLoads.set('codex:a', new Promise(r => { resolve = r }))
  const result = f.controller().resynchronizeSelectedThreadAfterLag({ backend: 'codex', threadId: 'a', socketGeneration: 1, skipped: 2 })
  f.state.selectedId = 'b'; resolve()
  assert.equal(await result, false)
  assert.equal(f.calls.length, 0)
})
test('RPC replies are settled before notification routing', () => {
  const f = fixture()
  f.services.sessionMap = { captureWorkerResponse: () => f.calls.push(['worker']) }
  f.services.pendingRpcRequests = { settle: () => f.calls.push(['settle']) }
  f.controller().handleAppServerMessage({ id: 2, result: {} })
  assert.deepEqual(f.calls, [['worker'], ['settle']])
})

for (const status of ['stopped', 'error']) {
  test(`${status} rejects outstanding RPC immediately with the transport reason`, async () => {
    const f = fixture(), pending = new PendingRpcRequests(new Map())
    f.services.pendingRpcRequests = pending
    const request = pending.request(7, 'thread/resume', () => {}, 60_000, 'misleading timeout')
    const reason = 'App Server WebSocket receive failed: message too long'
    const rejected = assert.rejects(request, error => error.message === reason)
    f.controller().handleAppServerMessage({ method:'studio/appServer/status', params:{ state:status, reason } })
    await rejected
    assert.equal(pending.pending.size, 0)
    assert.equal(pending.settle({id:7,result:{}}), false)
  })
}

test('a daemon stop retires the ready gateway socket once and the next generation refreshes the selection', async () => {
  const f = fixture()
  let closes = 0
  f.state.socket = { close() { closes++ } }
  f.state.ready = true
  f.state.selectedId = 'cached'
  f.state.appServerGenerations.codex = 2
  f.services.selectedThread = () => ({ cwd: '/project' })
  f.services.freshThreadModel = () => true
  const connection = f.controller()
  const stop = generation => connection.handleAppServerMessage({
    method: 'studio/appServer/status', params: { state: 'stopped', generation, reason: 'App Server transport closed' },
  })
  stop(1)
  assert.equal(f.state.ready, true)
  assert.equal(closes, 0)
  stop(2)
  stop(2)
  assert.equal(f.state.ready, false)
  assert.equal(closes, 1)
  f.state.socketGeneration++
  connection.handleAppServerMessage({ ...ready, params: { state: 'ready', generation: 3 } })
  await Promise.all(f.loads.values())
  assert.equal(f.state.ready, true)
  assert.equal(f.calls.filter(([name]) => name === 'refresh').length, 1)
})

test('a failed initialization leaves retry available without a socket close loop', () => {
  const f = fixture(), connection = f.controller()
  let closes = 0
  f.state.socket = { close() { closes++ } }
  for (const state of ['starting', 'stopped']) {
    connection.handleAppServerMessage({ method: 'studio/appServer/status', params: { state, generation: 1 } })
  }
  assert.equal(f.state.ready, false)
  assert.equal(closes, 0)
})
