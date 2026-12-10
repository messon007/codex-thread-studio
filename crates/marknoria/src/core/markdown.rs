//! GFM text extensions over the existing source-offset-preserving parser.
use linkify::{LinkFinder, LinkKind};
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd, TextMergeStream};
use std::{borrow::Cow, io, ops::Range};

// Both TeX delimiter styles are two bytes. Use the display tokenizer for
// either so we preserve every original byte offset, then restore inline mode
// for the events that came from `\\(...\\)`.
pub(super) fn tex_delimiters(source: &str, options: Options) -> (Cow<'_, str>, Vec<usize>) {
    if !options.contains(Options::ENABLE_MATH) || !(source.contains("\\(") || source.contains("\\[")) {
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
                    normalize_tex_scope(source, start..span.end, &protected, &mut normalized, &mut inline);
                }
            }
            Event::Start(Tag::Link { .. } | Tag::Image { .. })
            | Event::Code(_) | Event::InlineMath(_) | Event::DisplayMath(_) if scope.is_some() => {
                protected.push(span);
            }
            Event::Html(value) | Event::InlineHtml(value) if scope.is_some() => {
                protected.push(span);
                for (kind, opening) in super::markdown_html::scopes(&value) {
                    if matches!(kind, super::markdown_html::Scope::Code | super::markdown_html::Scope::Pre) {
                        raw_code = opening;
                    }
                }
            }
            _ if raw_code && scope.is_some() => protected.push(span),
            _ => {}
        }
    }
    (normalized.map_or(Cow::Borrowed(source), |bytes| Cow::Owned(String::from_utf8(bytes).unwrap())), inline)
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
        if bytes[at] == b'\n' && opening.is_some_and(|(_, inline)| inline) {
            opening = None;
        }
        if bytes[at] != b'\\' {
            at += 1;
            continue;
        }
        match bytes[at + 1] {
            b'(' | b'[' if opening.is_none() => opening = Some((at, bytes[at + 1] == b'(')),
            b')' | b']' => {
                if let Some((start, is_inline)) = opening
                    && is_inline == (bytes[at + 1] == b')')
                {
                    opening = None;
                    if !source[start + 2..at].trim().is_empty() {
                        let output = normalized.get_or_insert_with(|| bytes.to_vec());
                        output[start..start + 2].copy_from_slice(b"$$");
                        output[at..at + 2].copy_from_slice(b"$$");
                        if is_inline { inline.push(start); }
                    }
                }
            }
            _ => {}
        }
        at += 2;
    }
}

pub(super) fn restore_inline_math<'a>(event: Event<'a>, start: usize, inline: &[usize]) -> Event<'a> {
    match event {
        Event::DisplayMath(value) if inline.binary_search(&start).is_ok() => Event::InlineMath(value),
        event => event,
    }
}

/// Linkify scans linearly. Work is limited by the existing indivisible page and
/// event budgets; source ranges are deliberately not rewritten by this renderer.
pub(super) fn autolinks<'a>(events: Vec<Event<'a>>) -> io::Result<Vec<Event<'a>>> {
    autolinks_bounded(events, super::MAX_EVENTS)
}

// The source audit renders a complete table, rather than one interactive page.
// Its input is already source-bounded; allow the original events plus at most
// four generated events per text byte. Page rendering retains MAX_EVENTS.
pub(super) fn audit_autolinks<'a>(events: Vec<Event<'a>>) -> io::Result<Vec<Event<'a>>> {
    let budget = events.iter().fold(events.len(), |budget, event| {
        budget.saturating_add(match event { Event::Text(text) => text.len().saturating_mul(4), _ => 0 })
    });
    autolinks_bounded(events, budget)
}

