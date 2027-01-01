//! Low-level keyboard hook on its own high-priority thread. The callback only
//! reads and updates state and posts bounded non-blocking events to the UI
//! thread; it never blocks on I/O or UI work.

use crate::app::MAIN_HWND;
use crate::integrations::windhawk;
use crate::platform::input::{key_down, send_masked_up};
use crate::platform::monitor::{self, cursor_monitor, primary_monitor};
use crate::platform::process;
use crate::platform::window;
use crate::platform::*;
use activescreen_core::keys::*;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEvent {
    WinTapped,
    CloseStart,
    SwitchBegin(bool),
    SwitchStep(i32),
    SwitchCommit,
    SwitchCancel,
    Gesture(i32),
}

pub static START_ENABLED: AtomicBool = AtomicBool::new(true);
pub static ALT_TAB_ENABLED: AtomicBool = AtomicBool::new(true);
pub static GESTURE_ENABLED: AtomicBool = AtomicBool::new(true);
pub static WANTED: AtomicBool = AtomicBool::new(true);
static SWITCHING: AtomicBool = AtomicBool::new(false);
static HOOK_TID: AtomicU32 = AtomicU32::new(0);
/// Handle of the installed hook. Read lock-free in the callback.
static HOOK_HANDLE: AtomicIsize = AtomicIsize::new(0);
static EVENT_TX: OnceLock<SyncSender<AppEvent>> = OnceLock::new();

struct HookState {
    handle: HHOOK,
    win_held: bool,
    win_combo: bool,
    mask_win_up: bool,
    mask_alt_up: bool,
    swallowed: SwallowedKeys,
    elevated: ElevatedCache,
}

static HOOK_STATE: Mutex<Option<HookState>> = Mutex::new(None);

fn state_init() -> HookState {
    HookState {
        handle: 0,
        win_held: false,
        win_combo: false,
        mask_win_up: false,
        mask_alt_up: false,
        swallowed: SwallowedKeys::default(),
        elevated: ElevatedCache::new(tick_ms()),
    }
}

pub fn reset_switching() {
    SWITCHING.store(false, Ordering::SeqCst);
}

/// Installs the event channel and starts the hook thread. Must be called after
/// the main window exists (`MAIN_HWND` set).
pub fn start() {
    let (tx, rx) = mpsc::sync_channel::<AppEvent>(256);
    let _ = EVENT_TX.set(tx);
    crate::app::set_event_receiver(rx);

    let (ready_tx, ready_rx) = mpsc::channel::<()>();
    let _ = std::thread::Builder::new()
        .name("InputHook".into())
        .spawn(move || hook_thread(ready_tx));
    let _ = ready_rx.recv();
}

fn hook_thread(ready_tx: mpsc::Sender<()>) {
    let tid = unsafe { GetCurrentThreadId() };
    HOOK_TID.store(tid, Ordering::SeqCst);
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
    }
    if let Ok(mut guard) = HOOK_STATE.lock() {
        *guard = Some(state_init());
    }
    install();
    // Create the thread message queue before anyone can post to it.
    let mut peek = MSG::default();
    unsafe {
        PeekMessageW(&mut peek, 0, 0, 0, 0);
        SetTimer(0, 0, 10 * 60 * 1000, None);
    }
    let _ = ready_tx.send(());

    let mut msg = MSG::default();
    loop {
        // SAFETY: standard thread message loop; returns 0 on WM_QUIT.
        let r = unsafe { GetMessageW(&mut msg, 0, 0, 0) };
        if r <= 0 {
            break;
        }
        if msg.message == WM_TIMER || msg.message == WM_APP_REINSTALL {
            // Windows silently drops a hook that ever times out; re-arm it now and then.
            reinstall_state();
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let h = HOOK_HANDLE.swap(0, Ordering::SeqCst);
    if h != 0 {
        // SAFETY: hook handle installed by this thread.
        unsafe {
            UnhookWindowsHookEx(h);
        }
    }
    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(st) = guard.as_mut() {
            st.handle = 0;
        }
    }
    HOOK_TID.store(0, Ordering::SeqCst);
}

