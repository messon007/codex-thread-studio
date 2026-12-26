import test from 'node:test'
import assert from 'node:assert/strict'
import { setImmediate } from 'node:timers/promises'
import { chatImagePath, createChatImages } from './chat-images.mjs'

test('chat image paths follow Markdown links and exclude unrelated schemes and network paths', () => {
  assert.equal(chatImagePath('./opengl_triangle/triangle.png'), 'opengl_triangle/triangle.png')
  assert.equal(chatImagePath('./a%20b/RIGHT.PNG?v=1'), 'a b/RIGHT.PNG')
  assert.equal(chatImagePath('/tmp/a.jpg'), '/tmp/a.jpg')
  assert.equal(chatImagePath('C:/project/a.webp'), 'C:/project/a.webp')
  for (const source of ['https://example.org/a.png', '//example.org/a.png', '%2F%2Fhost/a.png',
    'data:image/png;base64,AAAA', 'file:///root/a.png', 'javascript:x.png', 'a%00.png', './doc.md', '']) {
    assert.equal(chatImagePath(source), null, source)
  }
})

function fixture(t, request) {
  let intersect
  const original = globalThis.IntersectionObserver
  globalThis.IntersectionObserver = class {
    constructor(callback) { intersect = callback }
    observe() {}
    unobserve() {}
  }
  t.after(() => { globalThis.IntersectionObserver = original })
  const images = createChatImages(request)
  const mount = (root) => {
    const image = { dataset: { chatImage: 'triangle.png' }, alt: 'Triangle', isConnected: true,
      replaceWith(text) { this.fallback = text } }
    images.observe(image, root)
    return image
  }
  const show = (...list) => intersect(list.map(target => ({ target, isIntersecting: true })))
  const remove = image => {
    image.isConnected = false
    images.detach(image)
  }
  return { mount, show, remove }
}

test('chat images resolve per source session, start on visibility and revoke detached blob URLs', async t => {
  const calls = []
  const { mount, show, remove } = fixture(t, async (url, init) => {
    calls.push([url, JSON.parse(init.body)])
    return { ok: true, blob: async () => new Blob(['png'], { type: 'image/png' }) }
  })
  const first = mount('/one')
  const second = mount('/two')
  assert.equal(calls.length, 0)
  show(first, second)
  await setImmediate()
  assert.deepEqual(calls, ['/one', '/two'].map(root => ['/studio/review-image', { root, path: 'triangle.png' }]))
  assert.notEqual(first.src, second.src)
  assert.ok(URL.canParse(first.src))
  remove(first)
  await assert.rejects(fetch(first.src))
  assert.equal(await (await fetch(second.src)).text(), 'png')
  remove(second)
})

test('a missing image shows alt text and discarded turns cancel in-flight and queued loads', async t => {
  const pending = []
  const { mount, show, remove } = fixture(t, (_, init) => new Promise(resolve => {
    pending.push({ signal: init.signal, resolve })
  }))
  const list = Array.from({length: 6}, () => mount('/one'))
  show(...list)
  assert.equal(pending.length, 4)
  remove(list[0])
  remove(list[5])
  assert.equal(pending[0].signal.aborted, true)
  pending[0].resolve(new Response('stale'))
  pending[1].resolve(new Response('', { status: 404 }))
  await setImmediate()
  assert.equal(pending.length, 5)
  assert.equal(list[0].src, undefined)
  assert.equal(list[1].fallback, 'Triangle')
  for (const entry of pending.slice(2)) entry.resolve(new Response('', { status: 403 }))
  await setImmediate()
  assert.equal(list[5].src, undefined)
})
