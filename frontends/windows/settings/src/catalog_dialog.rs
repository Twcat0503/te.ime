//! Modal Win32 dialog for browsing and installing official/verified and third-party
//! plugins via `te-plugin.exe` (ADR-0043 Phase 2–3).

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::HFONT;
use windows::Win32::System::SystemServices::SS_NOPREFIX;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, BS_PUSHBUTTON, ES_AUTOHSCROLL, IDCANCEL, IDOK, KillTimer, LB_ADDSTRING,
    LB_ERR, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, LBN_DBLCLK, LBN_SELCHANGE,
    LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING,
    PostMessageW, SetTimer, WM_APP, WM_CLOSE, WM_COMMAND, WM_TIMER, WS_BORDER, WS_TABSTOP,
    WS_VSCROLL,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::catalog_client::{
    self, CatalogPlugin, CatalogResponse, InspectSourceResult, InstallResult, OFFICIAL_CATALOG_URL,
};
use crate::controls::{enable, send, set_text, text};
use crate::modal::{
    self, BUTTON_HEIGHT, BUTTON_WIDTH, FIELD_DROP, FIELD_HEIGHT, GAP, MARGIN, Modal,
};
use crate::{dialogs, focus};

const CLASS: PCWSTR = w!("te.ime.settings.catalog");
const TITLE: &str = "外掛目錄";
const WM_CATALOG_RESULT: u32 = WM_APP + 2;
const RETRY_TIMER: usize = 1;
const RETRY_MS: u32 = 100;

thread_local! {
    /// Results that arrived while the dialog state was borrowed, i.e. inside a message box a
    /// handler opened. Dropping one would leave `busy` set (and the dialog refuses to close
    /// while busy); posting it again would starve the message box of input, because posted
    /// messages are retrieved before input. A low-priority timer hands them over instead.
    static PENDING: RefCell<Vec<JobOutput>> = const { RefCell::new(Vec::new()) };
}

const ID_LIST: i32 = 300;
const ID_RELOAD: i32 = 301;
const ID_RESET_URL: i32 = 302;
const ID_INSTALL: i32 = 303;
const ID_THIRD_PARTY: i32 = 304;

enum JobKind {
    LoadCatalog {
        catalog_url: Option<String>,
    },
    Install {
        id: String,
        catalog_url: Option<String>,
        overwrite: bool,
    },
    InspectSource {
        spec: String,
        sha256: Option<String>,
    },
    InstallSource {
        spec: String,
        sha256: String,
        overwrite: bool,
    },
}

enum JobOutput {
    Catalog(Result<CatalogResponse, String>),
    Install(Result<InstallResult, String>),
    InspectSource {
        spec: String,
        result: Result<InspectSourceResult, String>,
    },
}

struct Controls {
    status_line: HWND,
    url_edit: HWND,
    btn_reload: HWND,
    btn_reset_url: HWND,
    list: HWND,
    detail: HWND,
    btn_install: HWND,
    source_edit: HWND,
    sha_edit: HWND,
    btn_third_party: HWND,
    feedback: HWND,
    btn_close: HWND,
}

struct DialogState {
    exe: PathBuf,
    ime_dir: PathBuf,
    controls: Controls,
    plugins: Vec<CatalogPlugin>,
    /// The `--catalog` of the catalog `plugins` came from. The address in the field may have
    /// been edited since or have failed to load, and the rows and their trust labels belong
    /// only to this one.
    shown_catalog: Option<String>,
    official_catalog: bool,
    /// Whether a catalog was read, so that an empty list can say it is empty rather than ask
    /// for a choice.
    loaded: bool,
    busy: bool,
    done: bool,
}

fn effective_catalog_url(controls: &Controls) -> Option<String> {
    catalog_client::catalog_argument(&text(controls.url_edit))
}

fn selected_plugin(state: &DialogState) -> Option<&CatalogPlugin> {
    let idx = send(state.controls.list, LB_GETCURSEL, 0, 0);
    if idx == LB_ERR as isize {
        return None;
    }
    usize::try_from(idx).ok().and_then(|i| state.plugins.get(i))
}

