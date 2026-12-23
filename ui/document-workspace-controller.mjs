import { fuzzyFileLabel, reviewableFileKind } from './composer-tools.mjs'
import { fileDisplayName } from './document-review.mjs'
import { epubCommentSource } from './epub-comment-provider.mjs'
import { documentCommentSource } from './comment-source-providers.mjs'
import { getLocale, onLanguageChange, t } from './i18n.mjs'
import { createReaderCommentHost } from './reader-comment-host.mjs'
import { createLargeMarkdownHost, createReaderSelectionHost, createReaderJqHost } from './large-markdown-host.mjs'

// Candidate resolution only; the WSL transport rechecks canonical file grants.
export function resolveWslDocumentLink(file, target) {
  if (typeof target !== 'string' || new TextEncoder().encode(target).length>8192 || /[\u0000-\u001f\u007f]/u.test(target)) throw Error('Invalid WSL document link')
  target=target.replaceAll('\\','/')
  const base=new URL('file:///')
  if(target.startsWith('/')&&!target.startsWith('//')) {base.pathname=(String(file.documentRoot).replace(/\/$/u,'')+'/').split('/').map(encodeURIComponent).join('/');target=target.replace(/^\/+/u,'')}
  else base.pathname=String(file.path).split('/').map(encodeURIComponent).join('/')
  const url=new URL(target,base)
  if(url.protocol!=='file:' || url.hostname&&url.hostname!=='localhost')throw Error('WSL links require an authorized local file')
  const path=decodeURIComponent(url.pathname)
  if(!path.startsWith('/')||path.includes('\0'))throw Error('Invalid WSL document path')
  return {path,fragment:url.hash}
}

export function createDocumentWorkspaceState() {
  return {
    artifact: null,
    artifactView: 'preview',
    artifactSearch: '',
    artifactSearchResult: null,
    artifactSearchError: '',
    artifactSearchPending: false,
    artifactSearchOpen: false,
    artifactOutlineOpen: false,
    artifactOutlineFilter: '',
    artifactOutlineActiveId: '',
    artifactOutlineCollapsed: new Set(),
  }
}

