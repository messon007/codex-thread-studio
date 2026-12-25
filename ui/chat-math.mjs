// Generated from ui-src; run npm run build:ui. Do not edit.
// Match the reader's per-formula source budget before handing text to KaTeX.
const maxLength = 4096;
const inlineStart = /\\[([]|\$/;
const blockStart = /\n {0,3}(?:\[[ \t]*\n|\\\[|\$\$)/;
export function mayContainChatMath(source) {
    return inlineStart.test(source) || /^ {0,3}\[[ \t]*\r?$/m.test(source);
}
function formula(source, block) {
    const input = source.slice(0, maxLength + 12);
    const indent = block ? /^ {0,3}/.exec(input)[0].length : 0;
    const body = input.slice(indent);
    const opener = body.startsWith('$') && !body.startsWith('$$') ? '$' : body.slice(0, 2);
    let match;
    if (opener === '\\[')
        match = /^\\\[([\s\S]*?)\\\]/.exec(body);
    else if (opener === '$$')
        match = /^\$\$([\s\S]*?)\$\$/.exec(body);
    else if (block && body.startsWith('[')) {
        // Some clients strip the escapes in \[ ... \]. Require a TeX command
        // and standalone brackets so links, task lists and arrays stay literal.
        match = /^\[[ \t]*\r?\n([\s\S]*?)\r?\n[ \t]*\]/.exec(body);
        if (!match || !/\\[a-z]+/i.test(match[1]) || /["\[\]]/.test(match[1]))
            return;
    }
    else if (!block && opener === '\\(')
        match = /^\\\((.*?)\\\)/.exec(body);
    else if (!block && opener === '$') {
        match = /^\$(?!\s)((?:\\.|[^$\\\r\n])+?)\$(?![\da-zA-Z_])/.exec(body);
        if (!match || /\s$/.test(match[1]))
            return;
    }
    if (!match)
        return;
    const end = indent + match[0].length;
    if (block && !/^[ \t]*(?:\r?\n|$)/.test(source.slice(end)))
        return;
    const text = match[1].trim();
    if (!text || text.length > maxLength || text.includes('\x60'))
        return;
    return { raw: source.slice(0, end), text, display: opener !== '$' && opener !== '\\(' };
}
function mathSlot(text, display) {
    const escaped = text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
    return '<span class="chat-math math-' + (display ? 'display' : 'inline') + '">' + escaped + '</span>';
}
function mathExtension(block) {
    const name = block ? 'chatMathBlock' : 'chatMathInline';
    return {
        name,
        level: block ? 'block' : 'inline',
        start(source) {
            const index = source.search(block ? blockStart : inlineStart);
            return index < 0 ? undefined : index + (block ? 1 : 0);
        },
        tokenizer(source) {
            if (this.lexer.state.inRawBlock || this.lexer.state.inLink)
                return;
            const token = formula(source, block);
            if (token)
                return { type: name, ...token };
            if (!block && source.startsWith('$$'))
                return { type: 'text', text: '$$', raw: '$$' };
            return undefined;
        },
        renderer(token) { return mathSlot(token.text, token.display); },
    };
}
export const chatMathExtensions = [mathExtension(true), mathExtension(false)];
// Prompts remain plain text. Skip code and escaped delimiters without
// interpreting arbitrary Markdown or HTML in the user's message.
export function renderChatPrompt(source, escape) {
    if (!mayContainChatMath(source))
        return escape(source);
    const candidates = /^ {0,3}\[|\\[([]|\\.|[$]{1,2}|\x60+|^ {0,3}~{3,}/gm;
    let html = '';
    let offset = 0;
    for (let match; (match = candidates.exec(source));) {
        const marker = match[0].trimStart();
        if (marker.startsWith('\x60') || marker.startsWith('~')) {
            const end = source.indexOf(marker, candidates.lastIndex);
            if (end < 0 && marker.length >= 3)
                break;
            if (end >= 0)
                candidates.lastIndex = end + marker.length;
            continue;
        }
        const token = formula(source.slice(match.index), marker === '[');
        if (!token)
            continue;
        html += escape(source.slice(offset, match.index)) + mathSlot(token.text, token.display);
        offset = candidates.lastIndex = match.index + token.raw.length;
    }
    return html + escape(source.slice(offset));
}
