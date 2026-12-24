import type { SubmissionState } from './submission-controller.mjs'
import type { HiddenUtilityState, UtilityRpcResult } from './hidden-utility-session.mjs'
import type { SessionRef } from './backend-types.mjs'
import { runHiddenUtilitySession } from './hidden-utility-session.mjs'
import { randomContinuePrompt } from './composer-tools.mjs'
import { CONTINUATION_DRAFT_INSTRUCTIONS, CONTINUATION_DRAFT_SCHEMA, continuationDraftInput, continuationDraftTurnState } from './continuation-draft.mjs'
import { composerImageInputs, locateQueuedImages } from './composer-images.mjs'
import { isMissingActiveTurnError } from './codex-native.mjs'

export interface ComposerActionsState extends SubmissionState, HiddenUtilityState {
  ready: boolean; socketGeneration: number; continueBehavior: string; queueDepth: number
  continuationDraftLoads: Set<string>; translation: { ollamaModel: string }
}
export interface ActionElement {
  value: string; disabled: boolean; textContent: string | null
  classList: { contains: (name: string) => boolean; toggle: (name: string, force?: boolean) => boolean }
  requestSubmit: () => void; setSelectionRange: (start: number, end: number) => void
  focus: () => void; scrollIntoView: (options: ScrollIntoViewOptions) => void
  showModal: () => void; close: () => void
}
export interface ComposerActionServices {
  $: (selector: string) => ActionElement
  selectedStateKey: () => string
  composerDrafts: { value: (key: string) => string }
  setCurrentComposerValue: (text: string) => void
  hideComposerMenu: () => void
  latestAgentResponseText: () => string
  showError: (error: unknown) => void
  t: (message: string, values?: Record<string, string | number>) => string
  currentBackend: () => { name: string }
  renderComposerState: () => void
  toast: (message: string) => void
  setComposerDraftValue: (key: string, text: string) => void
  gatewayFetch: (path: string, options: RequestInit) => Promise<Response>
  truncateCharacters: (text: string, limit: number) => string
  selectedThread: () => { cwd?: string; model?: unknown; serviceTier?: unknown } | null
  currentTurnOptions: () => { model?: string; effort?: string; serviceTier?: string }
  isCodexBackend: (backend: string) => boolean
  randomId: () => string
  rpc: (method: string, params: Record<string, unknown>, timeoutMs?: number) => Promise<UtilityRpcResult>
  dispatchBackendRpc: (backend: string, method: string, params: Record<string, unknown>, timeoutMs: number) => Promise<unknown>
  sessionRefKey: (backend: string, id: string) => string
  routerRuntimeKey: (backend: string, id: string) => string
  persistMessageQueue: (key: string) => Promise<unknown>
  runNextQueuedMessage: (ref: SessionRef | null) => Promise<unknown>
  sessionRefFromKey: (key: string) => SessionRef | null
  pauseMessageQueue: (ref: SessionRef) => void
  recoverMissingActiveTurn: (ref: SessionRef, expectedTurnId: string) => Promise<boolean>
}
export function createComposerActions(state: ComposerActionsState, services: ComposerActionServices) {
  const { $, selectedStateKey, composerDrafts, setCurrentComposerValue, hideComposerMenu, latestAgentResponseText, showError, t, currentBackend, renderComposerState, toast, setComposerDraftValue, gatewayFetch, truncateCharacters, selectedThread, currentTurnOptions, isCodexBackend, randomId, rpc, dispatchBackendRpc, sessionRefKey, routerRuntimeKey, persistMessageQueue, runNextQueuedMessage, sessionRefFromKey, pauseMessageQueue } = services
  let editingQueuedMessage: { key: string; id: string } | null = null
function handleContinueAction() {
  if (state.continueBehavior === 'quickSend') {
    quickSendContinueMessage()
    return
  }
  draftContinueMessage()
}

function quickSendContinueMessage() {
  if (!state.ready || !state.selectedId || state.model.activeTurnId || state.model.status === 'running' || composerHasPendingContent()) return
  const button = $('#continue-thread')
  if (button.disabled || button.classList.contains('hidden')) return
  setCurrentComposerValue(randomContinuePrompt())
  hideComposerMenu()
  $('#composer-form').requestSubmit()
}

function composerHasPendingContent(key = selectedStateKey()) {
  const draft = key === selectedStateKey() ? $('#composer-input').value : composerDrafts.value(key)
  return Boolean(
    draft.trim()
      || state.pendingImages[key]?.length
      || state.pendingSkills[key]?.length
      || state.pendingFiles[key]?.length,
  )
}

async function draftContinueMessage() {
  if (!state.ready || !state.selectedId || state.model.activeTurnId || state.model.status === 'running' || composerHasPendingContent()) return
  const button = $('#continue-thread')
  if (button.disabled || button.classList.contains('hidden')) return
  const key = selectedStateKey()
  const source = latestAgentResponseText().trim()
  if (!source) {
    showError(new Error(t('This session has no {backend} response to continue.', { backend: currentBackend().name })))
    return
  }
  state.continuationDraftLoads.add(key)
  renderComposerState()
  try {
    const behavior = state.continueBehavior
    const prompt = behavior === 'ollamaDraft'
      ? await draftContinueWithOllama(source)
      : await draftContinueWithSessionModel(source, key)
    if (!prompt) throw new Error(t('The continuation backend returned an empty draft'))
    if (selectedStateKey() !== key) return
    if (state.model.activeTurnId || latestAgentResponseText().trim() !== source || composerHasPendingContent(key)) {
      toast(t('The conversation changed before the continuation draft was ready'))
      return
    }
    setComposerDraftValue(key, prompt)
    hideComposerMenu()
    const input = $('#composer-input')
    input.setSelectionRange(prompt.length, prompt.length)
    input.focus()
    toast(t('Continuation draft added to the composer'))
  } catch (error) {
    if (selectedStateKey() === key) showError(error)
  } finally {
    state.continuationDraftLoads.delete(key)
    renderComposerState()
  }
}

async function draftContinueWithOllama(source: string) {
  const response = await gatewayFetch('/studio/ollama/continue-draft', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      model: state.translation.ollamaModel || 'gemma3:4b',
      assistantResponse: truncateCharacters(source, 32_000),
    }),
  })
  const payload: unknown = await response.json().catch(() => ({}))
  const result = payload && typeof payload === 'object' ? payload as Record<string, unknown> : {}
  const error = result.error && typeof result.error === 'object' ? result.error as Record<string, unknown> : {}
  if (!response.ok) throw new Error(typeof error.message === 'string' ? error.message : t('Local Ollama could not draft a continuation'))
  return String(result.prompt || '').trim()
}