fn refresh_selection(state: &DialogState) {
    let c = &state.controls;
    enable(c.btn_reload, !state.busy);
    enable(c.btn_reset_url, !state.busy);
    enable(c.btn_third_party, !state.busy);
    enable(c.btn_close, !state.busy);

    if let Some(plugin) = selected_plugin(state) {
        set_text(c.detail, &catalog_client::format_plugin_detail(plugin));
        let label = format!("{}(&I)", catalog_client::install_label(plugin));
        set_text(c.btn_install, &label);
        enable(c.btn_install, !state.busy && plugin.supported);
    } else {
        let empty = state.loaded && state.plugins.is_empty();
        set_text(
            c.detail,
            if empty {
                "沒有外掛"
            } else {
                "選擇外掛"
            },
        );
        set_text(c.btn_install, "安裝(&I)");
        enable(c.btn_install, false);
    }
}

fn populate_list(state: &mut DialogState) {
    let prev = send(state.controls.list, LB_GETCURSEL, 0, 0);
    send(state.controls.list, LB_RESETCONTENT, 0, 0);
    for plugin in &state.plugins {
        let label = HSTRING::from(catalog_client::format_catalog_row(plugin));
        send(
            state.controls.list,
            LB_ADDSTRING,
            0,
            label.as_ptr() as isize,
        );
    }
    if !state.plugins.is_empty() {
        let idx = usize::try_from(prev)
            .ok()
            .map_or(0, |i| i.min(state.plugins.len() - 1));
        send(state.controls.list, LB_SETCURSEL, idx, 0);
    }
    refresh_selection(state);
}

fn spawn_job(hwnd: HWND, state: &mut DialogState, kind: JobKind, busy_msg: &str) {
    if state.busy {
        return;
    }
    focus::remember(hwnd);
    state.busy = true;
    set_text(state.controls.feedback, busy_msg);
    refresh_selection(state);
    focus::keep_keys(hwnd);

    let hwnd_raw = hwnd.0 as usize;
    let exe = state.exe.clone();
    let ime_dir = state.ime_dir.clone();

    std::thread::spawn(move || {
        let out = execute_job(&exe, &ime_dir, kind);
        let boxed = Box::into_raw(Box::new(out));
        // SAFETY: `hwnd_raw` is live until `!busy`; `WM_CATALOG_RESULT` reclaims `boxed`.
        let posted = unsafe {
            PostMessageW(
                Some(HWND(hwnd_raw as *mut _)),
                WM_CATALOG_RESULT,
                WPARAM(0),
                LPARAM(boxed as isize),
            )
        };
        if posted.is_err() {
            // SAFETY: receiver unavailable; reclaim `boxed` here.
            unsafe {
                drop(Box::from_raw(boxed));
            }
        }
    });
}

fn execute_job(exe: &Path, ime_dir: &Path, kind: JobKind) -> JobOutput {
    match kind {
        JobKind::LoadCatalog { catalog_url } => {
            let mut args = vec!["catalog", "--json"];
            if let Some(ref url) = catalog_url {
                args.extend(["--catalog", url.as_str()]);
            }
            let res = catalog_client::run_te_plugin(exe, ime_dir, &args)
                .and_then(|raw| catalog_client::parse_catalog_json(&raw));
            JobOutput::Catalog(res)
        }
        JobKind::Install {
            id,
            catalog_url,
            overwrite,
        } => {
            let mut args = vec!["install", id.as_str(), "--json"];
            if let Some(ref url) = catalog_url {
                args.extend(["--catalog", url.as_str()]);
            }
            if overwrite {
                args.push("--overwrite");
            }
            let res = catalog_client::run_te_plugin(exe, ime_dir, &args)
                .and_then(|raw| catalog_client::parse_install_json(&raw));
            JobOutput::Install(res)
        }
        JobKind::InspectSource { spec, sha256 } => {
            let mut args = vec!["inspect-source", spec.as_str(), "--json"];
            if let Some(ref hex) = sha256 {
                args.extend(["--sha256", hex.as_str()]);
            }
            let res = catalog_client::run_te_plugin(exe, ime_dir, &args)
                .and_then(|raw| catalog_client::parse_inspect_source_json(&raw));
            JobOutput::InspectSource { spec, result: res }
        }
        JobKind::InstallSource {
            spec,
            sha256,
            overwrite,
        } => {
            let mut args = vec![
                "install-source",
                spec.as_str(),
                "--sha256",
                sha256.as_str(),
                "--json",
            ];
            if overwrite {
                args.push("--overwrite");
            }
            let res = catalog_client::run_te_plugin(exe, ime_dir, &args)
                .and_then(|raw| catalog_client::parse_install_json(&raw));
            JobOutput::Install(res)
        }
    }
}

fn handle_worker_output(hwnd: HWND, state: &mut DialogState, output: JobOutput) {
    show_output(hwnd, state, output);
    if !state.busy {
        focus::restore(hwnd);
    }
}

