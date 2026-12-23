//! Runtime log for developers (docs/architecture/logging.md): records of the core and of this
//! frontend go to `OutputDebugString`, which DebugView or an attached debugger shows. The DLL
//! runs inside other people's applications, so it writes no files and reads its level from
//! the user's registry instead of the application's environment.

use std::sync::Once;

use log::{LevelFilter, Log, Metadata, Record};
use windows::Win32::System::Diagnostics::Debug::OutputDebugStringW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::core::HSTRING;

use crate::icon::registry_dword;

/// Target of this frontend's own records, as on macOS.
pub const APP: &str = "app";

const KEY: &str = "Software\\te.ime";
const VALUE: &str = "LogLevel";

struct DebugOutput;

static LOGGER: DebugOutput = DebugOutput;

impl Log for DebugOutput {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        // SAFETY: no preconditions.
        let thread = unsafe { GetCurrentThreadId() };
        let line = format!(
            "te.ime tid={thread} {} {}: {}\n",
            record.level(),
            record.target(),
            record.args()
        );
        // SAFETY: the string outlives the call.
        unsafe { OutputDebugStringW(&HSTRING::from(line)) };
    }

    fn flush(&self) {}
}

/// `LogLevel` is a DWORD in `log::LevelFilter` order: 0 off, 1 error, 2 warn, 3 info,
/// 4 debug, 5 trace. Without it only errors and warnings are written.
fn level() -> LevelFilter {
    match registry_dword(KEY, VALUE) {
        Some(0) => LevelFilter::Off,
        Some(1) => LevelFilter::Error,
        None | Some(2) => LevelFilter::Warn,
        Some(3) => LevelFilter::Info,
        Some(4) => LevelFilter::Debug,
        Some(_) => LevelFilter::Trace,
    }
}

/// Installs the logger once per process; the level is read then, so a change applies to
/// applications started afterwards.
pub fn init() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        if log::set_logger(&LOGGER).is_ok() {
            log::set_max_level(level());
        }
        te_core::log_panics();
    });
}
