import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { SLASH_COMMANDS } from './composer-tools.mjs'
import { effectiveServiceTier, modelSupportsFast, resolveFastMode, selectedCatalogModel, SessionServiceTiers } from './service-tier.mjs'

const models = [
  { id: 'standard', model: 'standard', isDefault: true, serviceTiers: [] },
  { id: 'fast-model', model: 'fast-model', serviceTiers: [{ id: 'fast', name: 'Fast', description: 'Priority processing' }] },
  { id: 'legacy-fast', model: 'legacy-fast', additionalSpeedTiers: ['fast'] },
]

test('Fast availability follows the selected model catalog entry', () => {
  assert.equal(selectedCatalogModel(models, '', '')?.model, 'standard')
  assert.equal(selectedCatalogModel(models, 'fast-model', '')?.model, 'fast-model')
  assert.equal(modelSupportsFast(models[0]), false)
  assert.equal(modelSupportsFast(models[1]), true)
  assert.equal(modelSupportsFast(models[2]), true)
})

test('session override wins over the thread service tier', () => {
  assert.equal(effectiveServiceTier('', 'fast'), 'fast')
  assert.equal(effectiveServiceTier('default', 'fast'), 'default')
  assert.deepEqual(resolveFastMode({
    models,
    overrideModel: 'fast-model',
    overrideServiceTier: 'fast',
    sessionServiceTier: 'default',
  }), {
    model: 'fast-model',
    selectedModel: models[1],
    supported: true,
    enabled: true,
    serviceTier: 'fast',
  })
})

test('Codex returns priority at the top level for Fast, including catalogs without legacy tiers', () => {
  const tiers = new SessionServiceTiers()
  const response = { thread: { id: 'a', model: 'current' }, serviceTier: 'priority' }
  const current = { model: 'current', serviceTiers: [{ id: 'priority', name: 'Fast' }] }
  assert.equal(tiers.observeResponse('codex', response), 'codex:a')
  const settings = { models: [current], sessionModel: 'current', sessionServiceTier: tiers.get('codex:a') }
  assert.equal(resolveFastMode(settings).supported, true)
  assert.equal(resolveFastMode(settings).enabled, true)
  assert.equal(resolveFastMode({ ...settings, overrideServiceTier: 'default' }).enabled, false)
  assert.equal(resolveFastMode({ ...settings, models: [] }).enabled, true)
  assert.equal(resolveFastMode({ ...settings, models, overrideModel: 'standard' }).enabled, false)
  assert.equal(resolveFastMode({ ...settings, sessionServiceTier: 'flex' }).enabled, false)
  assert.equal(resolveFastMode({ ...settings, sessionServiceTier: null }).enabled, false)
  assert.equal(Object.hasOwn(response.thread, 'serviceTier'), false)
})

test('missing metadata preserves a runtime tier, explicit null clears it, and scopes never leak', () => {
  const tiers = new SessionServiceTiers()
  tiers.observeResponse('codex', { thread: { id: 'a' }, serviceTier: 'fast' })
  tiers.observeResponse('codex', { thread: { id: 'a' } })
  tiers.observeResponse('codex', { thread: { id: 'b', ephemeral: true }, serviceTier: 'priority' })
  assert.equal(tiers.get('codex:a'), 'fast')
  assert.equal(tiers.get('codex:b'), undefined)
  assert.equal(tiers.get('custom:a'), undefined)
  tiers.observe('custom', 'a', 'priority')
  tiers.observe('codex', 'a', null)
  assert.equal(tiers.get('codex:a'), 'default')
  tiers.observe('codex', 'a', 'priority')
  assert.equal(tiers.get('codex:a'), 'priority')
  tiers.observeResponse('codex', { thread: { id: 'a' }, serviceTier: null })
  assert.equal(tiers.get('codex:a'), 'default')
  tiers.clearBackend('codex')
  assert.equal(tiers.get('codex:a'), undefined)
  assert.equal(tiers.get('custom:a'), 'priority')
  tiers.delete('custom:a')
  assert.equal(tiers.get('custom:a'), undefined)
})

test('Composer exposes the Fast command and visible active-state badge', () => {
  const app = readFileSync(new URL('./app.js', import.meta.url), 'utf8')
  const html = readFileSync(new URL('./index.html', import.meta.url), 'utf8')
  assert.equal(SLASH_COMMANDS.find((command) => command.name === 'fast')?.action, 'fast')
  assert.match(app, /fast: toggleFastMode/u)
  assert.match(app, /serviceTier/u)
  assert.match(html, /id="composer-model-fast"/u)
})