async function draftContinueWithSessionModel(source: string, stateKey: string) {
  if (!state.ready || !state.selectedId) throw new Error(t('The current backend is not ready for continuation drafts'))
  const backend = state.backend
  const generation = state.socketGeneration
  const cwd = selectedThread()?.cwd || ''
  const options = currentTurnOptions()
  const selectedModel = selectedThread()?.model
  const model = String(options.model || (typeof selectedModel === 'string' ? selectedModel : '')).trim()
  const effort = String(options.effort || '').trim()
  const serviceTier = String(options.serviceTier || selectedThread()?.serviceTier || '').trim()
  const draft = await runHiddenUtilitySession(state, {
    backend, codex: isCodexBackend(backend), cwd, model, effort, serviceTier,
    name: `Studio continuation ${randomId()}`,
    instructions: CONTINUATION_DRAFT_INSTRUCTIONS,
    input: continuationDraftInput(source),
    outputSchema: CONTINUATION_DRAFT_SCHEMA,
    validateBeforeStart: true,
    ensureCurrent: () => ensureContinuationBackend(backend, generation, stateKey),
    parse: continuationDraftTurnState,
    translateError: t,
    missingTaskMessage: t('The current backend did not create a continuation draft task'),
    timeoutMessage: t('Continuation draft timed out'),
    rpc,
    remove: (targetBackend, params, timeoutMs) => dispatchBackendRpc(targetBackend, 'thread/delete', params, timeoutMs),
    cleanupError: error => console.warn('Unable to remove the hidden continuation session', error),
    sessionKey: sessionRefKey,
    turnKey: routerRuntimeKey,
  })
  return draft.prompt
}

function ensureContinuationBackend(backend: string, generation: number, stateKey: string) {
  if (state.backend !== backend || state.socketGeneration !== generation || !state.ready || selectedStateKey() !== stateKey) {
    throw new Error(t('Continuation draft stopped because the current session changed'))
  }
}

async function queueComposerMessage() {
  const key = selectedStateKey()
  const queue = state.messageQueues[key] || []
  const wasPaused = state.pausedMessageQueues.has(key)
  const previousError = state.messageQueueErrors.get(key)
  if (queue.length >= state.queueDepth) {
    $('#composer-message-queue').scrollIntoView({ block: 'nearest', behavior: 'smooth' })
    return
  }
  const input = $('#composer-input')
  const text = input.value.trim()
  if (text.length > 64 * 1024) {
    showError(new Error(t('Queued messages must be 65,536 characters or fewer.')))
    return
  }
  const pendingImages = state.pendingImages[key] || []
  const imageInputs = composerImageInputs(pendingImages, input.value)
  const skillInputs = [...(state.pendingSkills[key] || [])]
  const fileInputs = [...(state.pendingFiles[key] || [])]
  if (!text && !skillInputs.length && !fileInputs.length && !imageInputs.length) return
  const message = {
    id: randomId(),
    text,
    input: [...skillInputs, ...fileInputs, ...imageInputs],
    createdAt: Date.now(),
  }
  state.messageQueues[key] = [...queue, message]
  if (!queue.length) {
    state.pausedMessageQueues.delete(key)
    state.messageQueueErrors.delete(key)
  }
  try {
    await persistMessageQueue(key)
  } catch (error) {
    state.messageQueues[key] = queue
    if (wasPaused) state.pausedMessageQueues.add(key)
    else state.pausedMessageQueues.delete(key)
    if (previousError) state.messageQueueErrors.set(key, previousError)
    else state.messageQueueErrors.delete(key)
    showError(error)
    renderComposerState()
    return
  }
  setComposerDraftValue(key, '')
  state.pendingSkills[key] = []
  state.pendingFiles[key] = []
  state.pendingImages[key] = []
  hideComposerMenu()
  renderComposerState()
  toast(t('Message queued'))
}

