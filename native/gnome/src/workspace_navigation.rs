//! Bounded native pane history. Content remains owned by each viewer, never copied here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Document,
    Source,
    Image,
    Pdf,
    Epub,
    Table,
    Browser,
    Files,
    Git,
    Terminal,
    Map,
    Resources,
    Favorites,
    Comments,
}
/// The file tree labels and the Files/Git open actions must agree. This
/// selects a view only. Each viewer still authorizes and validates the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileView {
    Markdown,
    Epub,
    Pdf,
    Image,
    Table,
    Source,
}
impl FileView {
    pub fn for_path(path: &std::path::Path) -> Self {
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| {
                ["md", "markdown", "mdown"]
                    .iter()
                    .any(|t| ext.eq_ignore_ascii_case(t))
            })
        {
            Self::Markdown
        } else if crate::epub::supports(path) {
            Self::Epub
        } else if crate::pdf::supports(path) {
            Self::Pdf
        } else if crate::images::supports(path) {
            Self::Image
        } else if crate::tables::supports(path) {
            Self::Table
        } else {
            Self::Source
        }
    }
}

#[test]
fn file_metadata_matches_the_workspace_viewer() {
    use FileView::*;
    for (file, expected) in [
        ("report.MD", Markdown),
        ("目录/试验.mdown", Markdown),
        ("docs.md/data.csv", Table),
        ("log.TSV", Table),
        ("table.xlsx", Table),
        ("diagram.svg", Image),
        ("book.epub", Epub),
        ("form.PDF", Pdf),
        ("no-extension", Source),
        ("data.csv.bak", Source),
    ] {
        assert_eq!(
            FileView::for_path(std::path::Path::new(file)),
            expected,
            "{file}"
        );
    }
}

