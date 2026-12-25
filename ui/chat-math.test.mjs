import test from 'node:test'
import assert from 'node:assert/strict'
import { markdownParserForSource } from './diagram-source.mjs'
import { renderChatPrompt } from './chat-math.mjs'

const markdown = source => markdownParserForSource(source).parse(source)
const prompt = source => renderChatPrompt(source, text => text.replaceAll('<', '&lt;'))
const diffuse = String.raw`I=\max(0,\mathbf N\cdot\mathbf L)`

for (const render of [markdown, prompt]) {
  test(render.name + ' renders the diffuse equation with explicit or stripped display escapes', () => {
    for (const [open, close] of [['[', ']'], ['\\[', '\\]'], ['$$', '$$']]) {
      const source = ['计算光照强度系数。', open, diffuse, close, '公式说明'].join('\r\n')
      assert.ok(render(source).includes('<span class="chat-math math-display">' + diffuse + '</span>'))
    }
  })

  test(render.name + ' preserves inline math and escapes untrusted formula text', () => {
    const output = render(String.raw`行内 \(x_1 < y^2\) 和 $z$，显示 $$a & b$$ 以及 $<img src=x>$`)
    assert.match(output, /math-inline">x_1 &lt; y\^2<\/span>/)
    assert.match(output, /math-inline">z<\/span>/)
    assert.match(output, /math-display">a &amp; b<\/span>/)
    assert.ok(output.includes('&lt;img src=x&gt;'))
    assert.ok(!output.includes('<img'))
  })

  test(render.name + ' leaves code, currency, links, arrays and unfinished formulas alone', () => {
    for (const source of [
      '`$x$` and `\\(y\\)`', '```tex\n$$a$$\n```', '~~~sh\n$x$\n~~~',
      '[docs](./docs)\n- [x] done', '[$5](item) and $20', 'price $5 or $10',
      '$HOME:$PATH', '\\$escaped\\$', '[\n1,2,3\n]', '[\n"C:\\temp"\n]',
      '$$x$', '$x', '\\[x', '$' + 'x'.repeat(4097) + '$',
    ]) assert.doesNotMatch(render(source), /chat-math/, source.slice(0, 80))
  })
}

test('prompts keep plain text around formulas', () => {
  assert.equal(prompt('**bold** <b> $x$'), '**bold** &lt;b> <span class="chat-math math-inline">x</span>')
})

test('Markdown formatting, TeX and PlantUML coexist without parsing diagram code as math', () => {
  const html = markdown('**$a_1$**\n\n@startuml\nAlice -> Bob: $x$\n@enduml')
  assert.match(html, /<strong><span class="chat-math math-inline">a_1<\/span><\/strong>/)
  assert.match(html, /language-plantuml/)
  assert.equal(html.match(/chat-math/g).length, 1)
})
