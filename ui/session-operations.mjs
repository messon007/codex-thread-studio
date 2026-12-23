// Generated from ui-src; run npm run build:ui. Do not edit.
import { createCodexViewModel, hydrateCodexThread } from './codex-native.mjs';
import { threadForkParams } from './thread-fork.mjs';
const messageOf = (error) => error instanceof Error ? error.message : String(error);
// The regular sidebar omits empty forks and attached side chats. A server
// without the attached filter may silently return its ordinary catalog.
export async function findDeleteDependencies(threadId, sources, signal) {
    const attached = async () => {
        const names = new Map();
        let cursor = null;
        for (let i = 0; i < 5 && !signal.aborted; i++) {
            const page = await sources.attached(cursor);
            for (const thread of page.data) {
                if (thread.attachedToThreadId === threadId && thread.id && thread.id !== threadId) {
                    names.set(thread.id, thread.name || '');
                }
            }
            if (!page.nextCursor || cursor === page.nextCursor || !names.size)
                break;
            cursor = page.nextCursor;
        }
        return names;
    };
    const [local, chats] = await Promise.all([
        sources.local().catch(() => null),
        attached().catch(() => new Map()),
    ]);
    const rows = new Map();
    for (const id of local?.ids || [])
        rows.set(id, chats.get(id) || '');
    // Attachment alone does not prove a history reference. Only supplement
    // incomplete results, with a separate label and no suggested deletion order.
    const partial = !local || local.partial || !rows.size;
    if (partial)
        for (const [id, name] of chats)
            rows.set(id, name);
    return { rows, partial };
}
export function createSessionOperations(state, services) {
    const { $, t, confirm, rpc, selectedStateKey, selectedThread, currentBackend, backendDescriptor, isCodexBackend, isArchivedPreview, defaultTurnOptions, switchBackend, waitFor, rememberStartedThread, forgetStartedThread, hydrateOpenCodeModelMetadata, cacheThreadModel, sessionDispatch, selectThread, connectionReady, freshThreadModel, reportSessionLifecycle, scheduleStartedThreadCatalogConfirmation, threadForRef, closeNewThreadDialog, closeRenameThreadDialog, persistSessionTurnOptions, persistSessionPin, deletePersistedSessionState, discardComposerSessionState, invalidateThreadModel, sessionManagement, persistPreferences, loadThreads, renderThreadList, renderWorkspace, renderTranscript, toast, showError } = services;
    function mergeThreadIntoCatalog(backend, incoming) {
        if (!incoming?.id)
            return;
        const catalog = state.threadsByBackend[backend] || (state.threadsByBackend[backend] = []);
        const metadata = { ...incoming, turns: undefined };
        const index = catalog.findIndex((thread) => thread.id === incoming.id);
        if (index >= 0)
            catalog[index] = { ...catalog[index], ...metadata };
        else
            catalog.unshift(metadata);
        if (backend === state.backend)
            state.threads = catalog;
    }
    function activateStartedThread(backend, thread, { operation = 'new' } = {}) {
        if (!thread?.id)
            throw new Error(t('The backend created a session without an ID.'));
        if (backend !== state.backend || !state.ready) {
            throw new Error(t('The new session backend changed before Studio could open it.'));
        }
        rememberStartedThread(backend, thread, operation);
        const model = createCodexViewModel();
        hydrateCodexThread(model, thread);
        if (backend === 'opencode')
            hydrateOpenCodeModelMetadata(thread, model, true);
        model.historyComplete = true;
        cacheThreadModel(backend, thread.id, model);
        // thread/start and thread/fork already leave the returned thread active in
        // this App Server process. A redundant thread/resume can fail for a blank
        // thread that has not reached the state database yet.
        sessionDispatch.markPrepared({ backend, id: thread.id });
        renderThreadList();
        const selection = selectThread(thread.id, { force: true, backend });
        connectionReady();
        const selected = state.selectedId === thread.id && selectedThread()?.id === thread.id;
        reportSessionLifecycle('selected', {
            backend,
            threadId: thread.id,
            operation,
            selected,
            cached: Boolean(freshThreadModel(backend, thread.id)),
        });
        if (!selected) {
            return Promise.reject(new Error(t('Studio created the session but could not select it.')));
        }
        scheduleStartedThreadCatalogConfirmation(backend, thread.id);
        return selection.then(() => {
            reportSessionLifecycle('ready', {
                backend,
                threadId: thread.id,
                operation,
                selected: state.backend === backend && state.selectedId === thread.id,
                catalogContains: Boolean(threadForRef({ backend, id: thread.id })),
            });
            return thread.id;
        }).catch((error) => {
            reportSessionLifecycle('activation-failed', {
                backend,
                threadId: thread.id,
                operation,
                error: messageOf(error),
            });
            throw error;
        });
    }
    async function renameSelectedThread(event) {
        event.preventDefault();
        const threadId = state.selectedId;
        const name = $('#rename-thread-name').value.trim();
        const errorBox = $('#rename-thread-error');
        if (!threadId || !name)
            return;
        errorBox.classList.add('hidden');
        try {
            await rpc('thread/name/set', { threadId, name });
            const thread = state.threads.find((candidate) => candidate.id === threadId);
            if (thread)
                thread.name = name;
            closeRenameThreadDialog();
            renderThreadList();
            renderWorkspace();
            toast('Session name saved');
        }
        catch (error) {
            errorBox.textContent = messageOf(error);
            errorBox.classList.remove('hidden');
        }
    }
    async function createThread(event) {
        event.preventDefault();
        const button = $('#create-thread');
        const errorBox = $('#new-thread-error');
        let createdThreadId = '';
        button.disabled = true;
        errorBox.classList.add('hidden');
        const backend = $('#new-thread-backend').value;
        const name = $('#new-thread-name').value.trim();
        const cwd = $('#new-thread-cwd').value.trim();
        if (state.hostPlatform === 'windows' && !cwd.startsWith('/')) {
            errorBox.textContent = t('The Windows client requires an absolute Linux path inside WSL.');
            errorBox.classList.remove('hidden');
            button.disabled = false;
            return;
        }
        const params = {
            cwd,
            ...(isCodexBackend(backend) ? {
                approvalPolicy: $('#new-thread-approval').value,
                sandbox: $('#new-thread-sandbox').value,
            } : {}),
        };
        const model = $('#new-thread-model').value.trim();
        const supportedModels = state.backendModels[backend].map((entry) => entry.model || entry.id).filter(Boolean);
        if (model && supportedModels.length && !supportedModels.includes(model)) {
            errorBox.textContent = `${model} is not in the current ${backendDescriptor(backend).name} model catalog.`;
            errorBox.classList.remove('hidden');
            button.disabled = false;
            return;
        }
        if (model)
            params.model = model;
        try {
            if (backend !== state.backend) {
                await switchBackend(backend);
                await waitFor(() => state.backend === backend && state.ready, 15_000);
            }
            const result = await rpc('thread/start', params);
            if (!result?.thread?.id)
                throw new Error(t('The backend created a session without an ID.'));
            createdThreadId = result.thread.id;
            const startedThread = name ? { ...result.thread, name } : result.thread;
            if (model) {
                const key = selectedStateKey(createdThreadId, backend);
                state.turnOptions[key] = { ...defaultTurnOptions(backend), model };
            }
            const activation = activateStartedThread(backend, startedThread);
            closeNewThreadDialog();
            $('#new-thread-form').reset();
            await Promise.all([
                activation,
                model ? persistSessionTurnOptions(selectedStateKey(createdThreadId, backend)) : null,
                name ? rpc('thread/name/set', { threadId: createdThreadId, name }) : null,
            ]);
            toast(t('{backend} session created', { backend: backendDescriptor(backend).name }));
        }
        catch (error) {
            reportSessionLifecycle('create-failed', {
                backend,
                threadId: createdThreadId,
                error: messageOf(error),
            });
            if (createdThreadId)
                showError(error);
            else {
                errorBox.textContent = messageOf(error);
                errorBox.classList.remove('hidden');
            }
        }
        finally {
            button.disabled = false;
        }
    }
    async function forkThread(lastTurnId = null, trigger = null) {
        const sourceThreadId = state.selectedId;
        const sourceBackend = state.backend;
        const sourceOptions = { ...(state.turnOptions[selectedStateKey(sourceThreadId, sourceBackend)] || {}) };
        if (!sourceThreadId || isArchivedPreview())
            return;
        if (trigger) {
            trigger.disabled = true;
            trigger.classList.add('busy');
        }
        try {
            const result = await rpc('thread/fork', threadForkParams(sourceThreadId, lastTurnId));
            if (!result?.thread?.id)
                throw new Error(t('The backend created a session without an ID.'));
            const forkKey = selectedStateKey(result.thread.id, sourceBackend);
            if (sourceOptions.model || sourceOptions.effort) {
                state.turnOptions[forkKey] = sourceOptions;
            }
            await Promise.all([
                activateStartedThread(sourceBackend, result.thread, { operation: lastTurnId ? 'fork-turn' : 'fork' }),
                sourceOptions.model || sourceOptions.effort ? persistSessionTurnOptions(forkKey) : null,
            ]);
            toast(t(lastTurnId ? 'Created a {backend} session fork from this turn' : '{backend} session fork created', { backend: currentBackend().name }));
        }
        catch (error) {
            showError(error);
            if (trigger?.isConnected) {
                trigger.disabled = false;
                trigger.classList.remove('busy');
            }
        }
    }
    async function archiveSelectedThread() {
        if (!state.selectedId || !confirm(t('Archive the current Codex session?')))
            return;
        const threadId = state.selectedId;
        const key = selectedStateKey(threadId, state.backend);
        try {
            await rpc('thread/archive', { threadId });
            forgetStartedThread(state.backend, threadId, 'archived');
            if (state.pinnedSessions.delete(key)) {
                persistSessionPin(key, false).catch(showError);
            }
            discardComposerSessionState(state.backend, threadId);
            invalidateThreadModel(state.backend, threadId);
            state.selectedId = null;
            state.selectedByBackend[state.backend] = null;
            state.model = createCodexViewModel();
            sessionManagement.archive.markStale();
            persistPreferences();
            await loadThreads();
            toast('Session archived');
        }
        catch (error) {
            showError(error);
        }
    }
    async function deleteSelectedThread() {
        if (!state.selectedId || !confirm(t('Permanently delete this Codex session and its stored history? This cannot be undone.')))
            return;
        const threadId = state.selectedId;
        const backend = state.backend;
        const archived = isArchivedPreview();
        try {
            await rpc('thread/delete', { threadId });
        }
        catch (error) {
            services.showDeleteError(backend, threadId, error);
            return;
        }
        try {
            forgetStartedThread(backend, threadId, 'deleted');
            invalidateThreadModel(backend, threadId);
            const deletedKey = `${backend}:${threadId}`;
            state.pinnedSessions.delete(deletedKey);
            delete state.annotationDrafts[deletedKey];
            delete state.annotationAdditional[deletedKey];
            delete state.openingMessages[deletedKey];
            delete state.turnOptions[deletedKey];
            delete state.messageQueues[deletedKey];
            state.pausedMessageQueues.delete(deletedKey);
            state.messageQueueErrors.delete(deletedKey);
            deletePersistedSessionState(deletedKey);
            discardComposerSessionState(backend, threadId);
            if (state.backend === backend && state.selectedId === threadId) {
                state.selectedId = null;
                state.model = createCodexViewModel();
            }
            if (!archived && state.selectedByBackend[backend] === threadId)
                state.selectedByBackend[backend] = null;
            if (archived) {
                sessionManagement.archive.remove(backend, threadId);
            }
            persistPreferences();
            if (archived) {
                renderThreadList();
                renderWorkspace();
                renderTranscript();
            }
            else
                await loadThreads();
            toast('Session deleted');
        }
        catch (error) {
            showError(error);
        }
    }
    return { mergeThreadIntoCatalog, activateStartedThread, renameSelectedThread, createThread, forkThread, archiveSelectedThread, deleteSelectedThread };
}
