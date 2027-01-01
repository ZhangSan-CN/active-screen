//! `AppController`: hidden message window, tray, display-change debounce,
//! session notifications, hook event dispatch and subsystem orchestration.

use crate::input::{self, ALT_TAB_ENABLED, AppEvent, GESTURE_ENABLED, START_ENABLED};
use crate::integrations::{powertoys, swipes, windhawk};
use crate::logging;
use crate::platform;
use crate::platform::*;
use crate::settings;
use crate::start_launcher::StartLauncher;
use crate::switcher::Switcher;
use crate::tray::{MenuCommand, Tray};
use activescreen_core::config::{PER_SCREEN_ALT_TAB, START_FOLLOWS_CURSOR, SWIPE_SHORTCUTS};
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::Receiver;

pub static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

pub const TIMER_SHOW: usize = 1;
pub const TIMER_ALTWATCH: usize = 2;
pub const TIMER_GESTURE_HIDE: usize = 3;
pub const TIMER_NATIVE_SWITCH: usize = 4;
pub const TIMER_DISPLAY: usize = 10;

static EVENTS: Mutex<Option<Receiver<AppEvent>>> = Mutex::new(None);
static APP: Mutex<Option<App>> = Mutex::new(None);

const CLASS_NAME: &str = "ActiveScreenMsg";

pub fn set_event_receiver(rx: Receiver<AppEvent>) {
    if let Ok(mut guard) = EVENTS.lock() {
        *guard = Some(rx);
    }
}

pub fn set_main_timer(id: usize, ms: u32) {
    let hwnd = MAIN_HWND.load(Ordering::Relaxed);
    if hwnd != 0 {
        // SAFETY: timer id belongs to the main window; no callback procedure.
        unsafe {
            SetTimer(hwnd, id, ms, None);
        }
    }
}

pub fn kill_main_timer(id: usize) {
    let hwnd = MAIN_HWND.load(Ordering::Relaxed);
    if hwnd != 0 {
        // SAFETY: kills a timer created with SetTimer above.
        unsafe {
            KillTimer(hwnd, id);
        }
    }
}

struct App {
    launcher: StartLauncher,
    switcher: Switcher,
    tray: Tray,
}

impl App {
    fn apply_screens(&mut self) {
        let multi = platform::monitor::multi();
        input::set_wanted(multi);
        self.switcher.set_active(multi);
        self.tray.set_visible(multi);
        swipes::apply(GESTURE_ENABLED.load(Ordering::Relaxed) && multi);
        logging::write(if multi {
            "two or more screens: active"
        } else {
            "one screen: inactive, Windows untouched"
        });
        windhawk::apply_screens(multi);
        powertoys::apply_screens(multi);
    }
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R, default: R) -> R {
    match APP.lock() {
        Ok(mut guard) => match guard.as_mut() {
            Some(app) => f(app),
            None => default,
        },
        Err(_) => default,
    }
}

