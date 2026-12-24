import type { ReadableImageFile, ImageInput, ComposerImage, ImagePosition } from './composer-image-types.mjs'

export const MAX_COMPOSER_IMAGES = 4
export const MAX_COMPOSER_IMAGE_BYTES = 10 * 1024 * 1024
export const MAX_COMPOSER_IMAGE_TOTAL_BYTES = 20 * 1024 * 1024

const SUPPORTED_IMAGE_MIMES = new Set(['image/png', 'image/jpeg', 'image/webp', 'image/gif'])

export async function pastedComposerImages(event: ClipboardEvent, clipboard: Pick<Clipboard, 'read'> | undefined): Promise<Blob[]> {
  const data = event.clipboardData
  if (!data || event.defaultPrevented) return []
  const files = Array.from(data.files).filter(file => file.type.startsWith('image/'))
  if (!files.length) {
    for (const item of Array.from(data.items)) {
      if (item.kind !== 'file' || !item.type.startsWith('image/')) continue
      const file = item.getAsFile()
      if (file) files.push(file)
    }
  }
  if (files.length) {
    event.preventDefault()
    return files
  }

  // WebKitGTK exposes screenshots as an empty paste event on textareas.
  // Read during the user gesture only. Leave normal text and file pastes alone.
  if (!event.isTrusted || data.types.length || data.items.length || data.files.length || !clipboard?.read) return []
  event.preventDefault()
  const images: Blob[] = []
  for (const item of await clipboard.read()) {
    const type = item.types.find(type => SUPPORTED_IMAGE_MIMES.has(type))
    if (type) images.push(await item.getType(type))
    if (images.length === MAX_COMPOSER_IMAGES) break
  }
  return images
}

export function detectComposerImageMime(value: Uint8Array | ArrayBuffer | ArrayLike<number> | null) {
  const bytes = value instanceof Uint8Array ? value : new Uint8Array(value || [])
  if (startsWith(bytes, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])) return 'image/png'
  if (startsWith(bytes, [0xff, 0xd8, 0xff])) return 'image/jpeg'
  if (ascii(bytes, 0, 6) === 'GIF87a' || ascii(bytes, 0, 6) === 'GIF89a') return 'image/gif'
  if (ascii(bytes, 0, 4) === 'RIFF' && ascii(bytes, 8, 12) === 'WEBP') return 'image/webp'
  return ''
}

export async function prepareComposerImage(file: ReadableImageFile, id = randomImageId()): Promise<ComposerImage> {
  if (!file || typeof file.arrayBuffer !== 'function') throw new Error('The selected item is not a readable image.')
  const size = Number(file.size || 0)
  if (!size) throw new Error('Empty images cannot be attached.')
  if (size > MAX_COMPOSER_IMAGE_BYTES) throw new Error('Each image must be 10 MiB or smaller.')
  const bytes = new Uint8Array(await file.arrayBuffer())
  const mime = detectComposerImageMime(bytes)
  if (!SUPPORTED_IMAGE_MIMES.has(mime)) throw new Error('Only PNG, JPEG, WebP, and GIF images can be attached.')
  return {
    id,
    name: cleanImageName(file.name, mime),
    mime,
    size: bytes.byteLength,
    url: bytesToDataUrl(bytes, mime),
  }
}

