import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { resolveMarkdownFileLink } from './document-review.mjs'

const source = readFileSync(new URL('./app.js', import.meta.url), 'utf8')
const handlers = source.slice(source.indexOf('function closeResourceLinkMenu('), source.indexOf('async function openSessionResource('))

function fixture(target, { embedded = true, source = null, artifact = null } = {}) {
  const requests = [], pages = [], errors = [], files = [], jumps = []
  const menu = { classList: { add() {}, remove() {} }, style: {}, focus() {}, offsetWidth: 160, offsetHeight: 80 }
  const events = { addEventListener() {}, removeEventListener() {} }
  const state = { key: 'session', artifact }
  const link = {
    dataset: { resourceTarget: target }, isConnected: true,
    closest: selector => selector === '#artifact-content' ? artifact : selector === '#transcript' && artifact ? null : link,
    getBoundingClientRect: () => ({ left: 0, bottom: 0 }),
  }
  const scope = {
    state, resolveMarkdownFileLink, document: events, window: events, innerWidth: 800, innerHeight: 600,
    $: () => menu, closeActionMenus() {}, selectedStateKey: () => state.key,
    threadRouter: { sourceContext: () => source }, selectedThread: () => ({ cwd: '/workspace' }),
    usesEmbeddedBrowser: () => embedded, showError: error => errors.push(error), t: text => text,
    browserRequest: async (url, options) => { requests.push([url, options]); return { url: 'http://127.0.0.1:1234/token/preview.html' } },
    openBrowserUrl: url => pages.push(url),
    preserveTranscriptLayout: callback => callback(),
    openArtifact: (file, { line }) => { files.push(file); pages.push('reader'); if (line) jumps.push(line) },
  }
  const [show, click] = new Function(...Object.keys(scope), handlers + '\nreturn [showResourceLinkMenu, openResourceLink]')(...Object.values(scope))
  let prevented = false
  show({ target: link, clientX: 799, clientY: 599, preventDefault() { prevented = true } })
  const open = () => menu.onclick({ target: { closest: () => ({ id: 'resource-link-open' }) } })
  return { open, click: () => click(link), prevented, menu, state, requests, pages, errors, files, jumps }
}

test('Open link routes local files through the reader with the same context and source location as a click', async () => {
  for (const target of ['readme.md', '/project/paper.pdf', 'src/lib.rs:42:3', 'docs/hello%20world.txt', 'image.png', 'LICENSE']) {
    const options = { source: { thread: { cwd: '/project' }, key: 'session-A' } }
    const f = fixture(target, options)
    assert.ok(f.prevented, target)
    f.open()
    await Promise.resolve()
    const direct = fixture(target, options)
    await direct.click()
    assert.deepEqual(f.files, direct.files)
    assert.deepEqual(f.files[0], { root: '/project', path: resolveMarkdownFileLink(target).path, sourceSessionKey: 'session-A' })
    assert.deepEqual(f.jumps, target.includes('42:3') ? [42] : [])
    assert.deepEqual(f.requests, [])
    assert.deepEqual(f.errors, [])
  }
  const nested = fixture('guide.md', { artifact: { root: '/docs', path: 'part1/index.md' } })
  nested.open()
  assert.equal(nested.files[0].path, 'part1/guide.md')
  const stale = fixture('demo.md')
  stale.state.key = 'other'
  stale.open()
  assert.deepEqual(stale.files, [])
})

test('Open link keeps web and unsupported targets out of the Studio window', async () => {
  assert.equal(fixture('#section').prevented, false)
  const web = fixture('https://example.org/demo.html')
  assert.ok(web.prevented)
  web.open()
  assert.deepEqual(web.pages, ['https://example.org/demo.html'])
  assert.deepEqual(web.requests, [])
  for (const target of ['//example.org/demo.html', 'file:///demo.html', 'bad%zz.md']) {
    const blocked = fixture(target)
    assert.ok(blocked.prevented)
    blocked.open()
    await Promise.resolve()
    assert.equal(blocked.errors.length, 1)
    assert.deepEqual(blocked.pages, [])
  }
})

test('Only Open link on a local HTML file requests an interactive preview', async () => {
  const direct = fixture('demo.html')
  await direct.click()
  assert.deepEqual(direct.pages, ['reader'])
  assert.deepEqual(direct.requests, [])
  const f = fixture('./a%20b.HTM?demo=1#step', { source: { thread: { cwd: '/other' } } })
  assert.ok(f.prevented)
  assert.deepEqual(f.menu.style, { left: '636px', top: '516px' })
  assert.deepEqual(f.requests, [])
  f.open()
  await Promise.resolve()
  assert.deepEqual(f.requests, [['/studio/browser/html', { method: 'POST', body: { root: '/other', path: 'a b.HTM' } }]])
  assert.deepEqual(f.pages, ['http://127.0.0.1:1234/token/preview.html?demo=1#step'])
})

test('HTML links use the reader without a native browser and ignore stale session responses', async () => {
  const remote = fixture('demo.html', { embedded: false })
  remote.open()
  assert.deepEqual(remote.pages, ['reader'])
  assert.deepEqual(remote.requests, [])
  const f = fixture('demo.html', { artifact: { root: '/docs', path: 'lab/index.md' } })
  f.open()
  f.state.key = 'another session'
  await Promise.resolve()
  assert.deepEqual(f.requests[0][1].body, { root: '/docs', path: 'lab/demo.html' })
  assert.deepEqual(f.pages, [])
  const gone = fixture('demo.html', { source: {} })
  gone.open()
  await Promise.resolve()
  assert.equal(gone.errors.length, 1)
  assert.deepEqual(gone.requests, [])
})