export function createDocumentWorkspaceController({
  state,
  gatewayFetch,
  view,
  randomId,
  notify = () => {},
  reportError = console.error,
  loadReaderMessages = () => import(new URL('./reader-assets/ui-messages.mjs', import.meta.url).href),
}) {
  const {
    selectedThread,
    selectedStateKey,
    activateRightWorkspace,
    hideComposerMenu,
    closeActionMenus,
    applyRightRailWidth,
    hideSelection,
    setSelection,
    openWorkspaceTool,
    openResources,
    renderSessionMap,
    openBrowserUrl,
    readingTypography = () => ({}),
    reportClientError,
  } = view
  const $ = (selector) => document.querySelector(selector)
  const toast = notify
  const showError = reportError
  // uiLabels owns placeholder/number formatting. Keep Studio's existing
  // translator and language events without expanding variables prematurely.
  const hostTranslate = key => t(key)
  Object.defineProperty(hostTranslate, 'locale', { get: getLocale })
  hostTranslate.subscribe = (listener, { signal } = {}) => {
    if (signal?.aborted) return () => {}
    const off = onLanguageChange(listener)
    const remove = () => { off(); signal?.removeEventListener('abort', remove) }
    signal?.addEventListener('abort', remove, { once: true })
    return remove
  }
  let messageCatalog = null, localeMessages = null, messagesLocale = null, bound = false
  let artifactSearchTimer = null, artifactSearchGeneration = 0, artifactSearchTarget = null, artifactSearchActivation = 0
  let epubReadingStateTimer = null
  let largeMarkdownFrame = null
  let largeMarkdownFile = null
  let largeMarkdownHost = null
  let readerSelectionHost = null
  let readerJqHost = null
  let readerCommentHost = null

  function releaseLargeMarkdown(file) {
    const lease = file?.largeMarkdown || file?.reader
    if (!lease?.id) return
    gatewayFetch('/studio/markdown/close', {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id: lease.id }), keepalive: true,
    }).catch(() => {})
  }

  function disposeLargeMarkdown() {
    readerCommentHost?.dispose(); readerCommentHost = null
    readerJqHost?.dispose(); readerJqHost = null
    readerSelectionHost?.dispose(); readerSelectionHost = null
    if (largeMarkdownFile?.format === 'epub' && largeMarkdownFile.readingState) {
      clearTimeout(epubReadingStateTimer); epubReadingStateTimer = null
      persistEpubReadingState(largeMarkdownFile).catch(error => reportClientError(error))
    }
    largeMarkdownHost?.dispose()
    largeMarkdownHost = null
    readerPresentationSignature = ''
    largeMarkdownFrame?.remove()
    largeMarkdownFrame = null
    releaseLargeMarkdown(largeMarkdownFile)
    largeMarkdownFile = null
  }

  let readerPresentationSignature = ''
  async function readerPresentationSettings(file) {
    const { readerMessages } = await (messageCatalog ||= loadReaderMessages())
    const locale = getLocale()
    if (messagesLocale !== locale) { messagesLocale = locale; localeMessages = { ...readerMessages(t), 'Ask AI': t('Ask AI') } }
    const style = getComputedStyle(document.documentElement)
    const palette = {}
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = 1
    const context = canvas.getContext('2d', { willReadFrequently: true })
    for (const [key, variable] of Object.entries({panel:'panel',soft:'panel-soft',text:'text',muted:'muted',faint:'faint',border:'border',brand:'brand','brand-soft':'brand-soft'})) {
      const value = style.getPropertyValue('--'+variable).trim()
      if (!context || !value || !CSS.supports('color',value)) continue
      context.clearRect(0,0,1,1);context.fillStyle=value;context.fillRect(0,0,1,1)
      palette[key]='#'+[...context.getImageData(0,0,1,1).data].map(channel=>channel.toString(16).padStart(2,'0')).join('')
    }
    const settings = {theme:document.documentElement.dataset.theme==='dark'?'dark':'light',toolbar:'host',locale,messages:localeMessages,palette,highlightSelectionMatches:state.markdown?.highlightSelectionMatches === true}
    for (const [key,variable] of Object.entries({fontFamily:'ui-font-family',contentFontFamily:'content-font-family',codeFontFamily:'code-font-family'})) {
      const value=style.getPropertyValue('--'+variable).trim()
      if(value)settings[key]=value
    }
    for (const [key,variable] of Object.entries({fontSize:'ui-font-size',contentFontSize:'content-font-size',codeFontSize:'code-font-size'})) {
      const value=parseFloat(style.getPropertyValue('--'+variable))
      if(Number.isFinite(value)&&value>=11&&value<=32)settings[key]=value
    }
    if (state.markdown?.automaticCodeSize === true) settings.codeFontSize = null
    const weight=Number(style.getPropertyValue('--content-font-weight'))
    if(Number.isInteger(weight)&&weight>=100&&weight<=900)settings.contentFontWeight=weight
    if (file?.format === 'epub') settings.epub = { theme: file.readingState?.theme || 'light', typography: readingTypography() }
    return settings
  }

  async function syncLargeMarkdownTheme() {
    if (!largeMarkdownHost || !largeMarkdownFrame) return
    const host = largeMarkdownHost
    try {
      const settings = await readerPresentationSettings(largeMarkdownFile)
      if (largeMarkdownHost !== host) return
      const notesRoot = $('#artifact-reader-shell')
      if (notesRoot?.style) for (const [key,value] of Object.entries(settings.palette)) notesRoot.style.setProperty('--reader-'+key,value)
      const signature = JSON.stringify(settings)
      if (signature === readerPresentationSignature) return
      readerPresentationSignature = signature
      await host.settings(settings)
    } catch (error) {
      if (largeMarkdownHost !== host) return
      readerPresentationSignature='';showError(error)
    }
  }

  function bind() {
    if (bound) return
    bound = true
    const unsubscribeLocale = onLanguageChange(syncLargeMarkdownTheme)
    window.addEventListener('pagehide', unsubscribeLocale, { once: true })
    $('#close-artifact')?.addEventListener('click', () => backOrCloseArtifact().catch(showError))
    $('#refresh-artifact')?.addEventListener('click', () => refreshArtifact().catch(showError))
    $('#artifact-preview')?.addEventListener('click', () => setArtifactView('preview'))
    $('#artifact-source')?.addEventListener('click', () => setArtifactView('source'))
    $('#artifact-edit')?.addEventListener('click', () => setArtifactView('edit'))
    $('#artifact-save')?.addEventListener('click', () => saveArtifact().catch(showError))
    $('#artifact-outline-toggle')?.addEventListener('click', toggleArtifactOutline)
    $('#artifact-search-toggle')?.addEventListener('click', toggleArtifactSearch)
    $('#artifact-search-input')?.addEventListener('input', handleArtifactSearchInput)
    $('#artifact-search-match-case')?.addEventListener('change', event => {
      if (!state.artifact) return
      state.artifact.readerMatchCase = event.target.checked
      handleArtifactSearchInput({target: $('#artifact-search-input')})
    })
    $('#artifact-search-input')?.addEventListener('keydown', handleArtifactSearchKeydown)
    $('#artifact-search-prev')?.addEventListener('click', () => navigateArtifactSearch(-1))
    $('#artifact-search-next')?.addEventListener('click', () => navigateArtifactSearch(1))
    document.addEventListener('keydown', handleArtifactNavigationKeydown)
    const themeObserver = new MutationObserver(syncLargeMarkdownTheme)
    themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'style'] })
    window.addEventListener('beforeunload', event => {
      if (state.artifact?.kind === 'large-markdown' && (largeMarkdownHost?.dirty || largeMarkdownHost?.busy)) { event.preventDefault(); event.returnValue = '' }
    })
  }

