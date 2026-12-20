//! Opt-in, process-local startup timings. Log only fixed milestones and elapsed
//! times. No session identifiers, provider responses, paths or input text.
use std::{
    io::Write,
    sync::{
        atomic::{AtomicU32, Ordering},
        OnceLock,
    },
    time::Instant,
};

#[derive(Clone, Copy, Debug)]
pub enum Stage {
    Start,
    Activate,
    Widgets,
    Present,
    Realized,
    Mapped,
    PresentReturned,
    Painted,
    GatewaySpawn,
    GatewayReady,
    Preferences,
    Registry,
    ApplyPreferences,
    ApplyRegistry,
    Catalog,
    History,
}

struct Timeline {
    start: Instant,
    seen: AtomicU32,
}

impl Timeline {
    fn first(&self, stage: Stage) -> bool {
        let flag = 1 << stage as u32;
        self.seen.fetch_or(flag, Ordering::Relaxed) & flag == 0
    }
}

static TIMELINE: OnceLock<Timeline> = OnceLock::new();

#[cfg(target_os = "linux")]
pub fn start() {
    if std::env::var_os("STUDIO_GNOME_STARTUP_TIMING").as_deref() == Some(std::ffi::OsStr::new("1"))
    {
        TIMELINE.get_or_init(|| Timeline {
            start: Instant::now(),
            seen: AtomicU32::new(0),
        });
        mark(Stage::Start);
    }
}

pub fn mark(stage: Stage) {
    if let Some(trace) = TIMELINE.get().filter(|t| t.first(stage)) {
        let elapsed = trace.start.elapsed().as_micros();
        let _ = writeln!(
            std::io::stderr().lock(),
            "studio-startup {stage:?} {elapsed}us"
        );
    }
}

#[cfg(target_os = "linux")]
pub fn watch(window: &adw::ApplicationWindow) {
    use gtk::prelude::*;
    if TIMELINE.get().is_none() {
        return;
    }
    window.connect_realize(|_| mark(Stage::Realized));
    let frame = crate::viewport::FrameUpdate::new(std::rc::Rc::new(|_| mark(Stage::Painted)));
    let pending = std::cell::Cell::new(true);
    window.connect_map(move |window| {
        if pending.replace(false) {
            mark(Stage::Mapped);
            frame.queue(window);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_milestones_are_only_emitted_once_per_process() {
        let trace = Timeline {
            start: Instant::now(),
            seen: AtomicU32::new(0),
        };
        std::thread::scope(|s| {
            let a = s.spawn(|| trace.first(Stage::GatewayReady));
            let b = s.spawn(|| trace.first(Stage::GatewayReady));
            assert_ne!(a.join().unwrap(), b.join().unwrap());
        });
        assert!(trace.first(Stage::History));
        assert!(!trace.first(Stage::History));
    }
}