impl Pane {
    pub fn name(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Source => "source",
            Self::Image => "image",
            Self::Pdf => "pdf",
            Self::Epub => "epub",
            Self::Table => "table",
            Self::Browser => "browser",
            Self::Files => "files",
            Self::Git => "git",
            Self::Terminal => "terminal",
            Self::Map => "map",
            Self::Resources => "resources",
            Self::Favorites => "favorites",
            Self::Comments => "comments",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "document" => Self::Document,
            "source" => Self::Source,
            "image" => Self::Image,
            "pdf" => Self::Pdf,
            "epub" => Self::Epub,
            "table" => Self::Table,
            "browser" => Self::Browser,
            "files" => Self::Files,
            "git" => Self::Git,
            "terminal" => Self::Terminal,
            "map" => Self::Map,
            "resources" => Self::Resources,
            "favorites" => Self::Favorites,
            "comments" => Self::Comments,
            _ => return None,
        })
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum Closed {
    Ignore,
    Hide,
    Show(Pane),
}
#[derive(Default)]
pub struct Navigation {
    path: Vec<Pane>,
}
impl Navigation {
    pub fn path(&self) -> &[Pane] {
        &self.path
    }
    pub fn active(&self) -> Option<Pane> {
        self.path.last().copied()
    }
    pub fn reset(&mut self) {
        self.path.clear();
    }
    /// Explicit workspace selection starts a new base; repeated presentation does not.
    pub fn select(&mut self, pane: Pane) {
        self.path.clear();
        self.path.push(pane);
    }
    pub fn open(&mut self, pane: Pane, current: Option<Pane>) {
        match current {
            None => self.reset(),
            Some(current) if self.active() != Some(current) => {
                if let Some(position) = self.path.iter().position(|p| *p == current) {
                    self.path.truncate(position + 1);
                } else {
                    self.select(current);
                }
            }
            _ => {}
        }
        // Returning to an ancestor collapses the chain instead of creating a cycle.
        if let Some(position) = self.path.iter().position(|p| *p == pane) {
            self.path.truncate(position + 1);
        } else {
            self.path.push(pane);
        }
    }
    /// A transient panel may be destroyed after it opens a viewer. Leaving
    /// that panel in the path would make its next instance look like Back.
    pub fn forget(&mut self, pane: Pane) {
        self.path.retain(|p| *p != pane);
    }
    pub fn close(
        &mut self,
        pane: Pane,
        current: Option<Pane>,
        available: impl Fn(Pane) -> bool,
    ) -> Closed {
        if current != Some(pane) {
            return Closed::Ignore;
        }
        if self.active() != Some(pane) {
            self.select(pane);
        }
        self.path.pop();
        while self.active().is_some_and(|parent| !available(parent)) {
            self.path.pop();
        }
        match self.active() {
            Some(parent) => Closed::Show(parent),
            None => Closed::Hide,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Closed::*, Pane::*, *};
    #[test]
    fn nested_viewers_return_without_changing_their_parent_state() {
        let mut nav = Navigation::default();
        nav.select(Files);
        nav.open(Document, Some(Files));
        nav.open(Image, Some(Document));
        nav.open(Pdf, Some(Image));
        assert_eq!(nav.close(Pdf, Some(Pdf), |_| true), Show(Image));
        assert_eq!(nav.close(Image, Some(Image), |_| true), Show(Document));
        assert_eq!(nav.close(Document, Some(Document), |_| true), Show(Files));
        assert_eq!(nav.close(Files, Some(Files), |_| true), Hide);
    }
    #[test]
    fn stale_closes_cannot_hide_the_new_pane_or_erase_its_origin() {
        let mut nav = Navigation::default();
        nav.select(Git);
        nav.open(Table, Some(Git));
        assert_eq!(nav.close(Git, Some(Table), |_| true), Ignore);
        assert_eq!(nav.close(Table, Some(Table), |_| true), Show(Git));
        nav.open(Epub, Some(Git));
        nav.select(Terminal);
        assert_eq!(nav.close(Epub, Some(Terminal), |_| true), Ignore);
        assert_eq!(nav.close(Terminal, Some(Terminal), |_| true), Hide);
    }
    #[test]
    fn destroyed_panels_do_not_steal_their_child_viewer_on_reopen() {
        for panel in [Comments, Favorites] {
            let mut nav = Navigation::default();
            nav.select(Files);
            nav.open(panel, Some(Files));
            nav.open(Document, Some(panel));
            nav.forget(panel);
            nav.open(panel, Some(Document));
            assert_eq!(nav.close(panel, Some(panel), |_| true), Show(Document));
            assert_eq!(nav.close(Document, Some(Document), |_| true), Show(Files));
        }
    }
    #[test]
    fn reopening_an_ancestor_or_the_same_viewer_never_forms_a_cycle() {
        let mut nav = Navigation::default();
        nav.select(Git);
        for _ in 0..100 {
            nav.open(Document, Some(Git));
            nav.open(Epub, Some(Document));
            nav.open(Browser, Some(Epub));
            nav.open(Document, Some(Browser));
            nav.open(Document, Some(Document));
            assert_eq!(nav.path, [Git, Document]);
            assert_eq!(nav.close(Document, Some(Document), |_| true), Show(Git));
        }
    }
    #[test]
    fn closed_parents_are_skipped_and_hidden_workspace_history_is_not_reused() {
        let mut nav = Navigation::default();
        nav.select(Files);
        nav.open(Document, Some(Files));
        nav.open(Image, Some(Document));
        assert_eq!(
            nav.close(Image, Some(Image), |pane| pane != Document),
            Show(Files)
        );
        nav.open(Pdf, None);
        assert_eq!(nav.close(Pdf, Some(Pdf), |_| true), Hide);
    }
    #[test]
    fn external_selection_is_synchronized_and_names_are_only_known_panes() {
        let mut nav = Navigation::default();
        nav.select(Git);
        nav.open(Pdf, Some(Browser));
        assert_eq!(nav.close(Pdf, Some(Pdf), |_| true), Show(Browser));
        assert_eq!(Pane::from_name("pdf").unwrap().name(), "pdf");
        assert!(Pane::from_name("compare").is_none());
        assert!(Pane::from_name("file:///private").is_none());
    }
}

/// Remember the requested right-hand width independently of any one tool's
/// measured minimum. An allocation change must not be mistaken for a drag.
#[derive(Debug, Default, Clone, Copy)]
pub struct Divider {
    preferred: Option<i32>,
    allocation: Option<(i32, i32, i32)>,
    last: i32,
}
impl Divider {
    pub fn invalidate(mut self) -> Self {
        self.allocation = None;
        self
    }
    pub fn resolve(&mut self, width: i32, minimum: i32, maximum: i32, observed: i32) -> i32 {
        let limits = (width, minimum, maximum);
        let min = minimum.max((width * 35 + 50) / 100).min(maximum);
        let max = maximum.min(width - 310).max(min);
        // GTK can coalesce a font remeasurement with a later divider move.
        // With unchanged total width a new minimum/maximum can only clamp
        // the old position. Any other movement represents a fresh request.
        let moved = self.allocation.is_some_and(|(previous_width, _, _)| {
            previous_width == width
                && observed != self.last
                && (self.allocation == Some(limits)
                    || observed != self.last.clamp(minimum.min(maximum), maximum))
        });
        if moved {
            self.preferred = Some(width - observed.clamp(min, max));
        }
        self.allocation = Some(limits);
        self.last = (width - self.preferred.unwrap_or((width * 44 + 50) / 100)).clamp(min, max);
        self.last
    }
}
#[test]
fn shared_divider_respects_measurement_without_losing_drag_intent() {
    let mut d = Divider::default();
    assert_eq!(d.resolve(1200, 320, 890, 600), 672);
    assert_eq!(d.resolve(1200, 320, 890, 100), 420);
    assert_eq!(d.resolve(1200, 320, 890, 550), 550);
    d = d.invalidate();
    assert_eq!(d.resolve(1200, 320, 890, 600), 550);
    assert_eq!(d.resolve(900, 400, 590, 500), 400);
    assert_eq!(d.resolve(1200, 320, 890, 600), 550);
    assert_eq!(d.resolve(1200, 320, 890, 980), 890);
}

#[test]
fn remeasured_panes_keep_only_deliberate_divider_changes() {
    let mut d = Divider::default();
    d.resolve(1279, 405, 938, 694);
    assert_eq!(d.resolve(1279, 405, 938, 938), 938);
    // The first observation after the change may be the new request.
    let mut moved = d;
    assert_eq!(moved.resolve(1279, 419, 933, 420), 448);
    assert_eq!(moved.resolve(1279, 405, 938, 448), 448);
    assert_eq!(moved.resolve(1279, 419, 933, 600), 600);
    // Merely clamping after a font change must restore the old preference.
    assert_eq!(d.resolve(1279, 419, 933, 933), 933);
    assert_eq!(d.resolve(1279, 405, 938, 933), 938);
    assert_eq!(d.resolve(1000, 405, 680, 650), 659);
    assert_eq!(d.invalidate().resolve(1279, 405, 938, 500), 938);
}
