//! Adapted from MarkNoria core/markdown.rs on Studio main 7f8241e.
//! Keep parser offsets stable for native Copy, annotations and search.
//! Raw HTML remains inert and mixed dollar delimiters are left untouched.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::{borrow::Cow, ops::Range};

// Both TeX delimiter styles are two bytes. Use the display tokenizer for
// either so we preserve every original byte offset, then restore inline mode
// for the events that came from `\\(...\\)`.
pub(super) fn tex_delimiters(source: &str, options: Options) -> (Cow<'_, str>, Vec<usize>) {
    if !options.contains(Options::ENABLE_MATH)
        || !(source.contains("\\(") || source.contains("\\["))
    {
        return (Cow::Borrowed(source), Vec::new());
    }
    let mut normalized = None;
    let mut inline = Vec::new();
    let mut scope = None;
    let mut protected = Vec::new();
    let mut raw_code = false;
    for (event, span) in Parser::new_ext(source, options).into_offset_iter() {
        match event {
            Event::Start(Tag::Paragraph | Tag::Heading { .. } | Tag::TableCell) => {
                scope = Some(span.start);
                protected.clear();
                raw_code = false;
            }
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::TableCell) => {
                if let Some(start) = scope.take() {
                    normalize_tex_scope(
                        source,
                        start..span.end,
                        &protected,
                        &mut normalized,
                        &mut inline,
                    );
                }
            }
            Event::Start(Tag::Link { .. } | Tag::Image { .. })
            | Event::Code(_)
            | Event::InlineMath(_)
            | Event::DisplayMath(_)
                if scope.is_some() =>
            {
                protected.push(span);
            }
            Event::Html(value) | Event::InlineHtml(value) if scope.is_some() => {
                protected.push(span);
                // The native reader keeps raw HTML inert. Restrict this
                // check to parser-owned tags, with no HTML rendering dependency.
                let tag = value.trim_start_matches('<');
                let name = tag
                    .trim_start_matches('/')
                    .split([' ', '\t', '\r', '\n', '>', '/'])
                    .next()
                    .unwrap_or("");
                if name.eq_ignore_ascii_case("code") || name.eq_ignore_ascii_case("pre") {
                    raw_code = !tag.starts_with('/');
                }
            }
            _ if raw_code && scope.is_some() => protected.push(span),
            _ => {}
        }
    }
    (
        normalized.map_or(Cow::Borrowed(source), |bytes| {
            Cow::Owned(String::from_utf8(bytes).unwrap())
        }),
        inline,
    )
}

fn normalize_tex_scope(
    source: &str,
    span: Range<usize>,
    protected: &[Range<usize>],
    normalized: &mut Option<Vec<u8>>,
    inline: &mut Vec<usize>,
) {
    let bytes = source.as_bytes();
    let mut protected = protected.iter().peekable();
    let mut opening = None;
    let mut at = span.start;
    while at + 1 < span.end {
        while protected.peek().is_some_and(|range| range.end <= at) {
            protected.next();
        }
        if let Some(range) = protected.peek().filter(|range| range.start <= at) {
            at = range.end;
            opening = None;
            continue;
        }
        if matches!(bytes[at], b'\n' | b'\r') && opening.is_some_and(|(_, inline)| inline) {
            opening = None;
        }
        if bytes[at] != b'\\' {
            at += 1;
            continue;
        }
        match bytes[at + 1] {
            b'(' | b'[' if opening.is_none() => opening = Some((at, bytes[at + 1] == b'(')),
            b')' | b']' => {
                if let Some((start, is_inline)) =
                    opening.filter(|&(_, inline)| inline == (bytes[at + 1] == b')'))
                {
                    opening = None;
                    if !source[start + 2..at].trim().is_empty()
                        && !source[start + 2..at].contains('$')
                    {
                        let output = normalized.get_or_insert_with(|| bytes.to_vec());
                        output[start..start + 2].copy_from_slice(b"$$");
                        output[at..at + 2].copy_from_slice(b"$$");
                        if is_inline {
                            inline.push(start);
                        }
                    }
                }
            }
            _ => {}
        }
        at += 2;
    }
}