async function openReaderLink(file, reference) {
  if (state.artifact !== file) return
  if (/^(https?:|mailto:)/i.test(reference.target)) return openBrowserUrl(reference.target)
  const local=reference.localPath ? {path:reference.localPath,fragment:reference.target.includes('#')?reference.target.slice(reference.target.indexOf('#')):''}
    : file.executionEnvironment==='wsl' ? resolveWslDocumentLink(file,reference.target) : null
  if(local) {
    const fragment = local.fragment ? decodeURIComponent(local.fragment.replace(/^#/,'')) : ''
    if(local.path===file.path) return fragment && largeMarkdownHost ? largeMarkdownHost.navigateFragment(fragment) : undefined
    const threadKey = selectedStateKey(), host = largeMarkdownHost
    const snapshot = host ? await host.request('state') : null
    if (state.artifact !== file || file.threadKey !== threadKey || selectedStateKey() !== threadKey) return
    // Store only owned navigation metadata, never old frames, grants or leases.
    const previous = { file: { root:file.root, path:file.path, sourceSessionKey:file.sourceSessionKey },
      returnTool:file.returnTool, viewState:{view:snapshot?.view || state.artifactView}, position:snapshot?.position || null }
    const backStack = [...(file.backStack || []), previous].slice(-4)
    return openArtifact({root:file.root,path:local.path,readerFragment:fragment,
      sourceSessionKey:file.sourceSessionKey},{allowDetachedRoot:true,returnTool:file.returnTool,backStack})
  }
  throw Error(t('This link is outside the authorized document directories or uses an unsupported scheme.'))
}

async function backOrCloseArtifact() {
  const file = state.artifact
  if (!file) return
  if (file.threadKey !== selectedStateKey()) return
  const stack = file.backStack || [], previous = stack.at(-1)
  if (!previous) return closeArtifactRail()
  // openArtifact retains busy/dirty confirmation and existing canonical grants.
  return openArtifact(previous.file, { allowDetachedRoot:true, returnTool:previous.returnTool,
    viewState:previous.viewState, readerPosition:previous.position, backStack:stack.slice(0,-1) })
}

async function openArtifact(file, { allowDetachedRoot = false, returnTool = '', viewState = null, discardUnsaved = false, backStack = [], readerPosition = null, line } = {}) {
  if (largeMarkdownHost?.busy) return
  if (largeMarkdownHost?.dirty && state.artifact) state.artifact.dirty = true
  const thread = selectedThread()
  if (!thread?.cwd && !allowDetachedRoot) throw new Error(t('The current session has no project directory, so the file cannot be opened safely.'))
  const root = String(file.root || thread?.cwd || '')
  const sourceSessionKey = String(file.sourceSessionKey || '')
  if (!root) throw new Error(t('The current session has no project directory, so the file cannot be opened safely.'))
  const path = fuzzyFileLabel(file)
  const requestedEpubCfi = String(file.epubCfi || '')
  if (!path) throw new Error(t('The file path is empty.'))
  if (requestedEpubCfi && state.artifact?.format === 'epub' && state.artifact.root === root && state.artifact.path === path) {
    activateRightWorkspace('document')
    if (file.epubBookHash && file.epubBookHash !== state.artifact.hash) throw Error(t('The book has changed since this reference was captured'))
    if (largeMarkdownHost && state.artifact.format === 'epub') {
      if (file.readerReference) await largeMarkdownHost.navigateReference(file.readerReference)
      else await largeMarkdownHost.navigateLocation({kind:'epub',cfi:requestedEpubCfi})
    }
    else {
      state.artifact.readingState = { ...(state.artifact.readingState || {}), cfi: requestedEpubCfi }
      renderArtifact()
    }
    return
  }
  if (!discardUnsaved && state.artifact?.dirty && state.artifact.root === root && state.artifact.path === path) {
    activateRightWorkspace('document')
    if (line) await jumpArtifactToLine(line)
    return
  }
  if (!discardUnsaved && state.artifact?.dirty && (state.artifact.root !== root || state.artifact.path !== path)) {
    if (!confirm(t('The current document has unsaved changes. Open another file anyway?'))) return
  }
  const kind = reviewableFileKind(file)
  if (!kind) throw new Error(t('This file type cannot be opened in the document reviewer'))
  resetArtifactSearch()
  resetArtifactOutline()
  activateRightWorkspace('document')
  hideComposerMenu()
  closeActionMenus()
  $('#artifact-content').classList.add('hidden')
  $('#artifact-search-panel').classList.add('hidden')
  $('#artifact-error').classList.add('hidden')
  $('#artifact-loading').classList.remove('hidden')
  disposeLargeMarkdown()
  const requestId = randomId()
  state.artifact = { root, path, kind, readerReference: file.readerReference, readerFragment: file.readerFragment, requestId, threadKey: selectedStateKey(), returnTool, sourceSessionKey, backStack, readerPosition, loading: true }
  try {
    const response = await gatewayFetch('/studio/reader/open', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ root, path }),
    })
    if (!response.ok) {
      const result = await response.json().catch(() => null)
      const message = result?.error?.message || `HTTP ${response.status}`
      throw new Error(message)
    }
    const result = await response.json()
    if (state.artifact?.requestId !== requestId || state.artifact.threadKey !== selectedStateKey()) {
      releaseLargeMarkdown(result)
      return
    }
    if (!result.reader?.id || typeof result.reader.url !== 'string') throw Error(t('Invalid reader response'))
    let readingState
    if (result.format === 'epub') {
      try {
        if (!result.bookHash) throw Error(t('Invalid EPUB response'))
        if (file.epubBookHash && file.epubBookHash !== result.bookHash) throw Error(t('The book has changed since this reference was captured'))
        readingState = await loadEpubReadingState(root, path, result.bookHash)
        if (requestedEpubCfi) readingState.cfi = requestedEpubCfi
      } catch (error) { releaseLargeMarkdown(result); throw error }
      if (state.artifact?.requestId !== requestId || state.artifact.threadKey !== selectedStateKey()) { releaseLargeMarkdown(result); return }
    }
    let initialPresentation
    try { initialPresentation = await readerPresentationSettings({ ...result, readingState }) }
    catch (error) { releaseLargeMarkdown(result); throw error }
    if (state.artifact?.requestId !== requestId || state.artifact.threadKey !== selectedStateKey()) { releaseLargeMarkdown(result); return }
    state.artifact = { ...result, initialPresentation, readingState, hash: result.bookHash, largeMarkdown: result.reader, readerSourceAvailable: result.sourceAvailable,
      readerReference: file.readerReference, readerFragment: file.readerFragment, kind: 'large-markdown', requestId, threadKey: selectedStateKey(), returnTool, sourceSessionKey, backStack, readerPosition, loading: false }
    largeMarkdownFile = state.artifact
    state.artifactView = 'preview'
    if (viewState) {
      if (['preview', 'source', 'edit'].includes(viewState.view)) state.artifactView = state.artifact.readerSourceAvailable === false ? 'preview' : state.artifact.readOnly && viewState.view === 'edit' ? 'source' : viewState.view
      if (state.artifact.format === 'pdf') {
        state.artifact.page = viewState.page || 1
        state.artifact.pdfPresentation = viewState.pdfPresentation
      }
      state.artifactOutlineOpen = Boolean(viewState.outlineOpen)
      state.artifactOutlineFilter = viewState.outlineFilter || ''
      state.artifactOutlineCollapsed = new Set(viewState.outlineCollapsed || [])
      state.artifactSearch = viewState.search || ''
      state.artifactSearchOpen = Boolean(viewState.searchOpen)
    }
    await renderArtifact()
    if (viewState) requestAnimationFrame(() => {
      if (state.artifact?.requestId !== requestId || state.artifact.threadKey !== selectedStateKey()) return
      $('#artifact-content').scrollTop = viewState.scrollTop || 0
      $('#artifact-content').scrollLeft = viewState.scrollLeft || 0
    })
  } catch (error) {
    if (state.artifact?.requestId !== requestId || state.artifact.threadKey !== selectedStateKey()) return
    state.artifact = { ...state.artifact, loading: false, error: error?.message || String(error) }
    renderArtifact()
    throw error
  }
  // The reader may still be starting when another link replaces this file.
  // A failed jump on the current file must leave the document readable.
  if (line && state.artifact?.requestId === requestId) {
    try { await jumpArtifactToLine(line) }
    catch (error) { if (state.artifact?.requestId === requestId) throw error }
  }
}

