//! What the log says about a panic (docs/architecture/logging.md).

use std::panic;
use std::sync::Once;

use crate::log_target;

/// Logs where a panic happens, in place of the message Rust prints to standard error: that
/// message can quote a character of the text it was about, which may be what the user typed.
/// Debug builds print it as well. Frontends call this at start-up; later calls do nothing.
pub fn log_panics() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let print = cfg!(debug_assertions).then(panic::take_hook);
        panic::set_hook(Box::new(move |info| {
            if let Some(place) = info.location() {
                log::error!(target: log_target::ENGINE, "panic at {}:{}", place.file(), place.line());
            }
            if let Some(print) = &print {
                print(info);
            }
        }));
    });
}
