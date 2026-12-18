// Shared synthetic-document presentation contract, run in Chromium and real Wry.
export async function run() {
  const root = document.querySelector('#space')
  const deadline = performance.now() + 30000
  while (!root?.querySelector('h2') || !root.querySelector('table tbody tr') || !root.querySelector('pre code') ||
      !root.querySelector('a[data-document-anchor="source-view"]')) {
    if (performance.now() > deadline) throw Error('Markdown corpus did not become readable')
    await new Promise(resolve => setTimeout(resolve, 20))
  }
  let assertions = 0
  const check = (value, message) => { if (!value) throw Error(message); assertions++ }
  check(root.querySelector('h1').textContent === 'Public 中文😀 corpus', 'BOM/Unicode heading changed')
  check(root.querySelector('strong').textContent === 'bold', 'Strong text missing')
  check(root.querySelector('em').textContent === 'emphasis', 'Emphasis missing')
  check(root.querySelector('del').textContent === 'deleted', 'Strike-through missing')
  const tasks = [...root.querySelectorAll('li input[type="checkbox"]')]
  check(tasks.length === 2 && tasks.every(input => input.disabled) && tasks[0].checked && !tasks[1].checked, 'GFM tasks changed')
  const links = []
  let rawTarget
  for (const link of root.querySelectorAll('a')) {
    let target = link.getAttribute('href')
    if (link.dataset.linkReference != null) {
      const response = await fetch(`/api/reference?id=${link.dataset.linkReference}&revision=${readerExperiment.index.revision}`, {
        headers: { 'x-reader-token': location.hash.slice(1), 'x-reader-document': readerExperiment.documentId }
      })
      if (!response.ok) throw Error(`Reference metadata failed with ${response.status}`)
      target = (await response.json()).reference.target
    }
    if (link.textContent === 'Safe raw link') rawTarget = target
    links.push(target)
  }
  for (const href of ['https://example.org/a_(b)', 'http://www.example.org/path', 'mailto:me@example.org', 'https://target.example.org', 'https://reference.example.org', 'https://table.example.org']) check(links.includes(href), 'Missing safe link ' + href)
  check([...root.querySelectorAll('a')].every(link => link.rel.includes('noopener') && link.rel.includes('noreferrer')), 'Link opener authority expanded')
  check(!root.querySelector('pre a') && root.querySelector('pre').textContent.includes('www.code.example.org'), 'Code became an autolink')
  check([...root.querySelectorAll('span')].some(node=>node.textContent==='Literal HTML policy')&&!root.textContent.includes('<span onclick='), 'Safe HTML span was not rendered or unsafe attributes survived')
  check(root.querySelector('kbd')?.textContent==='Ctrl'&&[...root.querySelectorAll('strong')].some(node=>node.textContent==='HTML bold'),'Safe inline HTML boundaries were auto-closed')
  check(root.querySelector('details[open] summary')?.textContent==='HTML details'&&root.querySelector('details p')?.textContent==='Safe HTML 中文😀.','Safe block HTML was not rendered')
  const rawLink=[...root.querySelectorAll('a')].find(node=>node.textContent==='Safe raw link')
  check(rawTarget && new URL(rawTarget).href==='https://raw.example.org/'&&rawLink&&!rawLink.id&&!rawLink.hasAttribute('data-source-line'),'Raw HTML forged host/source identity or lost its safe URL')
  check(!root.querySelector('script,[onclick]') && !globalThis.compromised, 'Document script gained authority')
  check(root.querySelector('p br') !== null, 'Hard line breaks changed')
  const row = root.querySelector('table tbody tr')
  check(row.cells[0].textContent === '中文|😀' && row.cells[1].textContent === '001', 'Escaped pipe or exact text changed')
  check(Number(row.dataset.sourceLine) === 17 && Number(row.dataset.sourceEnd) > Number(row.dataset.sourceStart), 'Original table source anchor changed')
  check(root.querySelector('h2').textContent === 'Final section' && root.textContent.includes('EOF sentinel 中文😀.'), 'Final source content missing')
  while (root.querySelectorAll('.math-display math').length !== 3 ||
      root.querySelectorAll('.math-inline math').length !== 5 ||
      !root.querySelector('.math-inline[data-math-state="unavailable"]')) {
    if (performance.now() > deadline) throw Error('MathML rendering or safe TeX fallback did not appear')
    await new Promise(resolve => setTimeout(resolve, 20))
  }
  check(root.querySelector('.math-inline math mi')?.textContent === 'γ', 'Inline LaTeX did not render')
  check(root.querySelector('.math-display math').namespaceURI === 'http://www.w3.org/1998/Math/MathML' &&
    root.querySelectorAll('.math-display math mtr').length === 3, 'Aligned LaTeX lost a row')
  check([...root.querySelectorAll('.math-display math')].some(math => math.textContent.includes('KL')) &&
    [...root.querySelectorAll('.math-inline math')].some(math => math.textContent.includes('β≥0')), 'TeX backslash delimiters did not render the KL example')
  const labels = [...root.querySelectorAll('.math-display math msub mtext')].map(label => label.textContent)
  check(['同步', '异步', '生成', '训练', '通信与协调'].every(label => labels.includes(label)),
    'MathML lost the Chinese subscripts')
  check(root.querySelector('p code') && [...root.querySelectorAll('p code')].some(node => node.textContent === '$x$'),
    'Inline code was rendered as math')
  check(!root.querySelector('.math-inline a,.math-display a'), 'Untrusted TeX gained link authority')
  let svg
  while (!(svg = root.querySelector('.markdown-reference-image[data-reference-state="ready"] img[alt="SVG diagram"]'))) {
    if (performance.now() > deadline) throw Error('Fenced SVG image did not become ready')
    await new Promise(resolve => setTimeout(resolve, 20))
  }
  check(svg.naturalWidth === 24 && svg.naturalHeight === 16 && svg.src.startsWith('blob:'),
    'Fenced SVG did not render through the image snapshot path')
  const figure = svg.closest('figure')
  const controls = figure.querySelector('.asset-controls')
  const [fit, , zoomIn] = controls.querySelectorAll('button')
  figure.scrollIntoView({ block: 'start' })
  fit.focus({ preventScroll: true })
  const toolbar = controls.getBoundingClientRect(), artwork = svg.getBoundingClientRect()
  check(getComputedStyle(controls).visibility === 'visible' && toolbar.height > 0 && toolbar.bottom <= artwork.top &&
    zoomIn.getBoundingClientRect().bottom < artwork.top && Math.abs(toolbar.left - artwork.left) < 1 &&
    artwork.width === svg.naturalWidth,
    'Fenced SVG toolbar overlapped or resized the artwork')
  zoomIn.click()
  check(svg.getBoundingClientRect().width > artwork.width, 'Fenced SVG toolbar could not zoom the diagram')
  fit.click()
  check(svg.getBoundingClientRect().width === artwork.width, 'Fenced SVG Fit did not restore the diagram size')
  return { assertions, gfm: true, bomCrLfUnicode: true, sourceAnchors: true, safeHtml: true, codeLiterals: true, latex: true, fencedSvg: true, navigationToUsefulMs: performance.now() }
}