pub(super) fn restore_inline_math<'a>(
    event: Event<'a>,
    start: usize,
    inline: &[usize],
) -> Event<'a> {
    match event {
        Event::DisplayMath(value) if inline.binary_search(&start).is_ok() => {
            Event::InlineMath(value)
        }
        event => event,
    }
}

#[cfg(test)]
mod tests {
    use crate::{parse_text, BlockKind};
    #[test]
    fn mixed_delimiters_keep_original_spans_and_display_mode() {
        let source = r#"Inline $\gamma + x^2$ and \(\beta \ge 0\), with a readable TARGET anchor.

\[\begin{aligned}a &= b + c \\ d &= e + f\end{aligned}\]

$$T_{\mathrm{同步}} = T_{\mathrm{计算}} + T_{\mathrm{通信}}$$

| Expression | Meaning |
| --- | --- |
| \(E = mc^2\) | Energy |
| $\alpha + \beta$ | Sum |
"#;
        let blocks = parse_text(source).unwrap();
        let BlockKind::Paragraph(text) = &blocks[0].kind else {
            panic!()
        };
        assert_eq!(text.math.len(), 2);
        assert_eq!(text.plain, source.lines().next().unwrap());
        let span = &text.math[1];
        assert!(!span.display);
        assert_eq!(&text.plain[span.body.clone()], r"\beta \ge 0");
        assert_eq!(
            &source[span.source.start..span.source.end],
            r"\(\beta \ge 0\)"
        );
        for block in &blocks[1..3] {
            let BlockKind::Diagram { kind, source: body } = &block.kind else {
                panic!()
            };
            assert_eq!(kind, "math");
            assert_eq!(
                body,
                &source[block.source.start + 2..block.source.start + 2 + body.len()]
            );
        }
        let BlockKind::Table { rows, .. } = &blocks[3].kind else {
            panic!()
        };
        for row in rows {
            let cell = &row.cells[0].content;
            let span = &cell.math[0];
            assert_eq!(
                &cell.plain[span.range.clone()],
                &source[span.source.start..span.source.end]
            );
        }
    }
    #[test]
    fn protected_regions_and_malformed_delimiters_remain_text() {
        let input = r#"设 \(x\) 是提示，\(r_\phi\) 是评分。 `\(literal\)` <code>\(raw\)</code> [\(link\)](safe.md)

\\(escaped\\) and \(unmatched.

\(across
lines\)

~~~rust
\[literal\]
~~~"#;
        let blocks = parse_text(input).unwrap();
        let BlockKind::Paragraph(text) = &blocks[0].kind else {
            panic!()
        };
        assert_eq!(text.math.len(), 2);
        assert_eq!(&text.plain[text.math[1].body.clone()], r"r_\phi");
        for block in &blocks[1..3] {
            let BlockKind::Paragraph(body) = &block.kind else {
                panic!()
            };
            assert!(body.math.is_empty());
        }
        assert!(matches!(&blocks[3].kind, BlockKind::Code { .. }));
    }
    #[test]
    fn utf8_crlf_multiline_display_and_adjacent_digits() {
        let source = "中文😀 \\(x\\)2\r\n\r\n\\[\r\na+b\r\n\\]";
        let blocks = parse_text(source).unwrap();
        let BlockKind::Paragraph(text) = &blocks[0].kind else {
            panic!()
        };
        assert_eq!(&text.plain[text.math[0].body.clone()], "x");
        assert!(
            matches!(&blocks[1].kind,BlockKind::Diagram{source,kind} if kind=="math" && source.trim()=="a+b")
        );
        assert_eq!(blocks[1].source.line, 3);
    }
}
