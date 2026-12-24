import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

import {
  MAX_COMPOSER_IMAGE_TOTAL_BYTES,
  composerImageInputs,
  detectComposerImageMime,
  formatImageSize,
  imageEditRange,
  insertComposerImages,
  orderedComposerInput,
  openCodeImagePart,
  pastedComposerImages,
  prepareComposerImage,
  rebaseImagePositions,
  safeImageUrl,
  userImagesFromContent,
} from './composer-images.mjs'

const PNG = Uint8Array.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0])
const appSource = readFileSync(new URL('./app.js', import.meta.url), 'utf8')
const htmlSource = readFileSync(new URL('./index.html', import.meta.url), 'utf8')
const styleSource = readFileSync(new URL('./styles.css', import.meta.url), 'utf8')

test('numbered markers use textarea offsets and do not capture literal labels', () => {
  const original = '  原图🙂[Image #1]末尾'
  const first = { id: 'a', url: 'data:image/png;base64,AAAA' }
  const second = { id: 'b', url: 'data:image/png;base64,BBBB' }
  const a = insertComposerImages(original, original.length - 2, [], [first])
  assert.equal(a.insertion, '[Image #2]')
  const value = original.slice(0, a.at) + a.insertion + original.slice(a.at)
  const b = insertComposerImages(value, 6, a.images, [second])
  const draft = value.slice(0, b.at) + b.insertion + value.slice(b.at)
  assert.equal(draft, '  原图🙂[Image #3][Image #1][Image #2]末尾')
  assert.deepEqual(b.images.map(i => i.id), ['b', 'a'])
  assert.deepEqual(orderedComposerInput(draft.trim(), composerImageInputs(b.images, draft)), [
    { type: 'text', text: '原图🙂' }, { type: 'image', url: second.url },
    { type: 'text', text: '[Image #1]' }, { type: 'image', url: first.url }, { type: 'text', text: '末尾' },
  ])
})

test('adjacent image markers are atomic for editing and deletion', () => {
  const { images, insertion } = insertComposerImages('xy', 1, [], [{ id: 'a' }, { id: 'b' }])
  assert.equal(insertion, '[Image #1][Image #2]')
  assert.deepEqual(imageEditRange(images, 11, 11, 'deleteContentBackward'), { start: 1, end: 11 })
  assert.deepEqual(imageEditRange(images, 11, 11, 'deleteContentForward'), { start: 11, end: 21 })
  assert.deepEqual(imageEditRange(images, 6, 6, 'insertText'), { start: 11, end: 11 })
  assert.deepEqual(imageEditRange(images, 3, 15, 'insertText'), { start: 1, end: 21 })
  const remaining = rebaseImagePositions(images, 'x' + insertion + 'y', 'x[Image #2]y', 1)
  assert.deepEqual(remaining, [{ id: 'b', marker: '[Image #2]', offset: 1 }])
  assert.deepEqual(rebaseImagePositions(remaining, 'x[Image #2]y', 'xy'), [])
})

function pasteEvent(data = {}) {
  return {
    isTrusted: true,
    defaultPrevented: false,
    clipboardData: { files: [], items: [], types: [], ...data },
    preventDefault() { this.defaultPrevented = true },
  }
}

test('empty WebKit paste reads one supported representation per screenshot during the gesture', async () => {
  const event = pasteEvent()
  const png = new Blob([PNG], { type: 'image/png' })
  const reads = []
  const pending = pastedComposerImages(event, {
    async read() {
      reads.push('read')
      return [
        { types: ['text/plain'], getType: assert.fail },
        { types: ['image/tiff', 'image/png', 'image/jpeg'], async getType(type) { reads.push(type); return png } },
      ]
    },
  })
  assert.equal(event.defaultPrevented, true)
  assert.deepEqual(reads, ['read'])
  const files = await pending
  assert.deepEqual(reads, ['read', 'image/png'])
  assert.deepEqual(files, [png])
  const image = await prepareComposerImage(files[0])
  assert.equal(image.name, 'image.png')
  assert.equal(composerImageInputs([image])[0].type, 'image')
})

