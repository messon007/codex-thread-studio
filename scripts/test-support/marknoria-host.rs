//! Private compatibility fixture. Grant only a private read-only fixture.
mod pane;
use codex_thread_studio_gnome::{content_widgets::rich, sdk_host, sdk_snapshot::Snapshot};
use marknoria_gtk::{
    Lifecycle, ReaderOptions, ReaderWidget, adw,
    adw::prelude::AdwWindowExt,
    gtk,
    gtk::{glib, prelude::*},
    reader::{FileGrant, View},
};
use std::{path::PathBuf, rc::Rc, time::Duration};

fn spin_until(context: &glib::MainContext, name: &str, test: impl Fn() -> bool) {
    let limit = std::time::Instant::now() + Duration::from_secs(10);
    while !test() {
        assert!(
            std::time::Instant::now() < limit,
            "Timed out waiting for {name}"
        );
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn descendants(root: &gtk::Widget) -> Vec<gtk::Widget> {
    let mut children = vec![root.clone()];
    let mut i = 0;
    while i < children.len() {
        let mut child = children[i].first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            children.push(widget);
        }
        i += 1;
    }
    children
}

// Inspect allocations only in this test. Never drive SDK behavior via
// private widgets. Studio's compact mode menu is part of the host.
fn check_layout(pane: &gtk::Paned, frame: &pane::Pane, width: i32) -> (usize, usize) {
    let right = pane.end_child().unwrap();
    assert!((right.width() - width).abs() <= 8);
    let top = frame.header.title.compute_bounds(&right).unwrap();
    let in_bounds = |w: &gtk::Widget| {
        let b = w.compute_bounds(&right).unwrap();
        b.width() > 0. && b.x() >= -1. && b.x() + b.width() <= right.width() as f32 + 1.
    };
    for button in [
        &frame.header.find,
        &frame.header.contents,
        &frame.header.close,
    ] {
        assert!(button.is_mapped() && in_bounds(button.upcast_ref()));
        let b = button.compute_bounds(&right).unwrap();
        assert!((b.y() + b.height() / 2. - top.y() - top.height() / 2.).abs() <= 1.);
    }
    let mut names = std::collections::HashSet::new();
    let mut clipped = 0;
    for w in descendants(&right) {
        if w.is_mapped()
            && matches!(
                w.widget_name().as_str(),
                "mn-table-previous"
                    | "mn-table-next"
                    | "mn-table-columns"
                    | "mn-table-sql"
                    | "mn-table-full-width"
                    | "mn-table-chart"
                    | "mn-table-copy"
                    | "mn-table-wrap"
            )
        {
            names.insert(w.widget_name());
            if !in_bounds(&w) {
                eprintln!("Clipped at {width}: {}", w.widget_name());
                clipped += 1;
            }
        }
    }
    let actions = names.len();
    eprintln!("Frame width={width} actions={actions} clipped={clipped}");
    (actions, clipped)
}

fn check_menu(frame: &pane::Pane, reader: &ReaderWidget, context: &glib::MainContext) {
    let row = frame.widget.first_child().unwrap();
    let menu = descendants(&row)
        .into_iter()
        .filter_map(|w| w.downcast::<gtk::MenuButton>().ok())
        .find(|w| w.is_mapped())
        .expect("expected compact reading mode menu");
    assert!(!frame.header.modes[0].is_mapped());
    for index in [1, 0] {
        menu.popup();
        let popover = menu.popover().unwrap();
        spin_until(context, "compact choices", || popover.is_mapped());
        let choices: Vec<_> = descendants(popover.upcast_ref())
            .into_iter()
            .filter_map(|w| w.downcast::<gtk::ToggleButton>().ok())
            .filter(|w| w.is_mapped())
            .collect();
        assert_eq!(choices.len(), 2);
        assert!(choices[1 - index].is_active() && choices[index].is_sensitive());
        choices[index].emit_clicked();
        spin_until(context, "SDK mode commit", || {
            let state = reader.state();
            !state.busy
                && state.view == [View::Preview, View::Source][index]
                && !popover.is_mapped()
                && frame.header.modes[index].is_active()
                && frame.header.modes[index].is_sensitive()
        });
    }
}

fn capture(pane: &gtk::Paned, width: i32, context: &glib::MainContext) {
    pane.set_position(pane.width() - width);
    let until = std::time::Instant::now() + Duration::from_millis(540);
    while std::time::Instant::now() < until {
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(1));
    }
    let snapshot = gtk::Snapshot::new();
    gtk::WidgetPaintable::new(Some(pane)).snapshot(
        &snapshot,
        pane.width() as f64,
        pane.height() as f64,
    );
    let node = snapshot.to_node().expect("empty reader");
    let renderer = pane.native().and_then(|n| n.renderer()).unwrap();
    renderer
        .render_texture(&node, None)
        .save_to_png(format!("review-{width}.png"))
        .unwrap();
}