async function refreshArtifact() {
  if (!state.artifact) return
  if (largeMarkdownHost?.busy) return
  if (largeMarkdownHost?.dirty) state.artifact.dirty = true
  if (state.artifact.dirty && !confirm(t('Reloading will discard unsaved changes. Continue?'))) return
  await openArtifact({ root: state.artifact.root, path: state.artifact.path, sourceSessionKey: state.artifact.sourceSessionKey }, { returnTool: state.artifact.returnTool, backStack: state.artifact.backStack, discardUnsaved: true })
}

function closeArtifactRail({ restoreMap = true, restoreWorkspace = true } = {}) {
  if (largeMarkdownHost?.busy) return false
  if (largeMarkdownHost?.dirty && state.artifact) state.artifact.dirty = true
  const sourceSessionKey = state.artifact?.sourceSessionKey || ''
  if (state.artifact?.dirty && !confirm(t('The current document has unsaved changes. Close it anyway?'))) return false
  const returnTool = restoreWorkspace ? state.artifact?.returnTool : ''
  const artifactThreadKey = state.artifact?.threadKey
  $('#artifact-rail').classList.add('hidden')
  disposeLargeMarkdown()
  resetArtifactOutline()
  state.artifact = null
  resetArtifactSearch()
  hideSelection()
  if (returnTool && artifactThreadKey === selectedStateKey()) {
    if (returnTool === 'resources') {
      openResources()
      return
    }
    Promise.resolve(openWorkspaceTool(returnTool, sourceSessionKey)).catch(showError)
    return
  }
  if (restoreMap && $('#annotation-rail').classList.contains('hidden') && $('#favorites-rail').classList.contains('hidden')) renderSessionMap()
  return true
}

function setArtifactView(view) {
  const file = state.artifact
  if (!file || file.kind !== 'large-markdown' || !['preview','source','edit'].includes(view)) return
  if (view !== 'preview' && file.readerSourceAvailable === false || view === 'edit' && file.readOnly) return
  return largeMarkdownHost?.setView(view).catch(showError)
}

function toggleArtifactSearch() {
  if ($('#artifact-search-toggle').classList.contains('hidden')) return
  state.artifactSearchOpen = !state.artifactSearchOpen
  $('#artifact-search-toggle').classList.toggle('active', state.artifactSearchOpen)
  $('#artifact-search-toggle').setAttribute('aria-expanded', String(state.artifactSearchOpen))
  $('#artifact-search-panel').classList.toggle('hidden', !state.artifactSearchOpen)
  if (state.artifactSearchOpen) requestAnimationFrame(() => $('#artifact-search-input').focus())
}

function toggleArtifactOutline() {
  if ($('#artifact-outline-toggle').classList.contains('hidden')) return
  setArtifactOutlineOpen(!state.artifactOutlineOpen)
}

function setArtifactOutlineOpen(open) {
  state.artifactOutlineOpen = Boolean(open)
  largeMarkdownHost?.setOutline(state.artifactOutlineOpen).catch(showError)
  $('#artifact-outline-toggle').classList.toggle('active', state.artifactOutlineOpen)
  $('#artifact-outline-toggle').setAttribute('aria-expanded', String(state.artifactOutlineOpen))
}