fn open_uri(uri: &str) {
    let verb = wide("open");
    let target = wide(uri);
    // SAFETY: NUL-terminated strings valid for the call; failure is ignored.
    unsafe {
        ShellExecuteW(
            0,
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

fn handle_menu(cmd: MenuCommand) {
    match cmd {
        MenuCommand::ToggleStart => {
            let on = !START_ENABLED.load(Ordering::Relaxed);
            START_ENABLED.store(on, Ordering::Relaxed);
            settings::set(START_FOLLOWS_CURSOR, on);
        }
        MenuCommand::ToggleAltTab => {
            let on = !ALT_TAB_ENABLED.load(Ordering::Relaxed);
            ALT_TAB_ENABLED.store(on, Ordering::Relaxed);
            settings::set(PER_SCREEN_ALT_TAB, on);
        }
        MenuCommand::ToggleSwipes => {
            let on = !GESTURE_ENABLED.load(Ordering::Relaxed);
            GESTURE_ENABLED.store(on, Ordering::Relaxed);
            settings::set(SWIPE_SHORTCUTS, on);
            let multi = platform::monitor::multi();
            swipes::apply(on && multi);
        }
        MenuCommand::ToggleAutostart => {
            settings::set_autostart(!settings::is_autostart());
        }
        MenuCommand::OpenTouchpad => open_uri("ms-settings:devices-touchpad"),
        MenuCommand::OpenTaskbar => open_uri("ms-settings:taskbar"),
        MenuCommand::OpenDisplay => open_uri("ms-settings:display"),
        MenuCommand::OpenProject => open_uri("https://github.com/suryanshranjan/active-screen"),
        MenuCommand::Exit => post_quit(),
    }
}

fn post_quit() {
    // SAFETY: ends the main message loop.
    unsafe {
        PostQuitMessage(0);
    }
}

fn dispatch_event(ev: AppEvent) {
    match ev {
        AppEvent::WinTapped => {
            with_app(
                |app| {
                    app.launcher
                        .open_start_on(platform::monitor::cursor_monitor())
                },
                (),
            );
        }
        AppEvent::CloseStart => with_app(|app| app.launcher.close_start(), ()),
        AppEvent::SwitchBegin(reverse) => with_app(|app| app.switcher.begin(reverse), ()),
        AppEvent::SwitchStep(d) => with_app(|app| app.switcher.step(d), ()),
        AppEvent::SwitchCommit => with_app(|app| app.switcher.commit(), ()),
        AppEvent::SwitchCancel => with_app(|app| app.switcher.cancel(), ()),
        AppEvent::Gesture(d) => with_app(|app| app.switcher.gesture_step(d), ()),
    }
}

fn drain_events() {
    loop {
        let ev = match EVENTS.lock() {
            Ok(guard) => guard.as_ref().and_then(|rx| rx.try_recv().ok()),
            Err(_) => None,
        };
        let Some(ev) = ev else {
            break;
        };
        dispatch_event(ev);
    }
}

fn show_tray_menu() {
    let cmd = with_app(|app| app.tray.show_menu(), None);
    if let Some(cmd) = cmd {
        handle_menu(cmd);
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match msg {
        WM_DISPLAYCHANGE => {
            set_main_timer(TIMER_DISPLAY, 700);
            0
        }
        WM_TIMER => {
            match wparam {
                TIMER_DISPLAY => {
                    kill_main_timer(TIMER_DISPLAY);
                    with_app(|app| app.apply_screens(), ());
                }
                TIMER_SHOW => with_app(|app| app.switcher.on_show_timer(), ()),
                TIMER_ALTWATCH => with_app(|app| app.switcher.on_alt_watch_timer(), ()),
                TIMER_GESTURE_HIDE => with_app(|app| app.switcher.on_gesture_hide_timer(), ()),
                TIMER_NATIVE_SWITCH => with_app(|app| app.switcher.on_native_switch_timer(), ()),
                _ => {}
            }
            0
        }
        WM_WTSSESSION_CHANGE => {
            if wparam == WTS_SESSION_UNLOCK || wparam == WTS_CONSOLE_CONNECT {
                input::reinstall();
            }
            0
        }
        WM_QUERYENDSESSION => {
            swipes::apply(false); // Windows' own swipes until ActiveScreen runs again
            1
        }
        WM_APP_EVENT => {
            drain_events();
            0
        }
        WM_APP_CLICK => {
            with_app(|app| app.switcher.on_item_clicked(wparam as i32), ());
            0
        }
        WM_TRAY_CALLBACK => {
            let ev = lparam as u32;
            if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU {
                show_tray_menu();
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn register_class() {
    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let name = wide(CLASS_NAME);
    let wc = WNDCLASSEXW {
        cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfn_wnd_proc: main_wnd_proc as *const () as usize,
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance: hinstance,
        h_icon: 0,
        h_cursor: 0,
        hbr_background: 0,
        lpsz_menu_name: std::ptr::null(),
        lpsz_class_name: name.as_ptr(),
        h_icon_sm: 0,
    };
    // SAFETY: valid WNDCLASSEXW; class registered once per process.
    unsafe {
        RegisterClassExW(&wc);
    }
}

pub fn run() {
    register_class();
    let name = wide(CLASS_NAME);
    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
    // SAFETY: hidden top-level window so it receives broadcast display changes.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            name.as_ptr(),
            name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            hinstance,
            std::ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        return;
    }
    MAIN_HWND.store(hwnd, Ordering::SeqCst);
    // SAFETY: benign; enables WM_WTSSESSION_CHANGE.
    unsafe {
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
    }

    let tray = Tray::new(hwnd);
    let launcher = StartLauncher::new();
    let switcher = Switcher::new();
    if let Ok(mut guard) = APP.lock() {
        *guard = Some(App {
            launcher,
            switcher,
            tray,
        });
    }

    START_ENABLED.store(settings::get(START_FOLLOWS_CURSOR, true), Ordering::SeqCst);
    ALT_TAB_ENABLED.store(settings::get(PER_SCREEN_ALT_TAB, true), Ordering::SeqCst);
    GESTURE_ENABLED.store(settings::get(SWIPE_SHORTCUTS, false), Ordering::SeqCst);

    let multi = platform::monitor::multi();
    swipes::apply(GESTURE_ENABLED.load(Ordering::Relaxed) && multi);
    input::WANTED.store(multi, Ordering::SeqCst);
    input::start();
    with_app(|app| app.tray.set_visible(multi), ());
    if settings::repair_autostart() {
        logging::write("autostart: Run entry pointed at a missing exe, redirected to this one");
    }
    logging::write(if multi {
        "started: two or more screens, active"
    } else {
        "started: one screen, inactive"
    });
    windhawk::apply_screens(multi);
    powertoys::apply_screens(multi);

    let mut msg = MSG::default();
    loop {
        // SAFETY: standard message loop; returns 0 on WM_QUIT.
        let r = unsafe { GetMessageW(&mut msg, 0, 0, 0) };
        if r <= 0 {
            break;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // SAFETY: undo session notification registration.
    unsafe {
        WTSUnRegisterSessionNotification(hwnd);
    }
    swipes::apply(false); // leave Windows' own swipes behind
    with_app(|app| app.switcher.set_active(false), ());
    crate::switcher::ui::hide();
    if let Ok(mut guard) = APP.lock() {
        // Dropping the app releases the tray icon, icon cache and message window.
        let _ = guard.take();
    }
    MAIN_HWND.store(0, Ordering::SeqCst);
    // SAFETY: destroys our hidden window before process exit.
    unsafe {
        DestroyWindow(hwnd);
    }
}
