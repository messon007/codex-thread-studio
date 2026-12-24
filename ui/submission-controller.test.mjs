import test from 'node:test'
import assert from 'node:assert/strict'
import { createSubmissionController } from './submission-controller.mjs'
import { createCodexViewModel } from './codex-native.mjs'

function fixture() {
  const state = { backend: 'codex', ready: true, selectedId: 'a', model: createCodexViewModel(), pendingSkills: {}, pendingFiles: {}, pendingImages: {}, messageQueues: {}, runningMessageQueues: new Set(), pausedMessageQueues: new Set(), messageQueueErrors: new Map() }
  const calls = [], input = { value: 'hello', disabled: false }, button = { disabled: false }
  const services = {
    $: selector => selector === '#composer-input' ? input : button,
    selectedStateKey: (id = state.selectedId, backend = state.backend) => `${backend}:${id}`,
    shellCommandFromComposer: () => null, matchingSlashCommands: () => [], executeSlashCommand: async () => {},
    isRouterThread: () => false, threadRouter: { startTurn: async () => calls.push('router') },
    rpc: async (method, params) => { calls.push([method, params]); return {} },
    dispatchBackendRpc: async (backend, method, params) => { calls.push([backend, method, params]); return { turn: { id: 'turn', status: 'inProgress', items: [] } } },
    sessionDispatch: { clearPreparedSession: () => calls.push('clear-prepared') }, prepareComposerTurn: async () => calls.push('prepare'),
    isCodexBackend: backend => backend === 'codex', isSupportedBackend: () => true,
    backendDescriptor: () => ({ kind: 'codex' }), currentBackend: () => ({ name: 'Codex' }), threadForRef: () => ({ cwd: '/project' }),
    configuredTurnOptions: () => ({ model: 'selected-model' }), queuedTurnOptions: () => ({ model: 'session-model' }), messageQueueModel: () => state.model,
    setComposerDraftValue: (_key, text) => { input.value = text }, composerDrafts: { value: () => input.value },
    hideComposerMenu() {}, renderComposerState: () => calls.push('render-composer'), renderTranscript() {}, beginTranscriptFollowingLatest() {},
    setCatalogThreadActivity: () => 'activity', rollbackCatalogThreadActivity: () => calls.push('rollback'), markCachedModelValidated() {},
    beginTurnLatencyTrace: () => ({}), bindTurnLatencyTrace() {}, markTurnLatency() {}, finishTurnLatencyTrace() {},
    randomId: () => 'client', persistMessageQueue: async () => calls.push('persist'), showError: error => calls.push(['error', error.message]), toast() {}, t: text => text,
    recoverMissingActiveTurn: async () => { calls.push('recover'); state.model.activeTurnId = null; state.model.status = 'idle'; return true },
  }
  return { state, services, calls, input, controller: createSubmissionController(state, services) }
}
const event = { preventDefault() {} }
test('stale enabled buttons cannot dispatch while disconnected or waiting for a native turn ID', async () => {
  for (const disconnected of [true, false]) {
    const f = fixture()
    f.state.ready = !disconnected
    if (!disconnected) f.state.model.status = 'running'
    await f.controller.sendComposer(event)
    assert.equal(f.calls.length, 0)
    assert.equal(f.input.value, 'hello')
  }
})

test('supervision holds independent Queue items even while the native turn is idle', async () => {
  const f = fixture()
  f.state.messageQueues['codex:thread'] = [{ id: 'queued', text: 'Independent task', input: [] }]
  f.services.isSupervised = () => true
  f.controller = createSubmissionController(f.state, f.services)
  await f.controller.runNextQueuedMessage({ backend: 'codex', id: 'thread' })
  assert.equal(f.calls.length, 0)
  assert.equal(f.state.messageQueues['codex:thread'].length, 1)
})

test('Send, Steer and queue dispatch expand image positions without leaking draft metadata', async () => {
  const image = { type: 'image', url: 'data:image/png;base64,AAAA' }
  const draft = '甲[Image #1]乙'
  for (const mode of ['send', 'steer', 'queue']) {
    const f = fixture()
    const attached = { ...image, marker: '[Image #1]', offset: 1 }
    if (mode === 'queue') {
      f.state.messageQueues['codex:a'] = [{ id: 'q', text: draft, input: [attached], createdAt: 1 }]
      await f.controller.runNextQueuedMessage({ backend: 'codex', id: 'a' })
    } else {
      if (mode === 'steer') f.state.model.activeTurnId = 'active'
      f.state.pendingImages['codex:a'] = [attached]
      f.input.value = draft
      await f.controller.sendComposer(event)
    }
    const request = f.calls.find(call => Array.isArray(call) && call.at(-1)?.input)
    assert.deepEqual(request.at(-1).input, [{ type: 'text', text: '甲' }, image, { type: 'text', text: '乙' }])
  }
})