function handleArtifactNavigationKeydown(event) {
  if (event.defaultPrevented || document.querySelector('dialog[open]') || $('#artifact-rail').classList.contains('hidden')) return
  if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 'f' && state.artifactView !== 'edit' && $('#artifact-rail').contains(event.target)) {
    event.preventDefault()
    if (!state.artifactSearchOpen) toggleArtifactSearch()
    else $('#artifact-search-input').focus()
    return
  }
  if (event.key !== 'Escape') return
  if (state.artifactOutlineOpen && !$('#artifact-outline-toggle').classList.contains('hidden')) {
    event.preventDefault()
    setArtifactOutlineOpen(false)
  } else if (state.artifactSearchOpen) {
    event.preventDefault()
    state.artifactSearchOpen = false
    $('#artifact-search-panel').classList.add('hidden')
    $('#artifact-search-toggle').classList.remove('active')
    $('#artifact-search-toggle').setAttribute('aria-expanded', 'false')
  }
}

function resetArtifactOutline() {
  state.artifactOutlineFilter = ''
  state.artifactOutlineActiveId = ''
  state.artifactOutlineCollapsed = new Set()
  state.artifactOutlineOpen = false
  $('#artifact-outline-toggle')?.classList.add('hidden')
}

async function saveArtifact() {
  if (state.artifact?.kind === 'large-markdown' && !state.artifact.readOnly && await largeMarkdownHost?.save()) toast('File saved')
}