fn autolinks_bounded<'a>(events: Vec<Event<'a>>, budget: usize) -> io::Result<Vec<Event<'a>>> {
    let mut finder = LinkFinder::new();
    finder.url_must_have_scheme(false);
    let mut output = Vec::with_capacity(events.len());
    let mut protected = 0usize;
    let mut raw_scopes = Vec::new();
    for event in TextMergeStream::new(events.into_iter()) {
        if let Event::Html(value) | Event::InlineHtml(value) = &event {
            for (scope, open) in super::markdown_html::scopes(value) {
                if open {
                    if raw_scopes.len() >= super::MAX_EVENTS {
                        return Err(super::invalid("Raw HTML scope budget exceeded"));
                    }
                    raw_scopes.push(scope);
                } else if let Some(index) = raw_scopes.iter().rposition(|item| *item == scope) {
                    raw_scopes.truncate(index);
                }
            }
        }
        match &event {
            Event::Start(Tag::Link { .. } | Tag::Image { .. } | Tag::CodeBlock(_)) => {
                protected += 1
            }
            Event::End(TagEnd::Link | TagEnd::Image | TagEnd::CodeBlock) => {
                protected = protected.saturating_sub(1)
            }
            _ => {}
        }
        if let Event::Text(text) = &event {
            if protected == 0 && raw_scopes.is_empty() {
                let mut end = 0;
                for link in finder.links(text) {
                    let value = link.as_str();
                    let lower = value.to_ascii_lowercase();
                    let (kind, href) = match link.kind() {
                        LinkKind::Email => (LinkType::Email, value.to_owned()),
                        LinkKind::Url
                            if lower.starts_with("http://") || lower.starts_with("https://") =>
                        {
                            (LinkType::Autolink, value.to_owned())
                        }
                        LinkKind::Url if lower.starts_with("www.") => {
                            (LinkType::Autolink, format!("http://{value}"))
                        }
                        _ => continue,
                    };
                    if link.start() > end {
                        output.push(Event::Text(text[end..link.start()].to_owned().into()));
                    }
                    output.push(Event::Start(Tag::Link {
                        link_type: kind,
                        dest_url: href.into(),
                        title: "".into(),
                        id: "".into(),
                    }));
                    output.push(Event::Text(value.to_owned().into()));
                    output.push(Event::End(TagEnd::Link));
                    end = link.end();
                    if output.len() > budget {
                        return Err(super::invalid("Autolinks exceed the page event budget"));
                    }
                }
                if end > 0 {
                    if end < text.len() {
                        output.push(Event::Text(text[end..].to_owned().into()));
                    }
                    continue;
                }
            }
        }
        output.push(event);
        if output.len() > budget {
            return Err(super::invalid("Markdown exceeds the page event budget"));
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulldown_cmark::html;
    #[test]
    fn tex_delimiters_preserve_offsets_and_literal_code() {
        let source = r#"设 \(x\) 是提示，\(r_\phi\) 是评分。 `\(literal\)` <code>\(raw\)</code>

\[
J(\theta)=\mathbb E_x\left[ r_\phi(x) \right].
\]

\\(escaped\\) and \(unmatched.

```tex
\[literal\]
```"#;
        let options = super::super::markdown_options(true);
        let (normalized, inline) = tex_delimiters(source, options);
        assert_eq!(normalized.len(), source.len());
        assert!(normalized.contains(r"`\(literal\)` <code>\(raw\)</code>"));
        assert!(normalized.contains(r"\\(escaped\\) and \(unmatched."));
        assert!(normalized.contains(r"\[literal\]"));
        let math: Vec<_> = Parser::new_ext(&normalized, options).into_offset_iter()
            .filter_map(|(event, span)| match restore_inline_math(event, span.start, &inline) {
                Event::InlineMath(value) => Some((true, value.into_string(), &source[span])),
                Event::DisplayMath(value) => Some((false, value.into_string(), &source[span])),
                _ => None,
            }).collect();
        assert_eq!(math.len(), 3, "{math:?}");
        assert_eq!(math[0], (true, "x".into(), r"\(x\)"));
        assert_eq!(math[1], (true, r"r_\phi".into(), r"\(r_\phi\)"));
        assert!(math[2].2.starts_with("\\[\n") && math[2].2.ends_with("\\]") && !math[2].0);
    }

    #[test]
    fn extended_links_preserve_literals_and_never_nest() {
        let source = "URL https://example.org/a_(b). www.example.org/x, me@example.org.\n\n`www.code.org` [www.label.org](https://target.org) ![www.alt.org](image.png)\n\n```txt\nhttps://code.example.org\n```\n\nexample.org javascript:alert(1) <span>www.raw.org</span>";
        let events = Parser::new_ext(source, Options::ENABLE_TABLES).collect();
        let mut output = String::new();
        html::push_html(&mut output, autolinks(events).unwrap().into_iter());
        assert!(output.contains("href=\"https://example.org/a_(b)\""));
        assert!(output.contains("href=\"http://www.example.org/x\""));
        assert!(output.contains("href=\"mailto:me@example.org\""));
        assert!(
            !output.contains("href=\"http://www.code.org")
                && !output.contains("href=\"http://www.label.org")
        );
        assert!(
            !output.contains("href=\"http://www.alt.org")
                && !output.contains("href=\"https://code.example.org")
        );
        assert!(
            !output.contains("href=\"http://example.org") && !output.contains("href=\"javascript:")
        );
        assert!(!output.contains("<a href=\"https://target.org\"><a"));
    }
    #[test]
    fn raw_anchor_and_code_text_are_not_autolinked_again() {
        let source = "Inline <a href='https://target.example'>www.raw-label.example</a> and <code>www.raw-code.example</code> then www.allowed.example.";
        let events = Parser::new_ext(source, Options::empty()).collect();
        let mut html = String::new();
        pulldown_cmark::html::push_html(
            &mut html,
            autolinks(events)
                .unwrap()
                .into_iter()
                .map(super::super::inert_event),
        );
        assert!(html.contains(">www.raw-label.example</a>"));
        assert!(html.contains("<code>www.raw-code.example</code>"));
        assert!(
            !html.contains("http://www.raw-label.example")
                && !html.contains("http://www.raw-code.example")
        );
        assert!(html.contains("http://www.allowed.example"));
    }
    #[test]
    fn event_expansion_is_bounded() {
        let text = "https://e.example/ ".repeat(super::super::MAX_EVENTS);
        assert!(autolinks(vec![Event::Text(text.into())]).is_err());
    }
}