function openQueuedMessageEditor(id: string) {
  const key = selectedStateKey()
  const message = (state.messageQueues[key] || []).find((entry) => entry.id === id)
  if (!message) return
  editingQueuedMessage = { key, id }
  $('#edit-queued-message-text').value = message.text
  const attachmentCount = message.input.filter((entry) => entry.type !== 'text').length
  $('#edit-queued-message-note').textContent = message.input.some(entry => entry.type === 'image' && entry.marker)
    ? t('Move an image marker to reposition it. Delete the marker to remove the image.')
    : attachmentCount ? t('{count} attachments will be kept.', { count: attachmentCount }) : ''
  $('#edit-queued-message-note').classList.toggle('hidden', !attachmentCount)
  $('#edit-queued-message-dialog').showModal()
  setTimeout(() => $('#edit-queued-message-text').focus(), 30)
}

function closeQueuedMessageEditor() {
  editingQueuedMessage = null
  $('#edit-queued-message-dialog').close()
}

async function saveEditedQueuedMessage(event: { preventDefault(): void }) {
  event.preventDefault()
  if (!editingQueuedMessage) return
  const { key, id } = editingQueuedMessage
  const message = (state.messageQueues[key] || []).find((entry) => entry.id === id)
  if (!message) return closeQueuedMessageEditor()
  const text = $('#edit-queued-message-text').value.trim()
  if (!text && !message.input.length) return
  const previousText = message.text
  const previousInput = message.input
  const edited = locateQueuedImages(text, message.input.filter(entry => entry.type !== 'text'))
  if (!text && !edited.length) return
  message.text = text
  message.input = edited
  try {
    await persistMessageQueue(key)
    closeQueuedMessageEditor()
    if (key === selectedStateKey()) renderComposerState()
  } catch (error) {
    message.text = previousText
    message.input = previousInput
    showError(error)
  }
}

async function deleteQueuedMessage(id: string) {
  const key = selectedStateKey()
  const previous = state.messageQueues[key] || []
  const wasPaused = state.pausedMessageQueues.has(key)
  const previousError = state.messageQueueErrors.get(key)
  state.messageQueues[key] = previous.filter((message) => message.id !== id)
  if (!state.messageQueues[key].length) {
    delete state.messageQueues[key]
    state.pausedMessageQueues.delete(key)
    state.messageQueueErrors.delete(key)
  }
  try { await persistMessageQueue(key) }
  catch (error) {
    state.messageQueues[key] = previous
    if (wasPaused) state.pausedMessageQueues.add(key)
    if (previousError) state.messageQueueErrors.set(key, previousError)
    throw error
  } finally { renderComposerState() }
}

function resumeSelectedMessageQueue() {
  const key = selectedStateKey()
  state.pausedMessageQueues.delete(key)
  state.messageQueueErrors.delete(key)
  renderComposerState()
  runNextQueuedMessage(sessionRefFromKey(key)).catch((error) => console.error('Queue resume failed', error))
}

async function interruptTurn() {
  if (!state.selectedId || !state.model.activeTurnId) return
  const ref = { backend: state.backend, id: state.selectedId }
  const turnId = state.model.activeTurnId
  pauseMessageQueue(ref)
  try {
    await rpc('turn/interrupt', { threadId: ref.id, turnId })
    toast('Requested interruption of the current turn')
  } catch (error) {
    if (isCodexBackend(ref.backend) && isMissingActiveTurnError(error)
      && await services.recoverMissingActiveTurn(ref, turnId)) return
    showError(error)
  }
}
return { handleContinueAction, quickSendContinueMessage, composerHasPendingContent, draftContinueMessage, draftContinueWithOllama, draftContinueWithSessionModel, ensureContinuationBackend, queueComposerMessage, openQueuedMessageEditor, closeQueuedMessageEditor, saveEditedQueuedMessage, deleteQueuedMessage, resumeSelectedMessageQueue, interruptTurn }
}