test('file and item paste paths attach once without requesting clipboard access', async () => {
  const png = new Blob([PNG], { type: 'image/png' })
  const item = { kind: 'file', type: png.type, getAsFile: () => png }
  for (const files of [[png], []]) {
    const event = pasteEvent({ types: ['Files'], files, items: [item] })
    assert.deepEqual(await pastedComposerImages(event, { read: assert.fail }), [png])
    assert.equal(event.defaultPrevented, true)
  }
})

test('ordinary text, unrelated files and synthetic events never trigger clipboard reads', async () => {
  for (const event of [
    pasteEvent({ types: ['text/plain', 'text/html'] }),
    pasteEvent({ files: [{ type: 'application/pdf' }] }),
    { ...pasteEvent(), isTrusted: false },
  ]) {
    assert.deepEqual(await pastedComposerImages(event, { read: assert.fail }), [])
    assert.equal(event.defaultPrevented, false)
  }
  const event = pasteEvent()
  assert.deepEqual(await pastedComposerImages(event, undefined), [])
  assert.equal(event.defaultPrevented, false)
  await assert.rejects(pastedComposerImages(event, { async read() { throw new Error('denied') } }), /denied/u)
})

test('detects supported image formats by signature instead of file extension', () => {
  assert.equal(MAX_COMPOSER_IMAGE_TOTAL_BYTES, 20 * 1024 * 1024)
  assert.equal(detectComposerImageMime(PNG), 'image/png')
  assert.equal(detectComposerImageMime(Uint8Array.from([0xff, 0xd8, 0xff, 0xe0])), 'image/jpeg')
  assert.equal(detectComposerImageMime(new TextEncoder().encode('GIF89a')), 'image/gif')
  assert.equal(detectComposerImageMime(new TextEncoder().encode('not an image')), '')
})

test('prepares browser files as structured image input', async () => {
  const image = await prepareComposerImage({ name: 'screen.fake', size: PNG.length, async arrayBuffer() { return PNG.buffer } }, 'image-1')
  assert.equal(image.id, 'image-1')
  assert.equal(image.name, 'screen.fake')
  assert.equal(image.mime, 'image/png')
  assert.match(image.url, /^data:image\/png;base64,/u)
  assert.deepEqual(composerImageInputs([image]), [{ type: 'image', url: image.url }])
})

test('rejects unsupported and oversized attachments', async () => {
  await assert.rejects(() => prepareComposerImage({ name: 'note.svg', size: 4, async arrayBuffer() { return new TextEncoder().encode('<svg').buffer } }), /Only PNG/u)
  await assert.rejects(() => prepareComposerImage({ name: 'large.png', size: 10 * 1024 * 1024 + 1, async arrayBuffer() { return PNG.buffer } }), /10 MiB/u)
})

test('maps image data to OpenCode file parts and historical previews', () => {
  const url = 'data:image/png;base64,iVBORw0KGgo='
  assert.deepEqual(openCodeImagePart({ type: 'image', url }, 1), {
    type: 'file', mime: 'image/png', filename: 'image-2.png', url,
  })
  assert.deepEqual(userImagesFromContent([{ type: 'text', text: 'look' }, { type: 'image', url }, { type: 'localImage', path: '/tmp/example.jpg' }]), [
    { kind: 'url', source: url, label: 'Attached image' },
    { kind: 'local', source: '/tmp/example.jpg', label: 'example.jpg' },
  ])
  assert.equal(safeImageUrl('javascript:alert(1)'), false)
  assert.equal(formatImageSize(1536), '2 KiB')
})

test('composer exposes one consistent image attachment surface', () => {
  assert.match(htmlSource, /id="composer-add-image"[\s\S]*id="composer-model"/u)
  assert.match(htmlSource, /id="composer-image-input"[^>]+multiple/u)
  assert.match(appSource, /addEventListener\('paste', handleComposerImagePaste\)/u)
  assert.match(appSource, /addEventListener\('drop', handleComposerImageDrop\)/u)
  assert.match(readFileSync(new URL('../ui-src/submission-controller.mts', import.meta.url), 'utf8'), /threadRouter\.startTurn\(text, imageInputs\)/u)
  assert.match(styleSource, /\.composer-icon-button \{ width: 27px; height: 27px;/u)
})
