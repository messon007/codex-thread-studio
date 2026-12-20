//! Private GTK acceptance waits; never blocks the application main loop.
pub async fn until(label: &str, test: impl Fn() -> bool) -> Result<(), String> {
    let start = std::time::Instant::now();
    while !test() {
        if start.elapsed() > std::time::Duration::from_secs(20) {
            return Err(format!("Timed out: {label}"));
        }
        gtk::glib::timeout_future(std::time::Duration::from_millis(20)).await;
    }
    Ok(())
}

/// Find a mapped duplicate outside the surface that already owns the message.
pub fn visible_text(widget: &gtk::Widget, text: &str, exclude: &gtk::Widget) -> bool {
    use gtk::prelude::*;
    if widget == exclude {
        return false;
    }
    if widget.is_mapped()
        && widget
            .clone()
            .downcast::<gtk::Label>()
            .is_ok_and(|label| label.text() == text)
    {
        return true;
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        if visible_text(&widget, text, exclude) {
            return true;
        }
        child = widget.next_sibling();
    }
    false
}

use gtk::glib;
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

/// Measure GTK dispatch gaps through the first post-ready paint, including
/// synchronous work before yielding and the tail after the last tick.
pub struct Pulse {
    start: Instant,
    sample: Rc<Cell<(Instant, usize, u128)>>,
    timer: Option<glib::SourceId>,
}
impl Pulse {
    pub fn start() -> Self {
        let start = Instant::now();
        let sample = Rc::new(Cell::new((start, 0, 0)));
        let state = sample.clone();
        let timer = glib::timeout_add_local(Duration::from_millis(16), move || {
            let (last, n, gap) = state.get();
            let now = Instant::now();
            state.set((now, n + 1, gap.max(now.duration_since(last).as_millis())));
            glib::ControlFlow::Continue
        });
        Self {
            start,
            sample,
            timer: Some(timer),
        }
    }
    pub async fn painted(
        self,
        widget: &impl glib::prelude::IsA<gtk::Widget>,
    ) -> Result<(u128, u128, usize, u128), String> {
        let ready = self.start.elapsed().as_millis();
        crate::window_capture::next_frame(widget).await?;
        let (last, n, gap) = self.sample.get();
        Ok((
            ready,
            self.start.elapsed().as_millis(),
            n,
            gap.max(last.elapsed().as_millis()),
        ))
    }
}
impl Drop for Pulse {
    fn drop(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
    }
}