fn show_output(hwnd: HWND, state: &mut DialogState, output: JobOutput) {
    state.busy = false;
    match output {
        JobOutput::Catalog(Ok(cat)) => {
            state.shown_catalog = catalog_client::catalog_argument(&cat.catalog_url);
            state.official_catalog = cat.official;
            state.loaded = true;
            state.plugins = cat.plugins;
            let count = state.plugins.len();
            let status = if cat.official {
                format!("官方目錄・{count} 個外掛")
            } else {
                format!("非官方目錄・{count} 個外掛，未經 te.ime 審核")
            };
            set_text(state.controls.status_line, &status);
            populate_list(state);
            set_text(state.controls.feedback, "");
        }
        JobOutput::Catalog(Err(err)) => {
            set_text(state.controls.status_line, "無法載入目錄");
            set_text(state.controls.feedback, &err);
            refresh_selection(state);
            modal::tell(
                hwnd,
                TITLE,
                &format!("無法載入目錄：\n\n{err}"),
                MB_ICONERROR,
            );
        }
        JobOutput::Install(Ok(res)) => {
            refresh_selection(state);
            let msg = format!("已安裝「{}」", res.name);
            set_text(state.controls.feedback, &msg);
            modal::tell(hwnd, TITLE, &msg, MB_ICONINFORMATION);
            let catalog_url = if state.loaded {
                state.shown_catalog.clone()
            } else {
                effective_catalog_url(&state.controls)
            };
            spawn_job(hwnd, state, JobKind::LoadCatalog { catalog_url }, "載入中…");
        }
        JobOutput::Install(Err(err)) => {
            refresh_selection(state);
            set_text(state.controls.feedback, &err);
            modal::tell(
                hwnd,
                TITLE,
                &format!("無法安裝外掛：\n\n{err}"),
                MB_ICONERROR,
            );
        }
        JobOutput::InspectSource {
            spec,
            result: Ok(info),
        } => {
            refresh_selection(state);
            if modal::ask(
                hwnd,
                TITLE,
                &catalog_client::confirm_source_message(&info),
                true,
            ) {
                let sha = info.sha256;
                let overwrite = info.installed;
                spawn_job(
                    hwnd,
                    state,
                    JobKind::InstallSource {
                        spec,
                        sha256: sha,
                        overwrite,
                    },
                    "安裝中…",
                );
            } else {
                set_text(state.controls.feedback, "");
            }
        }
        JobOutput::InspectSource {
            spec: _,
            result: Err(err),
        } => {
            refresh_selection(state);
            set_text(state.controls.feedback, &err);
            modal::tell(
                hwnd,
                TITLE,
                &format!("無法檢查來源：\n\n{err}"),
                MB_ICONERROR,
            );
        }
    }
}

/// What Enter does where the keyboard is, when that is not a button.
fn enter_command(hwnd: HWND, state: &DialogState) -> Option<i32> {
    let c = &state.controls;
    let control = focus::current(hwnd)?;
    if control == c.url_edit {
        Some(ID_RELOAD)
    } else if control == c.source_edit || control == c.sha_edit {
        Some(ID_THIRD_PARTY)
    } else if control == c.list {
        Some(ID_INSTALL)
    } else {
        None
    }
}

