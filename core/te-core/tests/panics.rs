//! What a panic leaves in the log (docs/architecture/logging.md). A test of its own process: the
//! logger and the panic hook belong to the process.

use std::panic::catch_unwind;
use std::sync::Mutex;

use log::{LevelFilter, Log, Metadata, Record};

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Lines;

impl Log for Lines {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        LINES
            .lock()
            .unwrap()
            .push(format!("{}: {}", record.target(), record.args()));
    }

    fn flush(&self) {}
}

#[test]
fn a_panic_is_logged_by_its_place_and_without_the_text_it_was_about() {
    log::set_logger(&Lines).unwrap();
    log::set_max_level(LevelFilter::Trace);
    te_core::log_panics();
    te_core::log_panics();

    let typed = String::from("機密");
    let inside = std::hint::black_box(1);
    let message = catch_unwind(|| typed[inside..].len()).unwrap_err();
    let message = message.downcast_ref::<String>().unwrap();
    assert!(
        message.contains('機'),
        "this panic quotes the text: {message}"
    );

    let lines = LINES.lock().unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("panics.rs:"), "{lines:?}");
    assert!(!lines[0].contains('機') && !lines[0].contains('密'));
}