test('normal send prepares once, binds cwd/model and reconciles optimistic input', async () => {
  const f = fixture()
  assert.equal(await f.controller.sendComposer(event), true)
  const request = f.calls.find(call => Array.isArray(call) && call[1] === 'turn/start')
  assert.equal(request[2].cwd, '/project')
  assert.equal(request[2].model, 'selected-model')
  assert.deepEqual(request[2].input, [{ type: 'text', text: 'hello' }])
  assert.equal(f.calls.filter(call => call === 'prepare').length, 1)
  assert.equal(f.state.model.turns.length, 1)
  assert.equal(f.state.model.turns[0].id, 'turn')
  assert.equal(f.input.value, '')
})

test('rejected image send restores untrimmed marker positions and its matching attachment', async () => {
  const f = fixture()
  const draft = '  文[Image #1]图'
  const image = { marker: '[Image #1]', offset: 3, url: 'data:image/png;base64,AAAA' }
  f.input.value = draft
  f.state.pendingImages['codex:a'] = [image]
  f.services.dispatchBackendRpc = async () => { throw Error('rejected') }
  const controller = createSubmissionController(f.state, f.services)
  assert.equal(await controller.sendComposer(event), false)
  assert.equal(f.input.value, draft)
  assert.deepEqual(f.state.pendingImages['codex:a'], [image])
})

test('rejected send restores the draft but does not overwrite newly typed text', async () => {
  for (const changed of [false, true]) {
    const f = fixture()
    f.services.dispatchBackendRpc = async () => { if (changed) f.input.value = 'new draft'; throw new Error('rejected') }
    f.controller = createSubmissionController(f.state, f.services)
    assert.equal(await f.controller.sendComposer(event), false)
    assert.equal(f.input.value, changed ? 'new draft' : 'hello')
    assert.equal(f.state.model.turns.length, 0)
    assert.ok(f.calls.includes('rollback'))
  }
})

test('Steer targets the active turn without preparing another turn', async () => {
  const f = fixture()
  f.state.model.activeTurnId = 'active'
  await f.controller.sendComposer(event)
  assert.equal(f.calls.includes('prepare'), false)
  assert.equal(f.calls.find(call => Array.isArray(call))[0], 'turn/steer')
  assert.equal(f.calls.find(call => Array.isArray(call))[1].expectedTurnId, 'active')
})

test('rejected Steer resynchronizes a stale turn and preserves the draft', async () => {
  const f = fixture()
  f.state.model.activeTurnId = 'stale'
  f.state.model.status = 'running'
  f.services.rpc = async () => { throw new Error('no active turn') }
  f.controller = createSubmissionController(f.state, f.services)
  assert.equal(await f.controller.sendComposer(event), false)
  assert.equal(f.state.model.activeTurnId, null)
  assert.equal(f.input.value, 'hello')
  assert.ok(f.calls.includes('recover'))
  assert.equal(f.calls.some(call => Array.isArray(call) && call[0] === 'error'), false)
})

test('queued send uses current session model and persists removal after acknowledgement', async () => {
  const f = fixture()
  f.state.messageQueues['codex:a'] = [{ id: 'q', text: 'queued', input: [], createdAt: 1 }]
  await Promise.all([f.controller.runNextQueuedMessage({ backend: 'codex', id: 'a' }), f.controller.runNextQueuedMessage({ backend: 'codex', id: 'a' })])
  const requests = f.calls.filter(call => Array.isArray(call) && call[1] === 'turn/start')
  assert.equal(requests.length, 1)
  assert.equal(requests[0][2].model, 'session-model')
  assert.equal(f.state.messageQueues['codex:a'], undefined)
  assert.equal(f.state.runningMessageQueues.size, 0)
})

test('late in-progress acknowledgement cannot resurrect a completed turn', () => {
  const f = fixture()
  f.state.model.turns.push({ id: 'done', status: 'completed', items: [] })
  assert.equal(f.controller.applyTurnAcknowledgement(f.state.model, { id: 'done', status: 'inProgress' }), false)
  assert.equal(f.state.model.activeTurnId, null)
})