// The source is a disposable fixture. Even that file may only reach the
// SDK through the gateway's canonical project scope and immutable source API.
fn gateway_snapshot(root: &std::path::Path) -> (Snapshot, Option<Snapshot>) {
    use codex_thread_studio_gnome::sdk_snapshot::private_gateway;
    use std::time::Instant;
    let project = root.join("project");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let file = project.join("review.md");
    let pending = project.join("pending.md");
    let interrupt = std::env::var_os("STUDIO_SDK_INTERRUPT").is_some();
    let (mut loader, worker) = private_gateway(
        project.clone(),
        vec![root.join("outside.md"), project.join("external.md")],
    );
    let background = runtime.spawn(worker);
    let timer = Instant::now();
    let tick = Rc::new(std::cell::Cell::new((timer, Duration::ZERO, 0u32)));
    let heartbeat = tick.clone();
    let source = glib::timeout_add_local(Duration::from_millis(5), move || {
        let (last, gap, count) = heartbeat.get();
        heartbeat.set((Instant::now(), gap.max(last.elapsed()), count + 1));
        glib::ControlFlow::Continue
    });
    let (input, candidate) = glib::MainContext::default().block_on(async {
        if interrupt {
            // Drop a partial export with no replacement, then replace the
            // second one. Neither may leave a grant or a partial file.
            for action in ["cancel", "replace"] {
                loader.open(&project, &pending).unwrap();
                let deadline = Instant::now() + Duration::from_secs(30);
                while loader.copied_bytes() == 0 {
                    assert!(Instant::now() < deadline && !background.is_finished());
                    glib::timeout_future(Duration::from_millis(2)).await;
                }
                let copied = loader.copied_bytes();
                assert!(
                    copied < pending.metadata().unwrap().len() as usize,
                    "Export had already completed"
                );
                eprintln!("{action} after {copied} bytes");
                if action == "cancel" {
                    loader.cancel();
                    assert!(loader.receive().await.is_err());
                }
            }
        }
        let candidate = if std::env::var_os("STUDIO_SDK_INTERRUPT_INDEX").is_some() {
            loader.open(&project, &pending).unwrap();
            Some(loader.receive().await.unwrap())
        } else {
            None
        };
        loader.open(&project, &file).unwrap();
        let input = loader.receive().await;
        drop(loader);
        background.await.unwrap().unwrap();
        let input = input.unwrap();
        // Keep even the independent fixture comparison off the UI thread.
        runtime
            .spawn_blocking(move || {
                assert_ne!(input.path(), file);
                assert!(input.path().metadata().unwrap().permissions().readonly());
                assert_eq!(input.bytes as u64, file.metadata().unwrap().len());
                use std::io::Read;
                let mut original = std::fs::File::open(file).unwrap();
                let mut copy = std::fs::File::open(input.path()).unwrap();
                let (mut left, mut right) = ([0u8; 16384], [0u8; 16384]);
                loop {
                    let n = original.read(&mut left).unwrap();
                    if n == 0 {
                        break;
                    }
                    copy.read_exact(&mut right[..n]).unwrap();
                    assert!(left[..n] == right[..n]);
                }
                assert_eq!(copy.read(&mut right).unwrap(), 0);
                (input, candidate)
            })
            .await
            .unwrap()
    });
    source.remove();
    let (last, gap, ticks) = tick.get();
    if let Some(candidate) = &candidate {
        eprintln!(
            "Separate pending GTK input: {} bytes in {} chunks",
            candidate.bytes, candidate.chunks
        );
    }
    eprintln!(
        "Gateway {} bytes in {} chunks, outside path and symlink denied, {}ms elapsed, {} GTK ticks, {}ms max gap",
        input.bytes,
        input.chunks,
        timer.elapsed().as_millis(),
        ticks,
        gap.max(last.elapsed()).as_millis()
    );
    assert!(ticks > 0);
    if interrupt {
        let live = std::fs::read_dir(root.join("snapshots"))
            .unwrap()
            .map(Result::unwrap)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("studio-snapshot-")
            })
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        assert_eq!(live.len(), 1 + usize::from(candidate.is_some()));
        for approved in std::iter::once(&input).chain(candidate.as_ref()) {
            assert!(
                live.iter()
                    .any(|dir| dir == approved.path().parent().unwrap())
            );
        }
        std::fs::write(root.join("interrupt-verified"), "").unwrap();
    }
    (input, candidate)
}