fn reinstall_state() {
    let Ok(mut guard) = HOOK_STATE.lock() else {
        return;
    };
    let Some(st) = guard.as_mut() else {
        return;
    };
    if !WANTED.load(Ordering::SeqCst) {
        st.win_held = false;
        st.win_combo = false;
        st.mask_win_up = false;
        st.mask_alt_up = false;
        st.swallowed.clear();
    }
    let old = st.handle;
    st.handle = if WANTED.load(Ordering::SeqCst) {
        // SAFETY: module handle of this process, static hook callback.
        unsafe {
            SetWindowsHookExW(
                WH_KEYBOARD_LL,
                hook_proc,
                GetModuleHandleW(std::ptr::null()),
                0,
            )
        }
    } else {
        0
    };
    HOOK_HANDLE.store(st.handle, Ordering::SeqCst);
    if old != 0 {
        // SAFETY: old hook installed by us.
        unsafe {
            UnhookWindowsHookEx(old);
        }
    }
}

fn install() {
    if let Ok(mut guard) = HOOK_STATE.lock() {
        if let Some(st) = guard.as_mut() {
            st.handle = if WANTED.load(Ordering::SeqCst) {
                unsafe {
                    SetWindowsHookExW(
                        WH_KEYBOARD_LL,
                        hook_proc,
                        GetModuleHandleW(std::ptr::null()),
                        0,
                    )
                }
            } else {
                0
            };
            HOOK_HANDLE.store(st.handle, Ordering::SeqCst);
        }
    }
}

pub fn reinstall() {
    let tid = HOOK_TID.load(Ordering::SeqCst);
    if tid != 0 {
        // SAFETY: posts a message to our own hook thread.
        unsafe {
            PostThreadMessageW(tid, WM_APP_REINSTALL, 0, 0);
        }
    }
}

/// False with a single screen: then there is no keyboard hook at all.
pub fn set_wanted(on: bool) {
    WANTED.store(on, Ordering::SeqCst);
    if !on {
        SWITCHING.store(false, Ordering::SeqCst);
    }
    reinstall();
}

fn fire(event: AppEvent) {
    if let Some(tx) = EVENT_TX.get() {
        if tx.try_send(event).is_ok() {
            let main = MAIN_HWND.load(Ordering::Relaxed);
            if main != 0 {
                // SAFETY: wakes the main window's message loop; receiver drains the channel.
                unsafe {
                    PostMessageW(main, WM_APP_EVENT, 0, 0);
                }
            }
        }
    }
}

fn swallow(st: &mut HookState, vk: u16) -> bool {
    st.swallowed.insert(vk);
    true
}

/// Outcome of one hook callback step. `send_masked` runs only after the
/// hook-state lock has been released: `SendInput` re-enters this hook for the
/// injected events, so calling it while holding the lock deadlocks the hook
/// thread (Windows then unhooks it and later Alt+Tab presses go native).
struct HookOutcome {
    handled: bool,
    send_masked: Option<u16>,
    after_send_event: Option<AppEvent>,
}