function renderArtifact() {
  const rail = $('#artifact-rail')
  const file = state.artifact
  if (!file) {
    rail.classList.add('hidden')
    resetArtifactSearch()
    return
  }
  if (state.activeRightWorkspace !== 'document') {
    rail.classList.add('hidden')
    return
  }
  applyRightRailWidth()
  rail.classList.remove('hidden')
  const artifactTitle = fileDisplayName(file.path)
  const artifactPath = file.relativePath || file.path
  $('#artifact-title').textContent = artifactTitle
  $('#artifact-title').title = artifactTitle
  $('#artifact-path').textContent = artifactPath
  $('#artifact-path').title = artifactPath
  const closeButton = $('#close-artifact')
  const previousDocument = file.backStack?.at(-1)
  const returnLabel = previousDocument ? t('Back to {file}', {file:fileDisplayName(previousDocument.file.path)}) : file.returnTool === 'files' ? t('Back to Files') : file.returnTool === 'review' ? t('Back to Git Review') : file.returnTool === 'resources' ? t('Back to Resources') : t('Close document')
  closeButton.classList.toggle('returning', Boolean(previousDocument || file.returnTool))
  closeButton.title = returnLabel
  closeButton.setAttribute('aria-label', returnLabel)
  $('#artifact-loading').classList.toggle('hidden', !file.loading)
  $('#artifact-error').classList.toggle('hidden', !file.error)
  $('#artifact-error-message').textContent = file.error || ''
  const largeMarkdownReady = !file.loading && !file.error && file.kind === 'large-markdown' && Boolean(file.largeMarkdown?.url)
  const initializing = largeMarkdownReady && !file.readerReady
  rail.classList.toggle('reader-initializing', initializing)
  $('#artifact-loading').classList.toggle('hidden', !file.loading && !initializing)
  const ready = largeMarkdownReady
  const content = $('#artifact-content')
  $('#artifact-reader-shell').classList.toggle('hidden', !ready)
  content.classList.toggle('hidden', !ready)
  const editable = largeMarkdownReady && !file.readOnly
  $('#artifact-title').textContent = `${fileDisplayName(file.path)}${file.dirty ? ' •' : ''}`
  $('#artifact-view-switch').classList.toggle('hidden', !largeMarkdownReady)
  $('#artifact-preview').disabled = !file.readerReady || Boolean(file.saving)
  $('#artifact-source').classList.toggle('hidden', largeMarkdownReady && file.readerSourceAvailable === false)
  $('#artifact-source').disabled = largeMarkdownReady && (!file.readerReady || Boolean(file.saving))
  $('#artifact-edit').disabled = largeMarkdownReady && (!file.readerReady || Boolean(file.saving))
  $('#close-artifact').disabled = largeMarkdownReady && Boolean(file.saving)
  $('#refresh-artifact').disabled = largeMarkdownReady && Boolean(file.saving)
  $('#artifact-preview').classList.toggle('active', state.artifactView === 'preview')
  $('#artifact-source').classList.toggle('active', state.artifactView === 'source')
  $('#artifact-edit').classList.toggle('active', state.artifactView === 'edit')
  $('#artifact-edit').classList.toggle('hidden', !editable)
  $('#artifact-save').classList.toggle('hidden', state.artifactView !== 'edit')
  $('#artifact-save').disabled = !file.readerReady || !file.dirty || Boolean(file.saving)
  const canSearch = largeMarkdownReady && state.artifactView !== 'edit'
  const canInlineSearch = canSearch
  if (!canInlineSearch) state.artifactSearchOpen = false
  $('#artifact-search-toggle').classList.toggle('hidden', !canSearch)
  $('#artifact-search-toggle').classList.toggle('active', canInlineSearch && state.artifactSearchOpen)
  $('#artifact-search-toggle').setAttribute('aria-expanded', String(canInlineSearch && state.artifactSearchOpen))
  $('#artifact-search-panel').classList.toggle('hidden', !canInlineSearch || !state.artifactSearchOpen)
  $('#artifact-search-input').setAttribute('placeholder', t('Search document content…'))
  $('#artifact-search-prev').title = t('Previous match')
  $('#artifact-search-prev').setAttribute('aria-label', t('Previous match'))
  $('#artifact-search-next').title = t('Next match')
  $('#artifact-search-next').setAttribute('aria-label', t('Next match'))
  if (!ready) {
    $('#artifact-outline-toggle').classList.add('hidden')
    return
  }
  if (largeMarkdownReady) {
    $('#artifact-outline-toggle').classList.toggle('hidden', !file.readerHasOutline)
    $('#artifact-outline-toggle').classList.toggle('active', state.artifactOutlineOpen)
    $('#artifact-outline-toggle').setAttribute('aria-expanded', String(state.artifactOutlineOpen))
    $('#artifact-search-toggle').disabled = !file.readerReady
    $('#artifact-outline-toggle').disabled = !file.readerHasOutline || Boolean(file.saving)
    $('#artifact-meta').textContent = `${file.lineCount == null ? formatFileSize(file.size) : t('{lines} lines · {size}', { lines: file.lineCount, size: formatFileSize(file.size) })}${file.readOnly ? ` · ${t('Read only')}` : ''}`
    $('#artifact-hint').textContent = file.readerStatus || ''
    content.className = 'artifact-content artifact-large-markdown'
    if (!largeMarkdownFrame || largeMarkdownFile !== file) {
      largeMarkdownFrame?.remove()
      largeMarkdownFile = file
      largeMarkdownFrame = document.createElement('iframe')
      largeMarkdownFrame.className = 'artifact-large-markdown-frame'
      largeMarkdownFrame.title = fileDisplayName(file.path)
      // Keep the child mapped while the shell masks its initial chrome.
      // The shell's loading cover masks initial chrome and restores input only
      // after the public initialization/settings/reference handshake completes.
      // Do not toggle iframe.inert: WebKit can retain a non-scrollable wheel region
      // after it is cleared. The loading cover and tab order gate input instead.
      largeMarkdownFrame.tabIndex = -1
      largeMarkdownFrame.setAttribute('aria-hidden','true')
      largeMarkdownFrame.setAttribute('sandbox', 'allow-scripts allow-same-origin allow-forms')
      largeMarkdownFrame.setAttribute('referrerpolicy', 'no-referrer')
      const readerUrl = new URL(file.largeMarkdown.url, document.baseURI)
      readerUrl.searchParams.set('notes', 'host')
      readerUrl.searchParams.set('selectionMenu', 'host')
      largeMarkdownFrame.src = readerUrl.href
      largeMarkdownFrame.addEventListener('load', syncLargeMarkdownTheme)
      content.replaceChildren(largeMarkdownFrame)
      const commentSelection = selection => ({ quote: selection.quote, copyText: selection.copyText, itemId: null, turnId: null,
        source: selection.location?.kind === 'epub' ? epubCommentSource({ root: file.root, filePath: file.path,
          bookHash: file.hash, cfiRange: selection.location.cfi, href: selection.location.href,
          chapterLabel: file.readingState?.chapterLabel, readerReference: selection })
          : documentCommentSource({ kind: 'fileRange', root: file.root, filePath: file.path,
          baseHash: selection.revision, startLine: selection.startLine, endLine: selection.endLine,
          readerReference: selection }) })
      readerSelectionHost = createReaderSelectionHost({
        onError: showError,
        onSelection: selection => setSelection(selection ? commentSelection(selection) : null, selection?.rect),
      })
      readerJqHost = createReaderJqHost($('#artifact-reader-shell'), $('#artifact-query-tools'), {
        translate: hostTranslate, onError: showError,
      })
      readerCommentHost = createReaderCommentHost({ onError: showError, open: id => view.openReaderComment?.(id) })
      largeMarkdownHost = createLargeMarkdownHost(largeMarkdownFrame, snapshot => {
        if (state.artifact !== file) return
        readerSelectionHost?.update(snapshot, largeMarkdownHost)
        readerJqHost?.update(snapshot, largeMarkdownHost)
        readerCommentHost?.update(snapshot, largeMarkdownHost, view.currentAnnotations?.() || [], file)
        if (snapshot.initialized && largeMarkdownFrame) {
          largeMarkdownFrame.tabIndex = 0
          largeMarkdownFrame.removeAttribute?.('aria-hidden')
        }
        if (file.format === 'epub' && snapshot.initialized && snapshot.formatState?.ready) {
          const next = snapshot.formatState
          const reading = { cfi: next.cfi, chapterLabel: next.chapterLabel, progress: next.progress,
            fontScale: next.fontScale, theme: next.theme, flow: next.flow, tocOpen: next.tocOpen }
          if (JSON.stringify(file.readingState) !== JSON.stringify(reading)) {
            file.readingState = reading
            scheduleEpubReadingState(file)
          }
        }
        if (file.format === 'pdf' && snapshot.formatState?.ready) {
          file.page = snapshot.formatState.page
          file.pdfPresentation = { zoom: snapshot.formatState.zoom, continuous: snapshot.formatState.continuous }
        }
        if (file.readerRevision && file.readerRevision !== snapshot.revision || snapshot.view === 'edit' && state.artifactView !== 'edit') resetArtifactSearch()
        if (snapshot.view !== state.artifactView) artifactSearchTarget = null
        file.readerRevision = snapshot.revision
        if (file.readerMatchCase == null && snapshot.capabilities?.search) file.readerMatchCase = snapshot.capabilities.search.defaultMatchCase !== false
        file.readerMatchCaseSupported = snapshot.capabilities?.search?.matchCase === true
        state.artifactSearchResult = snapshot.search?.query === state.artifactSearch && snapshot.search.matchCase === file.readerMatchCase ? snapshot.search : null
        file.readerSearchQueryBytes = snapshot.capabilities?.search?.queryBytes || 256
        file.readerSourceAvailable = snapshot.capabilities?.source
        file.readerReady = snapshot.ready
        file.readerReadingReady = snapshot.readingReady
        file.readerHasOutline = snapshot.hasOutline
        file.dirty = Boolean(snapshot.dirty)
        file.saving = Boolean(snapshot.busy)
        file.readerStatus = snapshot.status
        if (snapshot.size != null) file.size = snapshot.size
        if (snapshot.lineCount != null) file.lineCount = snapshot.lineCount
        if (snapshot.view) state.artifactView = snapshot.view
        if (snapshot.outlineOpen != null) state.artifactOutlineOpen = snapshot.outlineOpen
        if (snapshot.error) file.error = snapshot.error
        renderArtifact()
      }, selection => {
        if (state.artifact !== file) return
        void readerSelectionHost?.capture(selection)
      }, { translate: hostTranslate, initialView: state.artifactView, onOpenRequested: () => openResources(),
        onCommentRequested: payload => readerCommentHost?.open(payload),
        onError: showError, onLinkRequested: reference => openReaderLink(file, reference),
        initialReference: file.readerReference, initialFragment: file.readerFragment, initialPosition: file.readerPosition,
        presentation: { ...file.initialPresentation, ...(file.format === 'epub' ? { epub: { theme: file.readingState?.theme || 'light',
          flow: file.readingState?.flow || 'paginated', fontScale: file.readingState?.fontScale || 1,
          typography: readingTypography() } } : file.format === 'pdf' && file.pdfPresentation ? { pdf: file.pdfPresentation } : {}) },
        initialLocation: file.readerReference ? undefined : file.format === 'epub' && file.readingState?.cfi
          ? {kind:'epub',cfi:file.readingState.cfi}
          : file.format === 'pdf' && file.page ? {kind:'pdf',pages:[{page:file.page,rects:[{x:0,y:0,width:1,height:0.000001}]}]} : undefined,
      })
      delete file.readerReference
      delete file.readerPosition
      delete file.readerFragment
    }
    syncLargeMarkdownTheme()
    syncCommentMarks()
    renderArtifactSearchStatus()
    return
  }
}

