//! Chart snapshot output uses only projected labels and finite values.
use crate::table_chart::Chart;
use std::{fmt::Write, path::Path};

fn field(value: &str) -> String {
    if value.contains(['\t', '\n', '\r', '"']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

pub fn tsv(chart: &Chart, row_name: &str) -> String {
    let name = chart
        .selection
        .label
        .map(|i| chart.fields[i].as_str())
        .unwrap_or(row_name);
    let mut output = format!("{}\t{}", field(name), field(&chart.column));
    for p in &chart.points {
        let _ = write!(output, "\n{}\t{}", field(&p.label), p.value);
    }
    output
}

fn escape(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub fn number(value: f64) -> String {
    let raw = value.to_string();
    if raw.len() > 14 {
        format!("{value:.5e}")
    } else {
        raw
    }
}

fn short(text: &str, n: usize) -> String {
    if text.chars().count() > n {
        format!("{}…", escape(&text.chars().take(n - 1).collect::<String>()))
    } else {
        escape(text)
    }
}

fn svg(chart: &Chart, vertical: bool) -> String {
    let signed = chart.points.iter().any(|p| p.value < 0.);
    let n = chart.points.len();
    let (w, h) = if vertical {
        ((n * 160 + 60).max(480), 490)
    } else {
        (1100, 88 + n * 40)
    };
    let title = escape(&chart.column);
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="sans-serif" font-size="15" fill="#1d2939"><title>{title}</title><rect width="100%" height="100%" fill="#fff"/><text x="24" y="36" font-size="20" font-weight="600">{}</text>"##,
        short(&chart.column, (w - 50) / 20)
    );
    let zero = match (vertical, signed) {
        (true, true) => 250.,
        (true, false) => 420.,
        (false, true) => 600.,
        (false, false) => 300.,
    };
    let _ = if vertical {
        write!(
            out,
            r##"<path d="M22 {zero} H{}" stroke="#85919e"/>"##,
            w - 22
        )
    } else {
        write!(
            out,
            r##"<path d="M{zero} 58 V{}" stroke="#85919e"/>"##,
            h - 20
        )
    };
    for (i, p) in chart.points.iter().enumerate() {
        let ratio = p.value / chart.max_abs;
        let label = escape(&p.label);
        let value = number(p.value);
        let _ = write!(out, "<g><title>{label} · {}</title>", p.value);
        if vertical {
            let x = (i as f64 + 0.5) * (w - 60) as f64 / n as f64 + 30.;
            let d = ratio * if signed { 156. } else { 320. };
            let y = zero - d.max(0.);
            let baseline = if d >= 0. { y - 10. } else { zero - d + 20. };
            let _ = write!(
                out,
                r##"<rect x="{}" y="{y}" width="60" height="{}" rx="3" fill="#087b71"/><text x="{x}" y="{baseline}" text-anchor="middle">{value}</text><text x="{x}" y="463" text-anchor="middle">{}</text>"##,
                x - 30.,
                d.abs(),
                short(&p.label, 9)
            );
        } else {
            let y = 80 + 40 * i;
            let d = ratio * if signed { 294. } else { 588. };
            let _ = write!(
                out,
                r##"<text x="24" y="{}">{}</text><rect x="{}" y="{}" width="{}" height="20" rx="3" fill="#087b71"/><text x="1074" y="{}" text-anchor="end">{value}</text>"##,
                y + 5,
                short(&p.label, 17),
                zero + d.min(0.),
                y - 10,
                d.abs(),
                y + 5
            );
        }
        out.push_str("</g>");
    }
    out.push_str("</svg>");
    out
}

pub fn save(chart: &Chart, vertical: bool, path: &Path) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
    {
        return Err("Choose a filename ending in .svg".into());
    }
    let flag = crate::download_file::cancellation();
    let target = crate::download_file::Target::prepare(path.to_owned(), &flag)?;
    std::fs::write(target.staging_path(), svg(chart, vertical)).map_err(|e| e.to_string())?;
    target.publish(&flag).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exports_exact_signed_values_and_literal_labels_without_replacing_files() {
        let rows = [["a\tb", "-5"], ["</text><script>&中文", "7"]];
        let chart = crate::table_chart::project(
            2,
            2,
            0,
            |i| ["Test", "Units"][i],
            |row, col| Some(rows[row][col]),
            None,
        )
        .unwrap();
        assert_eq!(
            tsv(&chart, "Row"),
            "Test\tUnits\n\"a\tb\"\t-5\n</text><script>&中文\t7"
        );
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("图表.svg");
        save(&chart, true, &p).unwrap();
        assert!(save(&chart, false, &p).is_err());
        assert!(save(&chart, true, &dir.path().join("doc.md")).is_err());
        let text = std::fs::read_to_string(p).unwrap();
        assert_eq!(text, svg(&chart, true));
        assert!(!text.contains("<script>"));
        assert!(text.contains("&lt;script&gt;&amp;中文"));
        for body in [text, svg(&chart, false)] {
            assert!(resvg::usvg::Tree::from_str(&body, &Default::default()).is_ok());
            assert!(body.contains(">-5</text>"));
        }
    }
}