// Offsets use textarea UTF-16 positions. Only a marker bound to a real attachment
// represents an image; typing or copying its label must not attach a second one.
function positioned(image: ImageInput): image is ImageInput & ImagePosition {
  return typeof image.marker === 'string' && /^\[Image #[1-9]\d*\]$/u.test(image.marker)
    && typeof image.offset === 'number' && Number.isSafeInteger(image.offset) && image.offset >= 0
}

export function imageEditRange(images: readonly ComposerImage[], start: number, end: number, action = '') {
  for (const image of images) {
    if (!positioned(image)) continue
    const left = image.offset
    const right = left + image.marker.length
    if (start === end && !action.startsWith('delete')) {
      if (start > left && start < right) start = end = right
    } else if ((start < right && end > left)
      || (start === end && ((action.endsWith('Backward') && start === right)
        || (action.endsWith('Forward') && end === left)))) {
      start = Math.min(start, left)
      end = Math.max(end, right)
    }
  }
  return { start, end }
}

export function rebaseImagePositions(images: readonly ComposerImage[], before: string, after: string, editStart = before.length) {
  if (before === after || !images.length) return images.slice()
  let prefix = 0
  while (prefix < editStart && prefix < before.length && before[prefix] === after[prefix]) prefix++
  const delta = after.length - before.length
  return images.flatMap(image => {
    if (!positioned(image)) return [image]
    if (image.offset + image.marker.length <= prefix) return [image]
    const offset = image.offset + delta
    return offset >= prefix && after.startsWith(image.marker, offset) ? [{ ...image, offset }] : []
  })
}

export function insertComposerImages(value: string, caret: number, current: readonly ComposerImage[], added: readonly ComposerImage[]) {
  const { end: at } = imageEditRange(current, caret, caret)
  const reserved = new Set(value.match(/\[Image #[1-9]\d*\]/gu))
  let number = 1
  let insertion = ''
  const inserted = added.map(image => {
    while (reserved.has(`[Image #${number}]`)) number++
    const marker = `[Image #${number++}]`
    const offset = at + insertion.length
    insertion += marker
    return { ...image, marker, offset }
  })
  const text = value.slice(0, at) + insertion + value.slice(at)
  const images = rebaseImagePositions(current, value, text, at).concat(inserted)
  images.sort((a, b) => (a.offset ?? Infinity) - (b.offset ?? Infinity))
  return { images, at, insertion }
}

export function composerImageInputs(images: readonly ImageInput[] | null | undefined, draft = '') {
  const leading = draft.length - draft.trimStart().length
  return (images || [])
    .filter((image) => safeImageUrl(image?.url))
    .map((image) => ({ type: 'image', url: image.url,
      ...(positioned(image) ? { marker: image.marker, offset: image.offset - leading } : {}) }))
}

// The queue editor can move a marker and edit both sides in one save.
export function locateQueuedImages(text: string, attachments: readonly Record<string, unknown>[], keepMissing = false) {
  const images: (Record<string, unknown> & ImagePosition)[] = []
  const rest: Record<string, unknown>[] = []
  for (const entry of attachments) {
    if (entry.type !== 'image' || !positioned(entry)) {
      rest.push(entry)
      continue
    }
    const offset = text.startsWith(entry.marker, entry.offset) ? entry.offset : text.indexOf(entry.marker)
    if (offset !== -1) images.push({ ...entry, offset })
    else if (keepMissing) rest.push({ type: 'image', url: entry.url })
  }
  return [...images.sort((a, b) => a.offset - b.offset), ...rest]
}

// Queue storage keeps editable text and attachments separate. Expand the
// positions at dispatch and never send Studio's binding fields to a backend.
export function orderedComposerInput(text: string, attachments: readonly Record<string, unknown>[]) {
  const parts: Record<string, unknown>[] = []
  const rest: Record<string, unknown>[] = []
  let cursor = 0
  for (const item of attachments) {
    if (item.type !== 'image') {
      rest.push(item)
      continue
    }
    const image = { type: 'image', url: item.url }
    if (!positioned(item) || item.offset < cursor || !text.startsWith(item.marker, item.offset)) {
      rest.push(image)
      continue
    }
    if (cursor < item.offset) parts.push({ type: 'text', text: text.slice(cursor, item.offset) })
    parts.push(image)
    cursor = item.offset + item.marker.length
  }
  if (cursor < text.length) parts.push({ type: 'text', text: text.slice(cursor) })
  return parts.concat(rest)
}

export function userImagesFromContent(content: readonly ImageInput[] | null | undefined) {
  return (Array.isArray(content) ? content : []).flatMap((item) => {
    if (item?.type === 'image' && safeImageUrl(item.url)) return [{ kind: 'url', source: item.url, label: 'Attached image' }]
    if (item?.type === 'localImage' && item.path) return [{ kind: 'local', source: String(item.path), label: imageNameFromPath(item.path) }]
    return []
  })
}

export function openCodeImagePart(input: ImageInput | null, index = 0) {
  if (input?.type !== 'image' || !safeImageUrl(input.url)) return null
  const mime = dataUrlMime(input.url) || 'image/png'
  return {
    type: 'file',
    mime,
    filename: `image-${index + 1}.${extensionForMime(mime)}`,
    url: input.url,
  }
}

export function formatImageSize(bytes: unknown) {
  const size = Math.max(0, Number(bytes) || 0)
  if (size < 1024) return `${size} B`
  if (size < 1024 * 1024) return `${Math.round(size / 1024)} KiB`
  return `${(size / (1024 * 1024)).toFixed(1)} MiB`
}

export function safeImageUrl(value: unknown) {
  const source = String(value || '')
  return /^data:image\/(?:png|jpeg|webp|gif);base64,[a-z0-9+/=]+$/iu.test(source)
}

function bytesToDataUrl(bytes: Uint8Array, mime: string) {
  const chunks = []
  for (let offset = 0; offset < bytes.length; offset += 0x8000) {
    chunks.push(String.fromCharCode(...bytes.subarray(offset, offset + 0x8000)))
  }
  return `data:${mime};base64,${btoa(chunks.join(''))}`
}

function startsWith(bytes: Uint8Array, signature: number[]) {
  return signature.every((value, index) => bytes[index] === value)
}

function ascii(bytes: Uint8Array, start: number, end: number) {
  return String.fromCharCode(...bytes.subarray(start, end))
}

function dataUrlMime(value: unknown) {
  return String(value || '').match(/^data:(image\/(?:png|jpeg|webp|gif));base64,/iu)?.[1]?.toLowerCase() || ''
}

function cleanImageName(value: unknown, mime: string) {
  const name = String(value || '').replaceAll('\\', '/').split('/').pop()?.trim().slice(0, 180)
  return name || `image.${extensionForMime(mime)}`
}

function imageNameFromPath(value: unknown) {
  return String(value || '').replaceAll('\\', '/').split('/').filter(Boolean).pop() || 'Attached image'
}

function extensionForMime(mime: string) {
  const extensions: Record<string, string> = { 'image/jpeg': 'jpg', 'image/webp': 'webp', 'image/gif': 'gif' }
  return extensions[mime] || 'png'
}

function randomImageId() {
  return globalThis.crypto?.randomUUID?.() || `image-${Date.now()}-${Math.random().toString(16).slice(2)}`
}
