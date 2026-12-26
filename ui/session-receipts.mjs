// Generated from ui-src; run npm run build:ui. Do not edit.
// A list/read snapshot may arrive after a live update. Revisions are opaque,
// so compare the request's local generation, never the revision strings.
export class SessionReceipts {
    save;
    unread = new Map();
    native = new Map();
    changed = new Map();
    lastCompletion = new Map();
    generation = 0;
    constructor(save) {
        this.save = save;
    }
    restore(results) {
        for (const [key, result] of Object.entries(results)) {
            if (result?.turnId && result.since > 0) {
                this.unread.set(key, result);
                this.lastCompletion.set(key, result);
            }
        }
    }
    get(key) { return this.unread.get(key); }
    observe(key, state, since, generation = this.generation) {
        if (!state?.revision || generation < (this.changed.get(key) || 0))
            return false;
        if (this.native.get(key) === state.revision)
            return false;
        const previous = this.get(key);
        if (previous && !previous.revision)
            this.save(key, previous, true);
        if (!state.firstUnread)
            this.lastCompletion.delete(key);
        this.native.set(key, state.revision);
        this.changed.set(key, ++this.generation);
        if (state.firstUnread) {
            this.unread.set(key, {
                turnId: state.firstUnread.type === 'turn' ? state.firstUnread.turnId : '',
                since: previous?.since || since || Date.now(),
                revision: state.revision,
                failed: this.lastCompletion.get(key)?.failed || false,
            });
        }
        else
            this.unread.delete(key);
        return Boolean(previous || state.firstUnread);
    }
    complete(key, turnId, failed) {
        if (!turnId || this.lastCompletion.get(key)?.turnId === turnId)
            return false;
        this.lastCompletion.set(key, { turnId, failed });
        if (this.native.has(key)) {
            const receipt = this.get(key);
            if (receipt)
                receipt.failed = failed;
            return false;
        }
        const result = { turnId, failed, since: this.get(key)?.since || Date.now() };
        this.unread.set(key, result);
        this.changed.set(key, ++this.generation);
        this.save(key, result, false);
        return true;
    }
    acknowledge(key, viewed, state) {
        if (this.get(key) !== viewed)
            return false;
        if (viewed.revision)
            return state ? this.observe(key, state, Date.now()) : false;
        this.unread.delete(key);
        this.save(key, viewed, true);
        return true;
    }
}
export function hasSessionReply(turn) {
    return Boolean(turn?.items?.some(item => (item.type === 'agentMessage' || item.type === 'plan') && item.phase !== 'commentary' && item.text?.trim()));
}
// Native positions name the *first* unread turn. A "read" operation covers
// the whole revision, including later completions but not a running follow-up.
export function resultToView(turns, receipt, completeHistory) {
    const first = receipt.turnId ? turns.findIndex(turn => turn.id === receipt.turnId) : 0;
    if (first < 0 && (!receipt.revision || completeHistory))
        return null;
    for (let i = turns.length - 1; i >= Math.max(first, 0); i--) {
        const turn = turns[i];
        if (!receipt.revision && turn.id !== receipt.turnId)
            continue;
        if (turn.status === 'failed' || turn.status === 'systemError')
            return turn;
        if (turn.status === 'completed' && (turn.id === receipt.turnId || hasSessionReply(turn) || !receipt.turnId))
            return turn;
    }
    return null;
}
