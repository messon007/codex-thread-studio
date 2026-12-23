import test from 'node:test'
import assert from 'node:assert/strict'
import { backendDescriptor } from './backends.mjs'

import {
  createSessionMapController,
  createSessionMapRuntimeState,
} from './session-map-controller.mjs'

function mapFixture() {
  return {
    id: 'map-one',
    backend: 'codex',
    threadId: 'thread-one',
    goal: 'Understand the project',
    definitionOfDone: '',
    structure: 'hierarchy',
    revision: 1,
    currentItemId: null,
    lastSyncedTurnId: null,
    items: [],
    relations: [],
    createdAt: 1,
    updatedAt: 1,
  }
}

function controllerFixture(overrides = {}) {
  const runtime = createSessionMapRuntimeState()
  const state = {
    backend: 'codex',
    selectedId: 'different-thread',
    model: { turns: [] },
    openingMessages: {},
    hiddenCodexThreads: new Set(),
    hiddenCodexTurns: new Set(),
    ready: true,
    artifact: null,
    ...runtime,
    ...overrides.state,
  }
  const requests = []
  const sent = []
  const dispatched = []
  const controller = createSessionMapController({
    state,
    transport: {
      gatewayFetch: async (path, options = {}) => {
        requests.push({ path, options })
        const value = options.method === 'POST' && path.endsWith('/operations')
          ? { ...mapFixture(), revision: 2 }
          : mapFixture()
        return { ok: true, status: 200, json: async () => value }
      },
      gatewayWebSocket: () => { throw new Error('not used') },
      rpc: async () => ({}),
      dispatchBackendRpc: async (backend, method, params) => {
        dispatched.push({ backend, method, params })
        return {}
      },
      sendRaw: (message) => sent.push(message),
      ...overrides.transport,
    },
    model: {
      createViewModel: () => ({ turns: [] }),
      applyNotification: () => {},
    },
    view: {
      selectedStateKey: () => `${state.backend}:${state.selectedId}`,
      activateRightWorkspace: () => {},
      deactivateRightWorkspace: () => {},
      closeActionMenus: () => {},
      toggleActionMenu: () => {},
      closeAnnotationRail: () => {},
      closeFavoritesRail: () => {},
      renderArtifact: () => {},
      isResourcesOpen: () => false,
      isWorkspaceOpen: () => false,
      ...overrides.view,
    },
    randomId: () => 'generated-id',
  })
  return { controller, dispatched, requests, sent, state }
}

test('Session Map runtime factories isolate caches, workers, and UI state', () => {
  const first = createSessionMapRuntimeState()
  const second = createSessionMapRuntimeState()
  first.sessionMaps.set('codex:one', mapFixture())
  first.sessionMapDismissed.add('codex:one')
  first.sessionMapSelectedItem = 'item-one'
  assert.equal(second.sessionMaps.size, 0)
  assert.equal(second.sessionMapDismissed.size, 0)
  assert.equal(second.sessionMapSelectedItem, null)
  assert.notEqual(first.sessionMapWorkers, second.sessionMapWorkers)
})

test('Session Map controller coalesces concurrent loads for one session', async () => {
  const { controller, requests, state } = controllerFixture()
  const [first, second] = await Promise.all([
    controller.load('codex', 'thread-one'),
    controller.load('codex', 'thread-one'),
  ])
  assert.equal(requests.length, 1)
  assert.deepEqual(first, second)
  assert.equal(state.sessionMaps.get('codex:thread-one').id, 'map-one')
})

test('preparing a turn keeps Map context bound to its original session', async () => {
  let releaseMap
  const mapReady = new Promise((resolve) => { releaseMap = resolve })
  const { controller, dispatched, state } = controllerFixture({
    state: { backend: 'codex', selectedId: 'thread-one' },
    transport: {
      gatewayFetch: async () => {
        await mapReady
        return { ok: true, status: 200, json: async () => mapFixture() }
      },
    },
  })
  const preparing = controller.prepareTurn({ backend: 'codex', id: 'thread-one' })
  state.backend = 'opencode'
  state.selectedId = 'other-thread'
  releaseMap()
  assert.equal(await preparing, true)

  assert.deepEqual(dispatched.map(({ backend, method, params }) => ({
    backend,
    method,
    threadId: params.threadId,
  })), [{ backend: 'codex', method: 'thread/resume', threadId: 'thread-one' }])
  assert.equal(state.sessionMapSync.get('codex:thread-one')?.state, 'syncing')
  assert.equal(state.sessionMapSync.has('opencode:other-thread'), false)
})

test('preparing a turn reports when no Session Map resumed the session', async () => {
  const notFound = new Error('not found')
  notFound.status = 404
  const { controller, dispatched } = controllerFixture({
    transport: { gatewayFetch: async () => { throw notFound } },
  })

  assert.equal(await controller.prepareTurn({ backend: 'codex', id: 'without-map' }), false)
  assert.deepEqual(dispatched, [])
  assert.equal(await controller.prepareTurn({ backend: 'opencode', id: 'without-map' }), false)
})

