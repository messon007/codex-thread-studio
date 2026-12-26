import { isPreviewableImageFile } from './composer-tools.mjs'
import { resolveMarkdownFileLink } from './document-review.mjs'

export function chatImagePath(source: string) {
  const file = resolveMarkdownFileLink(source)
  if (!file || /^[\\/]{2}/u.test(file.path) || !isPreviewableImageFile(file)) return null
  return file.path
}

// The Markdown cache is shared by sessions. Store only the unresolved path,
// never a workspace root, credential, or previously authorized blob URL.
export function prepareChatImages(fragment: DocumentFragment) {
  for (const image of fragment.querySelectorAll('img')) {
    delete image.dataset.chatImage
    const path = chatImagePath(image.getAttribute('src') || '')
    if (!path) continue
    image.removeAttribute('src')
    image.removeAttribute('srcset')
    image.closest('picture')?.querySelectorAll('source').forEach(source => source.remove())
    image.dataset.chatImage = path
    image.decoding = 'async'
    image.alt ||= path.split(/[\\/]/u).pop() || path
  }
}

interface ImageRequest {
  root: string
  path: string
  controller?: AbortController
  url?: string
}

export function createChatImages(request: typeof fetch) {
  const mounted = new WeakMap<HTMLImageElement, ImageRequest>()
  const queue = new Set<HTMLImageElement>()
  let active = 0
  const visible = new IntersectionObserver(entries => {
    for (const entry of entries) {
      const image = entry.target as HTMLImageElement
      if (entry.isIntersecting) queue.add(image)
      else queue.delete(image)
    }
    drain()
  }, { rootMargin: '300px' })

  function drain() {
    for (const image of queue) {
      if (active >= 4) break
      queue.delete(image)
      visible.unobserve(image)
      const item = mounted.get(image)
      if (!item || !image.isConnected || item.controller) continue
      active++
      void load(image, item).finally(() => {
        active--
        drain()
      })
    }
  }

  async function load(image: HTMLImageElement, item: ImageRequest) {
    const { root, path } = item
    const controller = new AbortController()
    item.controller = controller
    try {
      const response = await request('/studio/review-image', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ root, path }), signal: controller.signal,
      })
      if (!response.ok) throw new Error('Image unavailable')
      const blob = await response.blob()
      if (!image.isConnected || controller.signal.aborted) return
      item.url = URL.createObjectURL(blob)
      image.src = item.url
    } catch {
      if (image.isConnected && !controller.signal.aborted) image.replaceWith(image.alt)
    }
  }

  return {
    observe(image: HTMLImageElement, root: string) {
      const path = image.dataset.chatImage
      if (!root || !path || mounted.has(image)) return
      mounted.set(image, { root, path })
      visible.observe(image)
    },
    detach(image: HTMLImageElement) {
      const item = mounted.get(image)
      if (!item || image.isConnected) return
      queue.delete(image)
      visible.unobserve(image)
      item.controller?.abort()
      if (item.url) URL.revokeObjectURL(item.url)
      mounted.delete(image)
    },
  }
}