impl HookOutcome {
    fn pass() -> Self {
        Self {
            handled: false,
            send_masked: None,
            after_send_event: None,
        }
    }
    fn swallow() -> Self {
        Self {
            handled: true,
            send_masked: None,
            after_send_event: None,
        }
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: usize, lparam: isize) -> isize {
    let handle = HOOK_HANDLE.load(Ordering::SeqCst);
    if code < 0 || lparam == 0 {
        return unsafe { CallNextHookEx(handle, code, wparam, lparam) };
    }
    // SAFETY: Windows passes a valid KBDLLHOOKSTRUCT for WH_KEYBOARD_LL.
    let k = unsafe { std::ptr::read_unaligned(lparam as *const KBDLLHOOKSTRUCT) };
    if k.dw_extra_info == MARKER {
        // Our own injected input: pass straight through without touching locks.
        return unsafe { CallNextHookEx(handle, code, wparam, lparam) };
    }
    let msg = wparam as u32;
    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let outcome = if down {
        let handled = on_down(&k);
        HookOutcome {
            handled,
            send_masked: None,
            after_send_event: None,
        }
    } else {
        on_up(&k)
    };
    // The state lock is not held here: on_up drops its guard before returning.
    if let Some(vk) = outcome.send_masked {
        send_masked_up(vk);
    }
    if let Some(ev) = outcome.after_send_event {
        fire(ev);
    }
    if outcome.handled {
        1
    } else {
        unsafe { CallNextHookEx(handle, code, wparam, lparam) }
    }
}

fn on_down(k: &KBDLLHOOKSTRUCT) -> bool {
    let Ok(mut guard) = HOOK_STATE.lock() else {
        return false;
    };
    let Some(st) = guard.as_mut() else {
        return false;
    };
    let vk = k.vk_code as u16;
    if is_win(vk) {
        if !st.win_held {
            st.win_held = true;
            st.win_combo = false;
            st.mask_win_up = false;
        }
        return false;
    }
    if is_modifier(vk) {
        return false;
    }
    if st.win_held {
        st.win_combo = true;
    }

    // The Alt flag is not set when Ctrl is also held, so check key state too.
    let alt = (k.flags & LLKHF_ALTDOWN) != 0 || key_down(VK_MENU);
    let ctrl = key_down(VK_CONTROL);
    let shift = key_down(VK_SHIFT);

    // Touchpad swipe shortcut: Win+Ctrl+Alt+Left/Right. Ours alone, works on one screen.
    if (vk == VK_LEFT || vk == VK_RIGHT)
        && st.win_held
        && ctrl
        && alt
        && GESTURE_ENABLED.load(Ordering::Relaxed)
        && !foreground_elevated(st)
    {
        st.mask_win_up = true;
        st.mask_alt_up = true;
        fire(AppEvent::Gesture(if vk == VK_RIGHT { 1 } else { -1 }));
        return swallow(st, vk);
    }

    if SWITCHING.load(Ordering::SeqCst) {
        match vk {
            VK_TAB => {
                fire(AppEvent::SwitchStep(if shift { -1 } else { 1 }));
                return swallow(st, vk);
            }
            VK_ESCAPE => {
                SWITCHING.store(false, Ordering::SeqCst);
                fire(AppEvent::SwitchCancel);
                return swallow(st, vk);
            }
            VK_RETURN => {
                SWITCHING.store(false, Ordering::SeqCst);
                fire(AppEvent::SwitchCommit);
                return swallow(st, vk);
            }
            VK_LEFT | VK_UP => {
                fire(AppEvent::SwitchStep(-1));
                return swallow(st, vk);
            }
            VK_RIGHT | VK_DOWN => {
                fire(AppEvent::SwitchStep(1));
                return swallow(st, vk);
            }
            _ => return swallow(st, vk), // other keys do nothing while it is open
        }
    }

    if vk == VK_TAB && alt && !ctrl && !st.win_held {
        let reason = if !ALT_TAB_ENABLED.load(Ordering::Relaxed) {
            Some("turned off in the tray menu")
        } else if !monitor::multi() {
            Some("only one screen")
        } else if windhawk::alt_tab_mod_on() {
            Some("Windhawk Alt+Tab per monitor mod is on")
        } else if foreground_elevated(st) {
            Some("foreground window is elevated (administrator)")
        } else {
            None
        };
        if let Some(why) = reason {
            let fg = window::foreground_window();
            let pid = window::window_pid(fg);
            let name = process::process_path(pid)
                .map(|p| process::image_file_name_lower(&p))
                .unwrap_or_default();
            crate::logging::write(&format!(
                "Alt+Tab: handed to Windows ({why}; fg={name} pid={pid})"
            ));
        } else {
            SWITCHING.store(true, Ordering::SeqCst);
            st.mask_alt_up = true;
            fire(AppEvent::SwitchBegin(shift));
            return swallow(st, vk);
        }
    }
    false
}

fn on_up(k: &KBDLLHOOKSTRUCT) -> HookOutcome {
    let Ok(mut guard) = HOOK_STATE.lock() else {
        return HookOutcome::pass();
    };
    let Some(st) = guard.as_mut() else {
        return HookOutcome::pass();
    };
    let vk = k.vk_code as u16;
    if st.swallowed.remove(vk) {
        return HookOutcome::swallow(); // its key-down never reached anyone
    }

    if is_win(vk) {
        if !st.win_held {
            return HookOutcome::pass();
        }
        st.win_held = false;
        if st.mask_win_up {
            st.mask_win_up = false;
            return HookOutcome {
                handled: true,
                send_masked: Some(vk),
                after_send_event: None,
            };
        }
        if !st.win_combo
            && START_ENABLED.load(Ordering::Relaxed)
            && monitor::multi()
            && !foreground_elevated(st)
            && cursor_monitor() != primary_monitor()
        {
            if start_or_search_open() {
                // Start is open on this Win tap: dismiss it through the
                // launcher, which also returns focus to the window the user
                // came from. Letting Windows close it natively leaves focus on
                // the taskbar (it stays up with a focus ring on Start).
                return HookOutcome {
                    handled: true,
                    send_masked: Some(vk),
                    after_send_event: Some(AppEvent::CloseStart),
                };
            }
            if crate::start_launcher::find_secondary_taskbar(cursor_monitor()) != 0 {
                // Stop Start opening on the primary screen, then click it on this one.
                return HookOutcome {
                    handled: true,
                    send_masked: Some(vk),
                    after_send_event: Some(AppEvent::WinTapped),
                };
            }
        }
        return HookOutcome::pass();
    }

    if vk == VK_LMENU || vk == VK_RMENU || vk == VK_MENU {
        if key_down(VK_LMENU) && key_down(VK_RMENU) {
            return HookOutcome::pass(); // other Alt still held
        }
        let was_switching = SWITCHING.swap(false, Ordering::SeqCst);
        let masked = st.mask_alt_up;
        st.mask_alt_up = false;
        // SendMaskedUp runs after the lock guard is dropped: no stray menu-bar
        // activation, and Alt is released before the switch.
        return HookOutcome {
            handled: masked,
            send_masked: masked.then_some(vk),
            after_send_event: was_switching.then_some(AppEvent::SwitchCommit),
        };
    }
    HookOutcome::pass()
}

/// Short-lived cache of the foreground process classification: the hook
/// thread calls this on Win releases, and opening a process + querying its
/// image name on every press is avoidable work in the hook callback.
struct StartHostCache {
    pid: u32,
    is_host: bool,
    at_ms: u32,
}

static START_HOST_CACHE: Mutex<Option<StartHostCache>> = Mutex::new(None);
const START_HOST_CACHE_TTL_MS: u32 = 1000;

/// True while Start (or the search pane) is open and in front.
fn start_or_search_open() -> bool {
    let fg = window::foreground_window();
    if fg == 0 {
        return false;
    }
    let pid = window::window_pid(fg);
    let now = tick_ms();
    if let Ok(guard) = START_HOST_CACHE.lock() {
        if let Some(c) = guard.as_ref() {
            if c.pid == pid && now.wrapping_sub(c.at_ms) <= START_HOST_CACHE_TTL_MS {
                return c.is_host;
            }
        }
    }
    let path = process::process_path(pid).unwrap_or_default();
    let name = process::image_file_name_lower(&path);
    let is_host = matches!(
        name.as_str(),
        "startmenuexperiencehost.exe"
            | "searchhost.exe"
            | "searchapp.exe"
            | "shellexperiencehost.exe"
    );
    if let Ok(mut guard) = START_HOST_CACHE.lock() {
        *guard = Some(StartHostCache {
            pid,
            is_host,
            at_ms: now,
        });
    }
    is_host
}

/// Windows blocks injected input into elevated apps, so step aside for them.
fn foreground_elevated(st: &mut HookState) -> bool {
    let fg = window::foreground_window();
    if fg == 0 {
        return false;
    }
    let pid = window::window_pid(fg);
    if pid == 0 {
        return false;
    }
    let now = tick_ms();
    st.elevated.expire(now);
    if let Some(v) = st.elevated.get(pid) {
        return v;
    }
    let elevated = process::is_process_elevated(pid);
    st.elevated.insert(pid, elevated);
    elevated
}
