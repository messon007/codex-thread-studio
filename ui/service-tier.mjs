// Generated from ui-src; run npm run build:ui. Do not edit.
function modelId(value) {
    if (typeof value === 'string')
        return value.trim();
    return String(value?.model || value?.id || value?.modelID || '').trim();
}
export function selectedCatalogModel(models, overrideModel = '', sessionModel = '') {
    const catalog = Array.isArray(models) ? models : [];
    const selectedId = modelId(overrideModel) || modelId(sessionModel);
    return catalog.find((model) => modelId(model) === selectedId)
        || (!selectedId ? catalog.find((model) => model.isDefault) : undefined);
}
// Codex accepts "fast" in config and returns "priority" on the wire.
export function isFastTier(tier) {
    const id = String(tier || '').trim().toLowerCase();
    return id === 'priority' || id === 'fast';
}
export function modelSupportsFast(model) {
    const serviceTiers = Array.isArray(model?.serviceTiers)
        ? model.serviceTiers.map((tier) => String(tier?.id || '').trim().toLowerCase())
        : [];
    const legacyTiers = Array.isArray(model?.additionalSpeedTiers)
        ? model.additionalSpeedTiers.map((tier) => String(tier || '').trim().toLowerCase())
        : [];
    return [...serviceTiers, ...legacyTiers].some(isFastTier);
}
// Runtime observations must survive catalog refreshes, but must never become
// persisted overrides or be sent back with every turn.
export class SessionServiceTiers {
    tiers = new Map();
    observe(backend, id, tier) {
        if (typeof id !== 'string' || !id || (tier !== null && typeof tier !== 'string'))
            return;
        const key = `${backend}:${id}`;
        // A null response explicitly clears a previous tier. An omitted field
        // (e.g. thread/read) has no information about the active settings.
        const next = effectiveServiceTier('', tier);
        if (this.tiers.get(key) === next)
            return;
        this.tiers.set(key, next);
        return key;
    }
    observeResponse(backend, result) {
        if (result?.thread?.ephemeral)
            return;
        return this.observe(backend, result?.thread?.id, result?.serviceTier);
    }
    get(key) { return this.tiers.get(key); }
    delete(key) { this.tiers.delete(key); }
    clearBackend(backend) {
        for (const key of this.tiers.keys())
            if (key.startsWith(`${backend}:`))
                this.tiers.delete(key);
    }
}
export function effectiveServiceTier(overrideServiceTier, sessionServiceTier) {
    return String(overrideServiceTier || sessionServiceTier || 'default').trim().toLowerCase() || 'default';
}
export function resolveFastMode({ models = [], overrideModel = '', sessionModel = '', overrideServiceTier = '', sessionServiceTier = '', } = {}) {
    const selectedModel = selectedCatalogModel(models, overrideModel, sessionModel);
    const serviceTier = effectiveServiceTier(overrideServiceTier, sessionServiceTier);
    const supported = modelSupportsFast(selectedModel);
    const hasTierCatalog = Array.isArray(selectedModel?.serviceTiers) || Array.isArray(selectedModel?.additionalSpeedTiers);
    return {
        model: modelId(overrideModel) || modelId(sessionModel) || modelId(selectedModel),
        selectedModel,
        supported,
        enabled: isFastTier(serviceTier) && (supported || !hasTierCatalog),
        serviceTier,
    };
}
