import type { CatalogModel, ModelReference } from './session-types.mjs'

function modelId(value: ModelReference | undefined) {
  if (typeof value === 'string') return value.trim()
  return String(value?.model || value?.id || value?.modelID || '').trim()
}

export function selectedCatalogModel(
  models: readonly CatalogModel[] | null | undefined,
  overrideModel: ModelReference = '',
  sessionModel: ModelReference = '',
) {
  const catalog = Array.isArray(models) ? models : []
  const selectedId = modelId(overrideModel) || modelId(sessionModel)
  return catalog.find((model) => modelId(model) === selectedId)
    || (!selectedId ? catalog.find((model) => model.isDefault) : undefined)
}

// Codex accepts "fast" in config and returns "priority" on the wire.
export function isFastTier(tier: unknown) {
  const id = String(tier || '').trim().toLowerCase()
  return id === 'priority' || id === 'fast'
}

export function modelSupportsFast(model: CatalogModel | null | undefined) {
  const serviceTiers = Array.isArray(model?.serviceTiers)
    ? model.serviceTiers.map((tier) => String(tier?.id || '').trim().toLowerCase())
    : []
  const legacyTiers = Array.isArray(model?.additionalSpeedTiers)
    ? model.additionalSpeedTiers.map((tier) => String(tier || '').trim().toLowerCase())
    : []
  return [...serviceTiers, ...legacyTiers].some(isFastTier)
}

// Runtime observations must survive catalog refreshes, but must never become
// persisted overrides or be sent back with every turn.
export class SessionServiceTiers {
  private readonly tiers = new Map<string, string>()

  observe(backend: string, id: unknown, tier: unknown) {
    if (typeof id !== 'string' || !id || (tier !== null && typeof tier !== 'string')) return
    const key = `${backend}:${id}`
    // A null response explicitly clears a previous tier. An omitted field
    // (e.g. thread/read) has no information about the active settings.
    const next = effectiveServiceTier('', tier)
    if (this.tiers.get(key) === next) return
    this.tiers.set(key, next)
    return key
  }

  observeResponse(backend: string, result?: { thread?: { id?: string; ephemeral?: boolean }; serviceTier?: unknown } | null) {
    if (result?.thread?.ephemeral) return
    return this.observe(backend, result?.thread?.id, result?.serviceTier)
  }

  get(key: string) { return this.tiers.get(key) }
  delete(key: string) { this.tiers.delete(key) }
  clearBackend(backend: string) {
    for (const key of this.tiers.keys()) if (key.startsWith(`${backend}:`)) this.tiers.delete(key)
  }
}

export function effectiveServiceTier(overrideServiceTier: unknown, sessionServiceTier: unknown) {
  return String(overrideServiceTier || sessionServiceTier || 'default').trim().toLowerCase() || 'default'
}

export function resolveFastMode({
  models = [],
  overrideModel = '',
  sessionModel = '',
  overrideServiceTier = '',
  sessionServiceTier = '',
}: {
  models?: readonly CatalogModel[]
  overrideModel?: ModelReference
  sessionModel?: ModelReference
  overrideServiceTier?: unknown
  sessionServiceTier?: unknown
} = {}) {
  const selectedModel = selectedCatalogModel(models, overrideModel, sessionModel)
  const serviceTier = effectiveServiceTier(overrideServiceTier, sessionServiceTier)
  const supported = modelSupportsFast(selectedModel)
  const hasTierCatalog = Array.isArray(selectedModel?.serviceTiers) || Array.isArray(selectedModel?.additionalSpeedTiers)
  return {
    model: modelId(overrideModel) || modelId(sessionModel) || modelId(selectedModel),
    selectedModel,
    supported,
    enabled: isFastTier(serviceTier) && (supported || !hasTierCatalog),
    serviceTier,
  }
}