async function loadEpubReadingState(root, path, bookHash) {
  const response = await gatewayFetch('/studio/epub/state', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ root, path, bookHash }),
  })
  if (response.status === 204) return {}
  if (!response.ok) {
    const result = await response.json().catch(() => null)
    throw new Error(result?.error?.message || `HTTP ${response.status}`)
  }
  return response.json()
}

function scheduleEpubReadingState(file) {
  clearTimeout(epubReadingStateTimer)
  epubReadingStateTimer = setTimeout(() => {
    epubReadingStateTimer = null
    persistEpubReadingState(file).catch((error) => reportClientError(new Error(`EPUB reading state: ${error?.message || error}`)))
  }, 450)
}

async function persistEpubReadingState(file) {
  if (!file?.readingState || !file.hash) return
  const reading = file.readingState
  const response = await gatewayFetch('/studio/epub/state', {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      root: file.root,
      path: file.path,
      bookHash: file.hash,
      cfi: reading.cfi || '',
      chapterLabel: reading.chapterLabel || '',
      progress: Number(reading.progress) || 0,
      fontScale: Number(reading.fontScale) || 1,
      theme: reading.theme || 'light',
      flow: reading.flow || 'paginated',
      tocOpen: Boolean(reading.tocOpen),
    }),
  })
  if (!response.ok) {
    const result = await response.json().catch(() => null)
    throw new Error(result?.error?.message || `HTTP ${response.status}`)
  }
}

async function reopenEpubComment(anchor) {
  await openArtifact({
    root: anchor.root || selectedThread()?.cwd,
    path: anchor.filePath,
    epubCfi: anchor.cfiRange,
    epubBookHash: anchor.bookHash,
    readerReference: anchor.readerReference,
  })
}

function resetArtifactSearch() {
  ++artifactSearchGeneration; ++artifactSearchActivation
  artifactSearchTarget = null
  state.artifactSearch = ''
  state.artifactSearchResult = null
  state.artifactSearchError = ''
  state.artifactSearchPending = false
  state.artifactSearchOpen = false
  const searchInput = $('#artifact-search-input')
  if (searchInput) searchInput.value = ''
  $('#artifact-search-toolbar')?.classList.remove('hidden')
  $('#artifact-search-panel')?.classList.add('hidden')
  $('#artifact-search-toggle')?.classList.remove('active')
  $('#artifact-search-toggle')?.setAttribute('aria-expanded', 'false')
  renderArtifactSearchStatus()
  clearTimeout(artifactSearchTimer)
}

const searchCancelled = error => error?.name === 'AbortError' || error?.code === 'CANCELLED'