fn handle_command(hwnd: HWND, id: i32, notify: u16, cell: &RefCell<DialogState>) {
    if id == IDOK.0 {
        let command = cell
            .try_borrow()
            .ok()
            .and_then(|state| enter_command(hwnd, &state));
        if let Some(id) = command {
            handle_command(hwnd, id, 0, cell);
        }
        return;
    }

    if id == ID_LIST && notify as u32 == LBN_DBLCLK {
        handle_command(hwnd, ID_INSTALL, 0, cell);
        return;
    }

    if id == ID_LIST && notify as u32 == LBN_SELCHANGE {
        if let Ok(state) = cell.try_borrow() {
            refresh_selection(&state);
        }
        return;
    }

    if id == IDCANCEL.0 {
        if let Ok(mut state) = cell.try_borrow_mut() {
            if !state.busy {
                state.done = true;
            } else {
                set_text(state.controls.feedback, "下載中，請稍候…");
            }
        }
        return;
    }

    if id == ID_INSTALL {
        let prompt_data = cell.try_borrow().ok().and_then(|state| {
            if state.busy {
                return None;
            }
            selected_plugin(&state).filter(|p| p.supported).map(|p| {
                (
                    p.id.clone(),
                    p.installed,
                    p.kind == "program" || p.trust == "third-party",
                    catalog_client::confirm_install_message(p),
                    state.shown_catalog.clone(),
                )
            })
        });
        let Some((plugin_id, overwrite, warn, msg, catalog_url)) = prompt_data else {
            return;
        };
        if !modal::ask(hwnd, TITLE, &msg, warn) {
            return;
        }
        if let Ok(mut state) = cell.try_borrow_mut() {
            spawn_job(
                hwnd,
                &mut state,
                JobKind::Install {
                    id: plugin_id,
                    catalog_url,
                    overwrite,
                },
                "安裝中…",
            );
        }
        return;
    }

    let Ok(mut state) = cell.try_borrow_mut() else {
        return;
    };
    if state.busy {
        return;
    }

    match id {
        ID_RESET_URL => {
            set_text(state.controls.url_edit, OFFICIAL_CATALOG_URL);
            spawn_job(
                hwnd,
                &mut state,
                JobKind::LoadCatalog { catalog_url: None },
                "載入中…",
            );
        }
        ID_RELOAD => {
            let catalog_url = effective_catalog_url(&state.controls);
            spawn_job(
                hwnd,
                &mut state,
                JobKind::LoadCatalog { catalog_url },
                "載入中…",
            );
        }
        ID_THIRD_PARTY => {
            let source_edit = state.controls.source_edit;
            let spec = text(source_edit).trim().to_owned();
            let sha_text = text(state.controls.sha_edit).trim().to_owned();
            if spec.is_empty() {
                drop(state);
                modal::tell(hwnd, TITLE, "請輸入網址", MB_ICONWARNING);
                focus::set(source_edit);
                return;
            }
            let sha = (!sha_text.is_empty()).then_some(sha_text);
            spawn_job(
                hwnd,
                &mut state,
                JobKind::InspectSource { spec, sha256: sha },
                "檢查中…",
            );
        }
        _ => {}
    }
}

unsafe extern "system" fn dialog_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CATALOG_RESULT {
        // SAFETY: allocated by `spawn_job` via `Box::into_raw`.
        let out = unsafe { Box::from_raw(lparam.0 as *mut JobOutput) };
        // SAFETY: `show` runs this dialog with a `RefCell<DialogState>`.
        let Some(cell) = (unsafe { modal::state::<DialogState>(hwnd) }) else {
            return LRESULT(0);
        };
        match cell.try_borrow_mut() {
            Ok(mut state) => handle_worker_output(hwnd, &mut state, *out),
            Err(_) => {
                PENDING.with_borrow_mut(|pending| pending.push(*out));
                // SAFETY: a timer on this live window; killed once the results are handled.
                unsafe { SetTimer(Some(hwnd), RETRY_TIMER, RETRY_MS, None) };
            }
        }
        return LRESULT(0);
    }
    if msg == WM_TIMER && wparam.0 == RETRY_TIMER {
        // SAFETY: as above.
        if let Some(cell) = unsafe { modal::state::<DialogState>(hwnd) }
            && let Ok(mut state) = cell.try_borrow_mut()
        {
            // SAFETY: the timer set on this window above.
            let _ = unsafe { KillTimer(Some(hwnd), RETRY_TIMER) };
            while let Some(out) =
                PENDING.with_borrow_mut(|pending| (!pending.is_empty()).then(|| pending.remove(0)))
            {
                handle_worker_output(hwnd, &mut state, out);
            }
        }
        return LRESULT(0);
    }
    if msg == WM_CLOSE || msg == WM_COMMAND {
        let (id, notify) = if msg == WM_CLOSE {
            (IDCANCEL.0, 0)
        } else {
            (
                (wparam.0 & 0xffff) as u16 as i32,
                (wparam.0 >> 16 & 0xffff) as u16,
            )
        };
        // SAFETY: as above.
        if let Some(cell) = unsafe { modal::state(hwnd) } {
            handle_command(hwnd, id, notify, cell);
            return LRESULT(0);
        }
    }
    modal::default_proc(hwnd, msg, wparam, lparam)
}