test('Session Map tool updates are validated, persisted, and acknowledged', async () => {
  const { controller, requests, sent, state } = controllerFixture()
  state.sessionMaps.set('codex:thread-one', mapFixture())
  await controller.handleToolCall({
    id: 42,
    params: {
      threadId: 'thread-one',
      turnId: 'turn-one',
      arguments: {
        operations: [{
          op: 'addItem', itemId: 'item-one', parentId: null, afterItemId: null,
          title: 'Inspect architecture', kind: 'topic', summary: '', state: 'notStarted',
        }],
      },
    },
  })
  assert.equal(requests.at(-1).path, '/studio/session-map/codex/thread-one/operations')
  assert.equal(sent[0].result.success, true)
  assert.equal(state.sessionMaps.get('codex:thread-one').revision, 2)
})

function mapWorkerFixture(context, { threadModel, catalog = [], listed = [] } = {}) {
  const key = 'codex:thread-one'
  const calls = []
  const previousLocation = Object.getOwnPropertyDescriptor(globalThis, 'location')
  Object.defineProperty(globalThis, 'location', { configurable: true, value: new URL('http://localhost/') })
  context.after(() => {
    if (previousLocation) Object.defineProperty(globalThis, 'location', previousLocation)
    else delete globalThis.location
  })
  const { controller, state } = controllerFixture({
    state: {
      backend: 'opencode',
      threadsByBackend: { codex: [{ id: 'thread-one', model: threadModel }] },
      turnOptions: { 'opencode:different-thread': { model: 'unrelated-model' } },
      backendModels: { codex: catalog },
    },
    transport: {
      gatewayWebSocket(url) {
        assert.equal(url, 'ws://localhost' + backendDescriptor('codex').socketPath)
        const send = data => queueMicrotask(() => socket.onmessage({ data: JSON.stringify(data) }))
        const socket = {
          close() {},
          send(raw) {
            const { id, method, params } = JSON.parse(raw)
            calls.push({ method, params })
            if (method === 'model/list') send({ id, result: { data: listed } })
            else if (method === 'thread/start') send({ id, result: { thread: { id: 'hidden' } } })
            else if (method === 'turn/start') {
              const turn = { id: 'hidden-turn', items: [{ type: 'agentMessage', text: JSON.stringify({
                operations: [{ op: 'addItem', itemId: 'item-one', title: 'Explore', kind: 'topic', state: 'notStarted' }],
              }) }] }
              send({ id, result: { turn } })
              send({ method: 'turn/completed', params: { threadId: 'hidden', turn } })
            } else throw Error('Unexpected request: ' + method)
          },
        }
        send({ method: 'studio/appServer/status', params: { state: 'ready', generation: 1 } })
        return socket
      },
    },
  })
  state.sessionMaps.set(key, mapFixture())
  return {
    calls, state, key,
    async generate() {
      state.sessionMapBootstrapAttempts.delete(key)
      controller.maybeBootstrap(key, { turns: [] })
      await new Promise(resolve => setImmediate(resolve))
      return state.sessionMapSync.get(key)
    },
  }
}

test('Map jobs follow their own session model even after switching backends and reusing a worker', async context => {
  const f = mapWorkerFixture(context, { threadModel: 'source-model', catalog: [{ model: 'other-default', isDefault: true }] })
  assert.equal((await f.generate()).state, 'synced')
  f.state.turnOptions[f.key] = { model: 'new-override' }
  assert.equal((await f.generate()).state, 'synced')
  assert.deepEqual(f.calls.map(({ method, params }) => [method, params.model]), [
    ['thread/start', 'source-model'], ['turn/start', 'source-model'], ['turn/start', 'new-override'],
  ])
  assert.deepEqual([...f.state.hiddenCodexThreads], ['codex:hidden'])
  assert.deepEqual([...f.state.hiddenCodexTurns], ['codex:hidden-turn'])
})

test('Map requests explicitly send the backend default when the thread has no reported model', async context => {
  const f = mapWorkerFixture(context, { listed: [{ model: 'first' }, { id: 'account-default', isDefault: true }] })
  assert.equal((await f.generate()).state, 'synced')
  assert.deepEqual(f.calls.map(({ method, params }) => [method, params.model]), [
    ['model/list', undefined], ['thread/start', 'account-default'], ['turn/start', 'account-default'],
  ])
})

test('Map does not submit conversation content with an unspecified model', async context => {
  context.mock.method(console, 'warn', () => {})
  const f = mapWorkerFixture(context, { listed: [{ model: 'not-default' }] })
  const sync = await f.generate()
  assert.equal(sync.state, 'error')
  assert.match(sync.message, /\/model/)
  assert.deepEqual(f.calls.map(call => call.method), ['model/list'])
  f.state.turnOptions[f.key] = { model: 'explicit' }
  assert.equal((await f.generate()).state, 'synced')
  assert.deepEqual(f.calls.slice(1).map(call => call.params.model), ['explicit', 'explicit'])
})
