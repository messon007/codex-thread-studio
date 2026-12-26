//! Temporary Web SDK fix. Remove when MarkNoria resolves TOC entries relative
//! to the navigation document and tolerates non-navigable outline headings.
use sha2::{Digest, Sha256};

const SOURCE_SHA256: &str = "be4859fac0d83ad0466b1e1d9b3232864e57007f7d5e31716f3c57c89c8ed545";

pub fn derive(source: &str) -> String {
    assert_eq!(
        Sha256::digest(source.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        SOURCE_SHA256,
        "Review or retire the EPUB outline adapter for this SDK"
    );
    let mut result = source.to_owned();
    for (before, after) in [
        (
            "  function chapterTarget(value) {\n    const target = new URL(value, sourceUrl)",
            r#"  function chapterTarget(value, outlineBase = null) {
    const target = new URL(value, outlineBase || sourceUrl)"#,
        ),
        (
            "    if (!section) throw Error('EPUB chapter is not in the spine')",
            r#"    if (!section && outlineBase) return null
    if (!section) throw Error('EPUB chapter is not in the spine')"#,
        ),
        (
            r#"    flatToc = flattenEpubToc(currentToc).map((item) => ({
      ...item,
      href: chapterTarget(item.href)
    }))"#,
            r#"    const outlineBase = new URL(book.packaging.navPath || book.packaging.ncxPath || sourceUrl, sourceUrl)
    flatToc = flattenEpubToc(currentToc).flatMap((item) => {
      // Flatten first so a grouping label or a stale target cannot hide valid descendants.
      if (!item.href.trim()) return []
      const href = chapterTarget(item.href, outlineBase)
      return href ? [{ ...item, href }] : []
    })"#,
        ),
    ] {
        assert_eq!(
            result.matches(before).count(),
            1,
            "EPUB outline anchor changed"
        );
        result = result.replacen(before, after, 1);
    }
    result
}

#[allow(dead_code)]
pub fn generate() {
    use std::{fs, path::Path};
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/marknoria/web/epub-reader.mjs");
    println!("cargo:rerun-if-changed={}", path.display());
    println!("cargo:rerun-if-changed=build/epub_outline.rs");
    fs::write(
        Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("studio-epub-reader.mjs"),
        derive(&fs::read_to_string(path).unwrap()),
    )
    .unwrap();
}