/// Shows the modal plugin catalog browser & installer (`te-plugin.exe`).
pub fn show(owner: HWND, font: Option<HFONT>, exe: &Path, ime_dir: &Path) {
    const WIDTH: i32 = 606;
    const RIGHT: i32 = MARGIN + WIDTH;
    const EDIT: u32 = WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32;
    const BUTTON: u32 = WS_TABSTOP.0 | BS_PUSHBUTTON as u32;

    let Some(mut ui) = Modal::new(
        owner,
        font,
        CLASS,
        Some(dialog_proc),
        TITLE,
        [WIDTH + 2 * MARGIN, 534],
    ) else {
        return;
    };

    let status_line = ui.add(
        w!("STATIC"),
        "載入中…",
        SS_NOPREFIX.0,
        2000,
        [MARGIN, 16, WIDTH, 18],
    );

    ui.add(
        w!("STATIC"),
        "目錄網址(&U)",
        0,
        2001,
        [MARGIN, 44, WIDTH, 18],
    );
    let url_edit = ui.add(
        w!("EDIT"),
        OFFICIAL_CATALOG_URL,
        EDIT,
        2002,
        [
            MARGIN,
            62 + FIELD_DROP,
            WIDTH - 84 - 100 - 2 * GAP,
            FIELD_HEIGHT,
        ],
    );
    let btn_reload = ui.add(
        w!("BUTTON"),
        "載入(&L)",
        BUTTON,
        ID_RELOAD,
        [RIGHT - 100 - GAP - 84, 62, 84, BUTTON_HEIGHT],
    );
    let btn_reset_url = ui.add(
        w!("BUTTON"),
        "官方目錄(&O)",
        BUTTON,
        ID_RESET_URL,
        [RIGHT - 100, 62, 100, BUTTON_HEIGHT],
    );

    let list = ui.add(
        w!("LISTBOX"),
        "",
        WS_TABSTOP.0 | WS_VSCROLL.0 | WS_BORDER.0 | LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32,
        ID_LIST,
        [MARGIN, 102, WIDTH, 136],
    );
    ui.name(list, TITLE);
    let detail = ui.add(
        w!("STATIC"),
        "選擇外掛",
        SS_NOPREFIX.0,
        2003,
        [MARGIN, 248, WIDTH, 80],
    );
    let btn_install = ui.add(
        w!("BUTTON"),
        "安裝(&I)",
        WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
        ID_INSTALL,
        [MARGIN, 336, 110, BUTTON_HEIGHT],
    );

    ui.add(
        w!("STATIC"),
        "從網址安裝(&W)",
        0,
        2004,
        [MARGIN, 388, WIDTH, 18],
    );
    let source_edit = ui.add(
        w!("EDIT"),
        "",
        EDIT,
        2005,
        [MARGIN, 408, WIDTH, FIELD_HEIGHT],
    );
    dialogs::set_cue(source_edit, "github:owner/repo 或 https://…/plugin.zip");
    let sha_edit = ui.add(
        w!("EDIT"),
        "",
        EDIT,
        2006,
        [MARGIN, 436 + FIELD_DROP, WIDTH - 126 - GAP, FIELD_HEIGHT],
    );
    dialogs::set_cue(sha_edit, "SHA-256（.zip 網址必填）");
    ui.name(sha_edit, "SHA-256（.zip 網址必填）");
    let btn_third_party = ui.add(
        w!("BUTTON"),
        "檢查並安裝(&C)…",
        BUTTON,
        ID_THIRD_PARTY,
        [RIGHT - 126, 436, 126, BUTTON_HEIGHT],
    );

    let feedback = ui.add(
        w!("STATIC"),
        "",
        SS_NOPREFIX.0,
        2008,
        [MARGIN, 484, WIDTH - BUTTON_WIDTH - MARGIN, 34],
    );
    let btn_close = ui.add(
        w!("BUTTON"),
        "關閉",
        BUTTON,
        IDCANCEL.0,
        [RIGHT - BUTTON_WIDTH, 486, BUTTON_WIDTH, BUTTON_HEIGHT],
    );

    let controls = Controls {
        status_line,
        url_edit,
        btn_reload,
        btn_reset_url,
        list,
        detail,
        btn_install,
        source_edit,
        sha_edit,
        btn_third_party,
        feedback,
        btn_close,
    };

    let state = RefCell::new(DialogState {
        exe: exe.to_path_buf(),
        ime_dir: ime_dir.to_path_buf(),
        controls,
        plugins: Vec::new(),
        shown_catalog: None,
        official_catalog: true,
        loaded: false,
        busy: false,
        done: false,
    });
    refresh_selection(&state.borrow());

    let dialog = ui.window;
    ui.run(
        &state,
        Some(list),
        || {
            spawn_job(
                dialog,
                &mut state.borrow_mut(),
                JobKind::LoadCatalog { catalog_url: None },
                "載入中…",
            );
        },
        |state| state.done,
    );
    PENDING.with_borrow_mut(Vec::clear);
}