function handleArtifactSearchInput(event) {
  const own = ++artifactSearchGeneration
  ++artifactSearchActivation; artifactSearchTarget = null
  const query = state.artifactSearch = event.target.value
  clearTimeout(artifactSearchTimer)
  state.artifactSearchResult = null
  state.artifactSearchError = ''
  state.artifactSearchPending = Boolean(query)
  const file = state.artifact, host = largeMarkdownHost, matchCase = file?.readerMatchCase
  renderArtifactSearchStatus()
  if (file?.kind !== 'large-markdown' || !host) return
  // Invalidate old highlights immediately, including during debounce and invalid
  // new input. The empty string clears; whitespace remains a literal query.
  const clearing = host.clearSearch().catch(error => {
    if (!searchCancelled(error) && own === artifactSearchGeneration && state.artifact === file) {
      state.artifactSearchError = String(error.message || error)
      renderArtifactSearchStatus()
    }
  })
  if (!query) return
  if (new TextEncoder().encode(query).length > (file.readerSearchQueryBytes || 256)) {
    state.artifactSearchPending = false
    state.artifactSearchError = t('Search query must be at most {count} UTF-8 bytes', { count: file.readerSearchQueryBytes || 256 })
    renderArtifactSearchStatus()
    return
  }
  artifactSearchTimer = setTimeout(async () => {
    try {
      await clearing
      if (own !== artifactSearchGeneration || state.artifact !== file) return
      const result = await host.search(query, 0, matchCase)
      if (own !== artifactSearchGeneration || state.artifact !== file) return
      state.artifactSearchPending = false
      if (result.available && artifactSearchTarget === null) scrollArtifactSearchToMatch(0)
    } catch (error) {
      if (!searchCancelled(error) && own === artifactSearchGeneration && state.artifact === file) state.artifactSearchError = String(error.message || error)
    } finally {
      if (own === artifactSearchGeneration && state.artifact === file) {
        state.artifactSearchPending = false
        renderArtifactSearchStatus()
      }
    }
  }, 140)
}

function handleArtifactSearchKeydown(event) {
  if (event.key !== 'Enter' || event.isComposing) return
  event.preventDefault()
  navigateArtifactSearch(event.shiftKey ? -1 : 1)
}

function renderArtifactSearchStatus() {
  const summary = $('#artifact-search-summary'), result = state.artifactSearchResult
  if (!summary) return
  const checkbox = $('#artifact-search-match-case')
  if (checkbox) { checkbox.checked = state.artifact?.readerMatchCase !== false; checkbox.disabled = !state.artifact?.readerMatchCaseSupported }
  const available = result?.available || 0
  const active = Boolean(state.artifactSearch && state.artifact?.kind === 'large-markdown' && state.artifactView !== 'edit')
  const loading = state.artifactSearchPending || result?.loading
  const error = state.artifactSearchError || result?.error?.message
  summary.textContent = !active ? '' : error || (loading && !available ? t('Searching…') : available
    ? t('{current} / {total}', { current: result.current == null ? 0 : result.current + 1, total: `${result.total}${result.totalExact ? '' : '+'}` })
    : t('No matches found'))
  if (active && available && !result.totalExact) summary.textContent += ` · ${t('Search result limit reached')}`
  const unit = state.artifact?.format === 'pdf' ? 'matching pages' : state.artifact?.format === 'epub' ? 'matching passages' : 'matches'
  summary.title = active && available ? t(`{current} of {total} ${unit}`, { current: result.current == null ? 0 : result.current + 1, total: `${result.total}${result.totalExact ? '' : '+'}` }) : summary.textContent
  summary.setAttribute('aria-busy', String(Boolean(active && loading)))
  // Keep navigation available during activation: repeated input updates the
  // desired ordinal while the SDK cancels older work. Displayed current remains
  // the authoritative SDK value, never an optimistic navigation claim.
  $('#artifact-search-prev').disabled = !active || !available
  $('#artifact-search-next').disabled = !active || !available
}

function scrollArtifactSearchToMatch(index) {
  const result = state.artifactSearchResult, host = largeMarkdownHost, file = state.artifact
  if (!result?.available || !host || state.artifactView === 'edit') return
  const target = ((index % result.available) + result.available) % result.available
  artifactSearchTarget = target
  state.artifactSearchError = ''
  const own = ++artifactSearchActivation
  void host.activateSearch(result, target).catch(error => {
    if (!searchCancelled(error) && own === artifactSearchActivation && state.artifact === file) state.artifactSearchError = String(error.message || error)
  }).finally(() => {
    if (own === artifactSearchActivation && state.artifact === file) {
      artifactSearchTarget = null
      renderArtifactSearchStatus()
    }
  })
}

function navigateArtifactSearch(step) {
  const result = state.artifactSearchResult
  if (!result?.available) return
  const current = artifactSearchTarget ?? result.current
  scrollArtifactSearchToMatch(current == null ? (step < 0 ? result.available - 1 : 0) : current + step)
}

function syncCommentMarks() {
  readerCommentHost?.refresh(view.currentAnnotations?.() || [], state.artifact)
}

function formatFileSize(value) {
  const bytes = Number(value) || 0
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes < 10 * 1024 ? 1 : 0)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}

  async function jumpArtifactToLine(line) {
    if (!state.artifact || !Number.isSafeInteger(Number(line)) || Number(line) < 1) return
    const file = state.artifact
    const host = largeMarkdownHost
    if (host) {
      await host.ready
      if (state.artifact !== file || largeMarkdownHost !== host) throw Error('Document changed before navigation')
      await host.navigateLine(Number(line))
    }
  }

  async function goToPdfPage(page) {
    if (state.artifact?.format !== 'pdf' || !largeMarkdownHost) return
    await largeMarkdownHost.ready
    return largeMarkdownHost.navigateLocation({kind:'pdf',pages:[{page,rects:[{x:0,y:0,width:1,height:0.000001}]}]})
  }

  return {
    bind,
    close: closeArtifactRail,
    back: backOrCloseArtifact,
    goToPdfPage,
    jumpToLine: jumpArtifactToLine,
    open: openArtifact,
    refresh: refreshArtifact,
    syncCommentMarks,
    syncPresentation: syncLargeMarkdownTheme,
    render: renderArtifact,
    reopenEpubSource: reopenEpubComment,
    save: saveArtifact,
    setView: setArtifactView,
  }
}
