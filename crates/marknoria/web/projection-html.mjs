import DOMPurify from './vendor/purify.mjs'

// Both ordinary hosts and the virtual reader mount the same inert projection.
// This accepts trusted Rust projection metadata, never arbitrary host identities.
export function projectionHtml(html, document = globalThis.document) {
  if (typeof html !== 'string' || new TextEncoder().encode(html).length > 131072)
    throw Error('Projection HTML exceeds its 128 KiB budget')
  const fragment = DOMPurify.sanitize(html, {
    USE_PROFILES: { html: true },
    FORBID_TAGS: ['img', 'video', 'audio', 'iframe', 'form', 'style'],
    RETURN_DOM_FRAGMENT: true
  })
  const walker = document.createTreeWalker(fragment, NodeFilter.SHOW_ALL)
  let count = 0
  while (walker.nextNode()) if (++count > 16384) throw Error('Projection exceeds its DOM budget')
  for (const link of fragment.querySelectorAll('a')) {
    link.target = '_blank'
    link.rel = 'noopener noreferrer'
  }
  for (const row of fragment.querySelectorAll('tr[data-source-line]'))
    row.title = `Source line ${row.dataset.sourceLine}`
  return fragment
}

// Only parser-owned math slots reach this point. Keep plain TeX visible if
// typesetting fails or exceeds the per-projection budget.
export function renderMath(root, onChange = () => {}) {
  const slots = [...root.querySelectorAll('span.math-inline,span.math-display')]
    .filter(node => node.dataset.mathState === undefined)
    .slice(0, 64)
  if (!slots.length) return
  for (const slot of slots) slot.dataset.mathState = 'pending'
  const fail = (slot) => {
    slot.dataset.mathState = 'unavailable'
    slot.title = 'LaTeX could not be rendered'
  }
  void import('./vendor/katex.mjs').then(({ default: katex }) => {
    let remainingNodes = 2048
    let changed = false
    for (const slot of slots) {
      if (!slot.isConnected || !root.contains(slot)) continue
      try {
        const source = slot.textContent
        if (source.length > 4096 || remainingNodes <= 0) { fail(slot); continue }
        let blocked = false
        const output = katex.renderToString(source, {
          displayMode: slot.classList.contains('math-display'),
          output: 'mathml',
          trust: () => { blocked = true; return false },
          maxExpand: 100,
          maxSize: 20,
          // Accept Unicode labels in math mode, including AI-generated
          // Chinese subscripts such as \mathrm{同步}.
          strict: (code) => code === 'unicodeTextInMathMode' ? 'ignore' : 'error'
        })
        if (blocked || output.length > 32768) { fail(slot); continue }
        const fragment = DOMPurify.sanitize(output, {
          USE_PROFILES: { mathMl: true },
          ALLOW_DATA_ATTR: false,
          FORBID_TAGS: ['annotation', 'annotation-xml', 'maction', 'mglyph'],
          FORBID_ATTR: ['style', 'href', 'src', 'id'],
          RETURN_DOM_FRAGMENT: true
        })
        const math = fragment.querySelector('math')
        if (!math) { fail(slot); continue }
        const walker = slot.ownerDocument.createTreeWalker(math, NodeFilter.SHOW_ALL)
        while (remainingNodes > 0 && walker.nextNode()) --remainingNodes
        if (remainingNodes <= 0) { fail(slot); continue }
        slot.replaceChildren(math)
        slot.dataset.mathState = 'ready'
        changed = true
      } catch {
        fail(slot)
      }
    }
    if (changed) onChange()
  }).catch(() => slots.filter(slot => slot.isConnected).forEach(fail))
}
