// Real Studio shell and fixed SDK, with synthetic files and no AI backends.
import assert from 'node:assert/strict'
import { spawn, execFile } from 'node:child_process'
import { promisify } from 'node:util'
import { mkdir, mkdtemp, readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url))
const output = join(root, 'target/reader-math-links-smoke')
await mkdir(output, { recursive: true })
const directory = await mkdtemp(join(output, 'run-'))
const project = join(directory, 'project')
await mkdir(project)
const source = String.raw`# Formula and link regression

Inline $\gamma + x^2$ and \(\beta \ge 0\), with a readable TARGET anchor.

\[\begin{aligned}a &= b + c \\ d &= e + f\end{aligned}\]

$$T_{\mathrm{同步}} = T_{\mathrm{计算}} + T_{\mathrm{通信}}$$

| Expression | Meaning |
| --- | --- |
| $E = mc^2$ | Energy |
| $\alpha + \beta$ | Sum |

AFTER_TABLE must remain below every table row.

Literal code: \`$x$\`.

Untrusted command: $\href{https://example.invalid/unsafe}{blocked}$.

[External URL](https://example.invalid/reference?q=hello&mode=1#section)
[Sibling file](sibling.md#destination)
[Heading](#destination)

![Relative image](pixel.png)

~~~svg
<svg xmlns="http://www.w3.org/2000/svg" width="240" height="80">
  <rect width="240" height="80" fill="#0c7669"/>
</svg>
~~~

## Destination

END_SENTINEL
`.replaceAll('\\`', '`')
const path = join(project, 'math.md')
await writeFile(path, source)
await writeFile(join(project, 'sibling.md'), '# Destination\n\nSibling document.\n')
await writeFile(join(project, 'pixel.png'), Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8AAQv8BD/kD/YURmXYAAAAASUVORK5CYII=', 'base64'))
const environment = {
  PATH: '/usr/bin:/bin', LANG: 'C.UTF-8',
  XDG_CONFIG_HOME: join(directory, 'config'), XDG_DATA_HOME: join(directory, 'data'),
  XDG_CACHE_HOME: join(directory, 'cache'), READER_CACHE_DIR: join(directory, 'reader-cache'),
  CODEX_THREAD_STUDIO_CODEX_BIN: '/intentionally-unavailable-codex',
  CODEX_THREAD_STUDIO_OPENCODE_BIN: '/intentionally-unavailable-opencode'
}
const server = spawn(process.env.STUDIO_REMOTE_BINARY || join(root, 'target/debug/codex-thread-studio'),
  ['--serve', '--listen', '127.0.0.1:0'], { env: environment, stdio: ['ignore', 'pipe', 'pipe'] })
let log = '', browser
for (const stream of [server.stdout, server.stderr]) stream.on('data', bytes => { log = (log + bytes).slice(-100000) })
const pause = ms => new Promise(resolve => setTimeout(resolve, ms))
try {
  const deadline = Date.now() + 30000
  while (!/http:\/\/127\.0\.0\.1:\d+\/#token=[a-f0-9]{32}/u.test(log)) {
    assert.ok(Date.now() < deadline && server.exitCode === null, 'Fixture gateway startup failed')
    await pause(40)
  }
  const url = log.match(/http:\/\/127\.0\.0\.1:\d+\/#token=[a-f0-9]{32}/u)[0]
  const { chromium } = await import(process.env.STUDIO_PLAYWRIGHT_MODULE || 'playwright')
  browser = await chromium.launch({ executablePath: process.env.STUDIO_CHROMIUM_PATH })
  const context = await browser.newContext({ viewport: { width: 1500, height: 1100 }, permissions: ['clipboard-read', 'clipboard-write'] })
  const page = await context.newPage(), errors = [], failedAssets = []
  page.on('pageerror', error => errors.push(error.message))
  page.on('response', response => {
    if (response.status() >= 400 && /\/vendor\/katex\.mjs/.test(response.url())) failedAssets.push(response.status())
  })
  await page.goto(url)
  await page.waitForFunction(() => Boolean(window.__studioDeveloper))
  await page.evaluate(({ root, path }) => __studioDeveloper.openArtifact({ root, path }), { root: project, path })
  await page.waitForFunction(() => document.querySelector('.artifact-large-markdown-frame') && !document.querySelector('#artifact-preview').disabled)
  await page.evaluate(async () => {
    const { createReaderClient } = await import('/reader-assets/host-client.mjs')
    window.mathClient = createReaderClient(document.querySelector('.artifact-large-markdown-frame'))
    await mathClient.ready()
  })
  const command = (method, params = {}) => page.evaluate(({ method, params }) => mathClient.request(method, params), { method, params })
  const owner = await command('state')
  assert.equal(owner.presentation.notes, 'host')
  const frame = await page.locator('.artifact-large-markdown-frame').elementHandle().then(node => node.contentFrame())
  await frame.waitForFunction(() => document.querySelectorAll('[data-math-state="ready"] math').length === 6)
  await frame.locator('[data-math-state="unavailable"]').waitFor()
  assert.equal(await frame.locator('p code').innerText(), '$x$')
  assert.equal(await frame.locator('.math-inline a, .math-display a').count(), 0)
  assert.match(await frame.locator('.math-display').allTextContents().then(text => text.join(' ')), /同步/)
  await frame.locator('[data-image-reference]:not(.markdown-reference-svg) [data-asset-state="ready"] img').waitFor()
  const diagram = frame.locator('.markdown-reference-svg')
  await diagram.scrollIntoViewIfNeeded()
  const picture = diagram.locator('img[alt="SVG diagram"]')
  await picture.waitFor()
  const size = await picture.evaluate(img => [img.naturalWidth, img.naturalHeight, img.src.startsWith('blob:')])
  assert.deepEqual(size, [240, 80, true])
  const controls = diagram.locator('.asset-controls')
  const toolbar = await controls.boundingBox(), artwork = await picture.boundingBox()
  assert.ok(toolbar.height > 0 && toolbar.y + toolbar.height <= artwork.y + 1)
  await controls.locator('button').nth(2).click()
  assert.ok((await picture.boundingBox()).width > artwork.width)
  await controls.locator('button').first().click()
  assert.equal((await picture.boundingBox()).width, artwork.width)
  assert.equal((await command('sourceWindow', { line: 1 })).result.text, source)
  const layouts = []
  for (const [theme, width] of [['light', 1500], ['dark', 1500], ['light', 1100]]) {
    await page.setViewportSize({ width, height: 1100 })
    await page.evaluate(() => __studioDeveloper.click('#settings-button'))
    await page.locator('[data-settings-pane=general]').click()
    await page.locator('#theme-select').selectOption(theme)
    await page.locator('#settings-form').evaluate(form => form.requestSubmit())
    await page.locator('#settings-dialog').waitFor({state:'hidden'})
    await page.waitForFunction(async theme => (await mathClient.request('state')).presentation.theme === theme, theme)
    await frame.locator('p').filter({ hasText: 'AFTER_TABLE' }).scrollIntoViewIfNeeded()
    const geometry = await frame.evaluate(() => {
      const table = document.querySelector('[data-marknoria-table-view]') || document.querySelector('table')
      const after = [...document.querySelectorAll('p')].find(node => node.textContent.includes('AFTER_TABLE'))
      const box = table.getBoundingClientRect(), next = after.getBoundingClientRect()
      return { tableBottom: box.bottom, followingTop: next.top, math: document.querySelectorAll('math').length }
    })
    assert.ok(geometry.followingTop >= geometry.tableBottom - 1, JSON.stringify(geometry))
    layouts.push({ theme, width, ...geometry })
    await page.screenshot({ path: join(directory, `${theme}-${width}.png`) })
    await command('settings', {fontSize:20, fontFamily:'monospace'})
    await frame.getByRole('link', { name: 'External URL', exact: true }).click({button:'right'})
    const menu = frame.getByRole('button', {name:'Copy link address',exact:true})
    await menu.waitFor()
    const appearance = await menu.evaluate(node => {
      const style = getComputedStyle(node), shell = getComputedStyle(document.querySelector('.reader-shell'))
      return {background:style.backgroundColor, expectedBackground:shell.backgroundColor, fontSize:style.fontSize, fontFamily:style.fontFamily}
    })
    assert.equal(appearance.background, appearance.expectedBackground)
    assert.equal(appearance.fontSize, '18px')
    assert.equal(appearance.fontFamily, 'monospace')
    await page.screenshot({path:join(directory, `link-menu-${theme}-${width}.png`)})
    await page.keyboard.press('Escape')
  }
  for (const [label, expected] of [
    ['External URL', 'https://example.invalid/reference?q=hello&mode=1#section'],
    ['Sibling file', 'sibling.md#destination'], ['Heading', '#destination']
  ]) {
    const link = frame.getByRole('link', { name: label, exact: true })
    await link.click({ button: 'right' })
    const popup = frame.getByRole('button', { name: 'Copy link address', exact: true })
    await popup.click()
    await frame.getByRole('button', { name: 'Link address copied', exact: true }).waitFor()
    assert.equal(await page.evaluate(() => navigator.clipboard.readText()), expected)
    assert.equal((await command('state')).documentId, owner.documentId)
    await page.keyboard.press('Escape')
  }
  const link = frame.getByRole('link', { name: 'External URL', exact: true })
  await link.focus()
  await page.keyboard.press('Shift+F10')
  await frame.getByRole('button', { name: 'Copy link address', exact: true }).waitFor()
  await page.keyboard.press('Escape')
  assert.equal(await frame.locator('.reference-link-copy').isVisible(), false)
  await command('setView', { view: 'source' })
  await command('setView', { view: 'preview' })
  await frame.waitForFunction(() => document.querySelectorAll('[data-math-state="ready"] math').length === 6)
  assert.equal(await readFile(path, 'utf8'), source)
  assert.deepEqual(errors, [])
  assert.deepEqual(failedAssets, [])
  let webkit
  if (process.argv.includes('--webkit')) {
    const runScript = join(directory, 'webkit-contract.js')
    await writeFile(runScript, `async function run() {
      const wait = async (check) => { const until = Date.now() + 30000; while (!check()) { if (Date.now() > until) throw Error('WebKit reader timeout'); await new Promise(r => setTimeout(r, 30)); } };
      await wait(() => window.__studioDeveloper);
      await __studioDeveloper.openArtifact(${JSON.stringify({ root: project, path })});
      await wait(() => document.querySelector('.artifact-large-markdown-frame') && !document.querySelector('#artifact-preview').disabled);
      const frame = document.querySelector('.artifact-large-markdown-frame');
      const {createReaderClient} = await import('/reader-assets/host-client.mjs');
      const client = createReaderClient(frame); await client.ready();
      const child = frame.contentDocument;
      await wait(() => child.querySelectorAll('[data-math-state="ready"] math').length === 6);
      const diagram = child.querySelector('.markdown-reference-svg');
      diagram.scrollIntoView({block:'center'});
      await wait(() => diagram.querySelector('img')?.naturalWidth === 240);
      const svg = diagram.querySelector('img'), controls = diagram.querySelector('.asset-controls');
      const size = svg.getBoundingClientRect(), toolbar = controls.getBoundingClientRect();
      if (!svg.src.startsWith('blob:') || toolbar.height <= 0 || toolbar.bottom > size.top + 1) throw Error('WebKit SVG layout');
      const [fit, , zoomIn] = controls.querySelectorAll('button');
      zoomIn.click();
      if (svg.getBoundingClientRect().width <= size.width) throw Error('WebKit SVG zoom');
      fit.click();
      if (svg.getBoundingClientRect().width !== size.width) throw Error('WebKit SVG Fit');
      const table = child.querySelector('[data-marknoria-table-view]') || child.querySelector('table');
      const after = [...child.querySelectorAll('p')].find(n => n.textContent.includes('AFTER_TABLE'));
      if (after.getBoundingClientRect().top < table.getBoundingClientRect().bottom - 1) throw Error('WebKit table overlap');
      if (child.querySelector('p code').textContent !== '$x$' || child.querySelector('.math-inline a,.math-display a')) throw Error('Unsafe or incorrect math');
      await client.request('settings',{fontSize:20,fontFamily:'monospace',palette:{panel:'#102030',text:'#f1f2f3'}});
      const link = [...child.querySelectorAll('a')].find(n => n.textContent === 'External URL');
      link.dispatchEvent(new frame.contentWindow.MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 50, clientY: 50 }));
      const popup = child.querySelector('.reference-link-copy');
      if (!popup || popup.hidden || popup.textContent !== 'Copy link address') throw Error('WebKit link action missing');
      const menuStyle=frame.contentWindow.getComputedStyle(popup);
      if(menuStyle.backgroundColor!=='rgb(16, 32, 48)'||menuStyle.color!=='rgb(241, 242, 243)'||menuStyle.fontSize!=='18px'||menuStyle.fontFamily!=='monospace')throw Error('WebKit link menu lost host presentation');
      child.dispatchEvent(new frame.contentWindow.KeyboardEvent('keydown', {key:'Escape',bubbles:true}));
      if (!popup.hidden) throw Error('WebKit menu dismissal failed');
      if ((await client.request('sourceWindow',{line:1})).result.text !== ${JSON.stringify(source)}) throw Error('WebKit source mismatch');
      client.disconnect();
      return {ok:true,math:6,fencedSvg:true,tableGeometry:true,sourceUnchanged:true,contextMenu:true,hostPresentation:true,pointerInput:'DOM-dispatched'};
    }`)
    const native = await promisify(execFile)('/usr/bin/python3',
      [join(root, 'crates/marknoria/tests/browser/contract-webkit.py'), url, '1500', '1100', '--run-script', runScript],
      { timeout: 190000, maxBuffer: 1000000 })
    webkit = JSON.parse(native.stdout)
    assert.equal(webkit.ok, true)
  }
  const report = { ok: true, directory, math: 6, fencedSvg: true, offlineAssets: true, safeTeXFallback: true,
    sourceUnchanged: true, relativeImage: true, clipboard: ['external', 'relative', 'heading'],
    copyWithoutNavigation: true, keyboardMenu: true, previewRemount: true, layouts, webkit }
  await writeFile(join(directory, 'report.json'), JSON.stringify(report, null, 2) + '\n')
  console.log(JSON.stringify(report))
} finally {
  await browser?.close()
  server.kill('SIGTERM')
  if (server.exitCode === null) await Promise.race([new Promise(resolve => server.once('exit', resolve)), pause(3000)])
  if (server.exitCode === null) server.kill('SIGKILL')
}