// Observe only this probe's children. Opening is emitted before the index
// process exists, so a lifecycle-only test can pass without interrupting I/O.
fn active_index(input: &std::path::Path) -> Option<(PathBuf, PathBuf)> {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    for task in std::fs::read_dir("/proc/self/task").unwrap().flatten() {
        let children = std::fs::read_to_string(task.path().join("children")).unwrap_or_default();
        for pid in children.split_whitespace() {
            let process = PathBuf::from("/proc").join(pid);
            let bytes = std::fs::read(process.join("cmdline")).unwrap_or_default();
            let mut args = bytes.split(|b| *b == 0).skip(1);
            if args.next() == Some(b"--marknoria-index".as_slice())
                && args.next() == Some(input.as_os_str().as_bytes())
            {
                // Require actual partial indexing, not just exec of the worker.
                // These file names are specific to the verified M4 fixture.
                let cache = PathBuf::from(OsStr::from_bytes(args.next()?));
                if cache
                    .join("lines.bin")
                    .metadata()
                    .is_ok_and(|m| m.len() > 0)
                    && !cache.join("index.json").exists()
                    && process.exists()
                {
                    return Some((process, cache));
                }
            }
        }
    }
    None
}

fn interrupt_index(reader: &ReaderWidget, pending: &Snapshot, file: &std::path::Path) {
    use marknoria_gtk::{CommandError, ReaderEvent};
    use std::time::Instant;
    let context = glib::MainContext::default();
    let before = reader.state();
    let original = before.descriptor.unwrap();
    assert_ne!(pending.revision, original.revision);
    let events = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = events.clone();
    let _subscription = reader.subscribe(move |event| {
        if let ReaderEvent::Completed { context, result } = event {
            seen.borrow_mut().push((context.request, result));
        }
    });
    for action in ["cancel", "close", "replace"] {
        let request = reader
            .open(FileGrant::read_only(pending.path()).unwrap())
            .unwrap();
        let start = Instant::now();
        let (process, cache) = loop {
            context.iteration(false);
            assert_eq!(reader.state().lifecycle, Lifecycle::Opening);
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "no active partial index"
            );
            if let Some(process) = active_index(pending.path()) {
                break process;
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        let interrupted = Instant::now();
        let (done, lifecycle) = match action {
            "cancel" => {
                assert!(reader.cancel(request).unwrap());
                (None, Lifecycle::Ready)
            }
            "close" => (Some(reader.close().unwrap()), Lifecycle::Closed),
            _ => (
                Some(reader.open(FileGrant::read_only(file).unwrap()).unwrap()),
                Lifecycle::Ready,
            ),
        };
        let mut reaped = None;
        loop {
            context.iteration(false);
            let state = reader.state();
            assert!(
                state
                    .descriptor
                    .as_ref()
                    .is_none_or(|d| d.revision != pending.revision)
            );
            if !process.exists() {
                reaped.get_or_insert_with(|| interrupted.elapsed());
            }
            if !state.busy && state.lifecycle == lifecycle && reaped.is_some() && !cache.exists() {
                if action == "close" {
                    assert!(state.descriptor.is_none() && state.error.is_none());
                } else {
                    let current = state.descriptor.unwrap();
                    assert_eq!(current.revision, original.revision);
                    if action == "cancel" {
                        assert_eq!(current.id, original.id);
                        assert_eq!(state.source_line, before.source_line);
                        assert_eq!(state.view, View::Source);
                        assert_eq!(state.error, Some(CommandError::Cancelled));
                    } else {
                        assert_ne!(current.id, original.id);
                        assert!(state.error.is_none());
                        assert_eq!(state.view, View::Preview);
                    }
                }
                break;
            }
            assert!(
                interrupted.elapsed() < Duration::from_secs(30),
                "{action}: {:?} {:?}",
                state.lifecycle,
                state.error
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        let events = events.borrow();
        let results = |id| {
            events
                .iter()
                .filter(|(r, _)| *r == id)
                .map(|(_, v)| v.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(results(request), [Err(CommandError::Cancelled)]);
        if let Some(id) = done {
            assert_eq!(results(id), [Ok(())]);
        }
        eprintln!(
            "Index {action}: child reaped by {}ms, settled {}ms, line {}",
            reaped.unwrap().as_millis(),
            interrupted.elapsed().as_millis(),
            reader.state().source_line
        );
    }
}

fn main() {
    adw::init().unwrap();
    assert!(
        gtk::gdk::Display::default()
            .unwrap()
            .type_()
            .name()
            .contains("Wayland")
    );
    let worker = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let root = std::env::current_dir().unwrap();
    let target = std::env::args().nth(2).unwrap().parse::<usize>().unwrap();
    let checks: Vec<usize> = std::env::args()
        .skip(3)
        .map(|arg| arg.parse().unwrap())
        .collect();
    // Opt-in fixtures are simple pipe-delimited rows with optional <br>.
    // Keep the expected value independent of the SDK parser and renderer.
    let mut expected = vec![];
    let mut options = ReaderOptions::new(worker);
    options.cache_root = Some(root.join("indexes"));
    let chinese = std::env::var_os("STUDIO_SDK_ZH").is_some();
    if chinese {
        sdk_host::set_language("zh-CN", "en-US").unwrap();
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
    }
    let _appearance = sdk_host::Appearance::install();
    let reader = ReaderWidget::new(options);
    if chinese {
        pane::set_language(&reader, "zh-CN").unwrap();
    }
    let (frame, _frame_subscription) = pane::Pane::mount(&reader, "review.md", "project");
    let close = reader.clone();
    frame.header.close.connect_clicked(move |_| {
        close.close().unwrap();
    });
    let revealed = Rc::new(std::cell::RefCell::new(None));
    let signal = revealed.clone();
    let _subscription = reader.subscribe(move |event| {
        if let marknoria_gtk::ReaderEvent::CellRevealed {
            location, visible, ..
        } = event
        {
            signal.replace(Some((location, visible)));
        }
    });
    let window = adw::Window::builder()
        .default_width(1200)
        .default_height(800)
        .build();
    let pane = gtk::Paned::new(gtk::Orientation::Horizontal);
    let message = rich("Review the <b>GTK</b> migration", Rc::new(|_| {}));
    pane.set_start_child(Some(&message));
    window.add_css_class("studio-shell");
    pane.add_css_class("background");
    pane.set_end_child(Some(&frame.widget));
    pane.set_position(500);
    window.set_content(Some(&pane));
    let present = std::time::Instant::now();
    window.present();
    // Report the cold first frame separately from I/O on an already open pane.
    let clock = window.frame_clock().unwrap();
    let painted = Rc::new(std::cell::Cell::new(false));
    let mark = painted.clone();
    let handler = clock.connect_after_paint(move |_| mark.set(true));
    clock.request_phase(gtk::gdk::FrameClockPhase::PAINT);
    while !painted.get() {
        assert!(present.elapsed() < Duration::from_secs(5));
        glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(1));
    }
    clock.disconnect(handler);
    assert!(message.is_mapped());
    eprintln!("First paint after {}ms", present.elapsed().as_millis());
    let (grant, candidate) = match std::env::var_os("STUDIO_SDK_GATEWAY") {
        Some(_) => {
            let (input, candidate) = gateway_snapshot(&root);
            (Some(input), candidate)
        }
        None => (None, None),
    };
    let file = grant
        .as_ref()
        .map(|g| g.path().to_owned())
        .unwrap_or_else(|| root.join("review.md"));
    let started = std::time::Instant::now();
    reader.open(FileGrant::read_only(&file).unwrap()).unwrap();
    let context = glib::MainContext::default();
    let deadline =
        std::time::Instant::now() + Duration::from_secs(if candidate.is_some() { 90 } else { 45 });
    let wait = |lifecycle, view: Option<View>| loop {
        context.iteration(false);
        let state = reader.state();
        assert!(state.error.is_none(), "{:?}", state.error);
        assert!(
            std::time::Instant::now() < deadline,
            "timeout in {:?} {:?}",
            state.lifecycle,
            state.view
        );
        if !state.busy && state.lifecycle == lifecycle && view.is_none_or(|v: View| state.view == v)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    wait(Lifecycle::Ready, Some(View::Preview));
    assert!(reader.widget().is_mapped() && message.is_mapped());
    assert!(reader.state().preview_window.is_some());
    assert!(!reader.state().capabilities.edit);
    if let Some(grant) = grant.as_ref() {
        let descriptor = reader.state().descriptor.unwrap();
        assert_eq!(descriptor.revision, grant.revision);
        assert_eq!(descriptor.source_bytes, grant.bytes);
    }
    let ready_ms = started.elapsed().as_millis();
    assert!(frame.header.modes[0].is_active());
    assert!(!frame.header.modes[2].is_visible());
    assert!(frame.header.save.parent().is_none());
    assert!(frame.header.title.label() == "review.md");
    assert!(
        frame
            .footer
            .status
            .label()
            .contains(if chinese { "行" } else { "Line" })
    );
    assert_eq!(
        frame.header.modes[1].label().unwrap(),
        if chinese { "源码" } else { "Source" }
    );
    if std::env::var_os("STUDIO_SDK_SEARCH").is_some() {
        assert!(frame.header.find.is_sensitive());
        frame.header.find.emit_clicked();
        assert!(frame.search.bar.is_visible());
        frame.search.entry.set_text("Stage ");
        spin_until(&context, "search suffix", || {
            let search = reader.state().search;
            search.query == "Stage " && search.total == 1 && search.current == Some(0)
        });
        frame.search.entry.set_text("e");
        spin_until(&context, "next match", || {
            reader.state().search.query == "e"
                && frame.search.next.is_sensitive()
                && reader.state().search.current == Some(0)
        });
        frame.search.next.emit_clicked();
        spin_until(&context, "second match", || {
            reader.state().search.current == Some(1) && frame.search.previous.is_sensitive()
        });
        frame.search.previous.emit_clicked();
        spin_until(&context, "first match", || {
            reader.state().search.current == Some(0) && frame.search.next.is_sensitive()
        });
        frame.search.close.emit_clicked();
        assert!(!frame.search.bar.is_visible() && reader.state().search.query.is_empty());
        std::fs::write(root.join("search-verified"), "").unwrap();
    }
    assert!(frame.header.contents.is_sensitive());
    frame.header.contents.emit_clicked();
    assert!(frame.chrome.outline_visible());
    frame.header.contents.emit_clicked();
    assert!(!frame.chrome.outline_visible());
    reader.load_outline(0).unwrap();
    wait(Lifecycle::Ready, Some(View::Preview));
    let headings = reader.state().outline_total;
    assert!(headings > 0);
    assert!(frame.header.modes[1].is_sensitive());
    frame.header.modes[1].emit_clicked();
    wait(Lifecycle::Ready, Some(View::Source));
    if frame.footer.next.is_sensitive() {
        let start = reader.state().source_window.unwrap().start_byte;
        frame.footer.next.emit_clicked();
        wait(Lifecycle::Ready, Some(View::Source));
        assert!(reader.state().source_window.unwrap().start_byte > start);
        assert!(frame.footer.previous.is_sensitive());
        frame.footer.previous.emit_clicked();
        wait(Lifecycle::Ready, Some(View::Source));
        assert_eq!(reader.state().source_window.unwrap().start_byte, start);
        eprintln!("Source pager round trip verified");
    }
    reader.go_to_source_line(target).unwrap();
    wait(Lifecycle::Ready, Some(View::Source));
    assert_eq!(reader.state().source_line, target);
    let source = reader.state().source_window.unwrap();
    assert!(source.first_line <= target && target <= source.last_line);
    assert!(source.end_byte - source.start_byte <= marknoria_gtk::GTK_SOURCE_WINDOW_BYTES);
    let source_ms = started.elapsed().as_millis();
    if !checks.is_empty() {
        use marknoria_gtk::reader::{Options, ProjectionProfile, Reader, StructuredBlock};
        let data = std::fs::read_to_string(&file).unwrap();
        let model = Reader::open(
            FileGrant::read_only(&file).unwrap(),
            Options::default()
                .projection(ProjectionProfile::Native)
                .cache_root(root.join("contracts")),
        )
        .unwrap();
        let revision = model.descriptor().revision;
        let op = model.operations().begin().unwrap();
        for line in checks {
            let anchor = model.locate_source_line(&revision, line).unwrap();
            let page = model.structured_page(&revision, anchor.page, &op).unwrap();
            let (table, columns) = page
                .blocks
                .iter()
                .find_map(|block| match block {
                    StructuredBlock::Table {
                        id: Some(table),
                        columns,
                        row_lines,
                        ..
                    } if row_lines.contains(&line) => Some((*table, columns.clone())),
                    _ => None,
                })
                .expect("row missing from structured page");
            let row = model
                .table_row_for_source_line(&revision, table, line)
                .unwrap();
            let raw = data.lines().nth(line - 1).unwrap();
            let cells = raw
                .trim()
                .strip_prefix('|')
                .unwrap()
                .strip_suffix('|')
                .unwrap()
                .split('|')
                .map(|cell| cell.trim().replace("<br>", "\n"))
                .collect::<Vec<_>>();
            assert_eq!(cells.len(), columns.len());
            let max = cells
                .iter()
                .enumerate()
                .max_by_key(|(_, v)| v.len())
                .unwrap()
                .0;
            let projected = model
                .structured_table(&revision, table, row, &[max], &op)
                .unwrap();
            let pos = row - projected.row_start;
            assert_eq!(projected.row_lines[pos], line);
            assert_eq!(projected.columns, [max]);
            let cell = projected.rows[pos][0]
                .iter()
                .map(|v| v.text.as_str())
                .collect::<String>();
            assert!(
                cell == cells[max],
                "line {line}: projected {} expected {} bytes",
                cell.len(),
                cells[max].len()
            );
            expected.push((table, row, columns, line, cells));
        }
    }
    revealed.take();
    let preview_start = std::time::Instant::now();
    assert!(frame.header.modes[1].is_active());
    assert!(frame.header.modes[0].is_sensitive());
    frame.header.modes[0].emit_clicked();
    wait(Lifecycle::Ready, Some(View::Preview));
    if let Some((table, row, columns, _, _)) = expected.iter().find(|item| item.3 == target) {
        while revealed.borrow().is_none() {
            assert!(std::time::Instant::now() < deadline, "Missing cell reveal");
            context.iteration(false);
            std::thread::sleep(Duration::from_millis(1));
        }
        let (location, visible) = revealed.take().unwrap();
        assert!(
            matches!(location, marknoria_gtk::reader::Location::Cell { table: t, row: r, column: c } if t == *table && r == *row && c == columns[0])
        );
        assert!(visible, "Source target {target} did not become visible");
        eprintln!(
            "Visible line {target} after {}ms",
            preview_start.elapsed().as_millis()
        );
    }
    for (table, row, columns, line, cells) in expected {
        let result = Rc::new(std::cell::RefCell::new(None));
        let callback = result.clone();
        reader
            .table_window(table, row, columns.clone(), move |reply| {
                callback.replace(Some(reply.result));
            })
            .unwrap();
        while result.borrow().is_none() {
            assert!(std::time::Instant::now() < deadline);
            context.iteration(false);
            std::thread::sleep(Duration::from_millis(1));
        }
        let projected = result.take().unwrap().unwrap();
        let pos = row - projected.row_start;
        assert_eq!(projected.row_lines[pos], line);
        assert_eq!(projected.columns, columns);
        let actual = &projected.rows[pos];
        assert_eq!(actual.len(), cells.len());
        for (spans, cell) in actual.iter().zip(&cells) {
            assert!(spans.iter().all(|v| v.text.len() <= 65536));
            let text = spans.iter().map(|v| v.text.as_str()).collect::<String>();
            assert!(
                text == *cell,
                "line {line}: projected {} expected {} bytes",
                text.len(),
                cell.len()
            );
        }
        eprintln!(
            "Verified line {line} table {table} row {row} max cell {} bytes",
            cells.iter().map(String::len).max().unwrap()
        );
    }
    if std::env::var_os("STUDIO_SDK_CAPTURE").is_some() {
        let mut layouts = String::new();
        for width in [700, 500, 420, 920] {
            capture(&pane, width, &context);
            let (actions, clipped) = check_layout(&pane, &frame, width);
            layouts.push_str(&format!("{width} {actions} {clipped}\n"));
            if width == 420 && std::env::var_os("STUDIO_SDK_SEARCH").is_some() {
                // Shorter translations can still fit inline at 420px.
                if frame.header.modes[0].is_mapped() {
                    pane.set_position(pane.width() - 330);
                    spin_until(&context, "compact mode allocation", || {
                        !frame.header.modes[0].is_mapped()
                    });
                }
                check_menu(&frame, &reader, &context);
                assert_eq!(reader.state().view, View::Preview);
                std::fs::write(root.join("menu-verified"), "").unwrap();
            }
        }
        std::fs::write(root.join("layout"), layouts).unwrap();
    }
    if std::env::var_os("STUDIO_SDK_CELL_DIALOG").is_some() {
        // Measure GTK responsiveness separately from AT-SPI round trips.
        let mut last = std::time::Instant::now();
        let mut gap = Duration::ZERO;
        std::fs::write(root.join("dialog-ready"), "").unwrap();
        while !root.join("dialog-done").is_file() {
            assert!(
                std::time::Instant::now() < deadline,
                "Full cell action timed out"
            );
            context.iteration(false);
            gap = gap.max(last.elapsed());
            last = std::time::Instant::now();
            std::thread::sleep(Duration::from_millis(2));
        }
        eprintln!("Full cell main-loop max gap {}ms", gap.as_millis());
    }
    if let Some(candidate) = candidate {
        reader.set_view(View::Source).unwrap();
        wait(Lifecycle::Ready, Some(View::Source));
        reader.go_to_source_line(target).unwrap();
        wait(Lifecycle::Ready, Some(View::Source));
        assert_eq!(reader.state().source_line, target);
        interrupt_index(&reader, &candidate, &file);
        drop(candidate);
        std::fs::write(root.join("index-verified"), "").unwrap();
    }
    assert!(frame.header.close.is_sensitive());
    frame.header.close.emit_clicked();
    wait(Lifecycle::Closed, None);
    assert!(!frame.header.close.is_sensitive());
    reader.dispose();
    window.close();
    if let Some(snapshot) = grant {
        drop(snapshot);
        assert!(!file.exists());
        std::fs::write(root.join("snapshot-removed"), "").unwrap();
    }
    eprintln!(
        "Ready {ready_ms}ms, {headings} headings, line {target} at {source_ms}ms, round trip {}ms",
        started.elapsed().as_millis()
    );
    std::fs::write(root.join("probe-completed"), target.to_string()).unwrap();
    println!("Studio and MarkNoria GTK Wayland probe passed");
}
