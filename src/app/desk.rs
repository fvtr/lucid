//! Where the window sits: one lucid at a time, its remembered place, and whether something full-screen covers it.
use super::{wide, Msg};
use lucid::folder;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event_loop::EventLoopProxy;
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WAIT_ABANDONED, WAIT_OBJECT_0, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Goes back to lucid's first name: an older copy that is still open has to be found too.
pub(super) const CLASS: &str = "NeedleWindow";

// ---- One lucid at a time ----

/// The lucid on screen. One that is still starting or already closing is not visible, and `--shot` has its own class.
unsafe fn open_already() -> Option<HWND> {
    let (class, mut at) = (wide(CLASS), std::ptr::null_mut());
    loop {
        at = FindWindowExW(std::ptr::null_mut(), at, class.as_ptr(), std::ptr::null());
        if at.is_null() { return None; }
        if IsWindowVisible(at) != 0 { return Some(at); }
    }
}

/// True if this process is the one to open a window. Otherwise the open lucid has been brought forward.
pub(super) fn only_one() -> bool {
    unsafe {
        // Never closed: Windows lets go of it when this process ends, however it ends.
        let mutex = CreateMutexW(std::ptr::null(), 0, wide("Local\\lucid.window").as_ptr());
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(open) = open_already() {
                // Restoring a maximised window would shrink it.
                if IsIconic(open) != 0 { ShowWindow(open, SW_RESTORE); }
                SetForegroundWindow(open);
                return false;
            }
            if mutex.is_null() { return true; }
            // Held by a lucid that is starting or closing: its window shows up, or the mutex comes free.
            if matches!(WaitForSingleObject(mutex, 100), WAIT_OBJECT_0 | WAIT_ABANDONED) { return true; }
            if Instant::now() > until { return false; }
        }
    }
}

// ---- The remembered place ----

fn path() -> PathBuf { folder("APPDATA").join("window.txt") }

/// The window as it is when not maximised, and the corner of the monitor it was on.
#[derive(Clone, Copy)]
struct Place { x: i32, y: i32, w: u32, h: u32, monitor: (i32, i32), max: bool }

static PLACE: Mutex<Option<Place>> = Mutex::new(None);

/// Puts the hidden window back where it was. Maximised, it only opens that way once it is shown.
pub(super) fn put_back(window: &Window) {
    let text = std::fs::read_to_string(path()).unwrap_or_default();
    let place: Vec<i32> = text.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    if let [x, y, w, h] = place[..] {
        // Only if that spot is still on a monitor.
        let on_screen = window.available_monitors().any(|m| {
            let (p, s) = (m.position(), m.size());
            (p.x..p.x + s.width as i32).contains(&(x + w / 2)) && (p.y..p.y + s.height as i32).contains(&(y + 10))
        });
        if on_screen {
            // The place first: moving to a monitor with another scale resizes the window.
            window.set_outer_position(PhysicalPosition::new(x, y));
            window.set_inner_size(PhysicalSize::new(w.max(600) as u32, h.max(400) as u32));
            remember(window);
            if let Some(p) = PLACE.lock().unwrap().as_mut() { p.max = text.split_whitespace().any(|w| w == "max"); }
            return;
        }
    }
    if let Some(m) = window.primary_monitor() {
        let (p, s, mine) = (m.position(), m.size(), window.outer_size());
        window.set_outer_position(PhysicalPosition::new(p.x + (s.width as i32 - mine.width as i32).max(0) / 2, p.y + (s.height as i32 - mine.height as i32).max(0) / 2));
    }
    remember(window);
}

/// Shows the window for the first time.
pub(super) fn appear(window: &Window) {
    let place = *PLACE.lock().unwrap();
    // Straight from hidden to maximised. tao would mark the hidden window as maximised first, and Windows
    // may then see nothing left to do.
    if place.is_some_and(|p| p.max) { unsafe { ShowWindow(window.hwnd() as HWND, SW_MAXIMIZE); } }
    window.set_visible(true);
    // Windows may only apply another monitor's scale when the window appears, so the size is checked now.
    if let Some(p) = place.filter(|p| !p.max) {
        if window.inner_size() != PhysicalSize::new(p.w, p.h) { window.set_inner_size(PhysicalSize::new(p.w, p.h)); }
    }
}

/// Called whenever the window moves or changes size.
pub(super) fn remember(window: &Window) {
    let hwnd = window.hwnd() as HWND;
    if unsafe { IsIconic(hwnd) } != 0 { return; }
    let max = unsafe { IsZoomed(hwnd) } != 0;
    let (Ok(at), size) = (window.outer_position(), window.inner_size()) else { return };
    let monitor = window.current_monitor().map_or((0, 0), |m| (m.position().x, m.position().y));
    let mut place = PLACE.lock().unwrap();
    match place.as_mut() {
        Some(p) if max => {
            // Sent to another monitor while maximised: its normal place goes along.
            p.x += monitor.0 - p.monitor.0;
            p.y += monitor.1 - p.monitor.1;
            p.monitor = monitor;
            p.max = true;
        }
        _ if size.width == 0 || size.height == 0 => {}
        _ => *place = Some(Place { x: at.x, y: at.y, w: size.width, h: size.height, monitor, max }),
    }
}

pub(super) fn save() {
    let Some(p) = *PLACE.lock().unwrap() else { return };
    let path = path();
    if let Some(dir) = path.parent() { let _ = std::fs::create_dir_all(dir); }
    let _ = std::fs::write(path, format!("{} {} {} {}{}", p.x, p.y, p.w, p.h, if p.max { " max" } else { "" }));
}

/// Windows shutting down ends the program right after this message, without closing the window first.
unsafe extern "system" fn shutdown(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if message == WM_ENDSESSION && w != 0 { save(); }
    DefSubclassProc(hwnd, message, w, l)
}

// ---- Full-screen apps on top ----

static WATCHER: OnceLock<EventLoopProxy<Msg>> = OnceLock::new();

unsafe extern "system" fn foreground(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    if let Some(p) = WATCHER.get() { let _ = p.send_event(Msg::Foreground); }
}

/// Reports every change of the active window, and saves the place if Windows shuts down.
pub(super) fn watch(window: &Window, proxy: EventLoopProxy<Msg>) {
    let _ = WATCHER.set(proxy);
    unsafe {
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, std::ptr::null_mut(), Some(foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
        SetWindowSubclass(window.hwnd() as HWND, Some(shutdown), 1, 0);
    }
}

pub(super) fn is_foreground(window: &Window) -> bool { unsafe { GetForegroundWindow() == window.hwnd() as HWND } }

/// Whether the active window is a full-screen app that hides all of lucid. When in doubt, no.
fn covers(mine: HWND) -> bool {
    unsafe {
        let top = GetForegroundWindow();
        if top.is_null() || top == mine || IsIconic(mine) != 0 { return false; }
        // An ordinary window has a caption or is maximised; a layered one may be see-through.
        let style = GetWindowLongW(top, GWL_STYLE) as u32;
        if IsZoomed(top) != 0 || style & WS_CAPTION == WS_CAPTION || GetWindowLongW(top, GWL_EXSTYLE) as u32 & WS_EX_LAYERED != 0 { return false; }
        // Windows' own screen-sized surfaces: the desktop, Alt+Tab, Start, snipping.
        let mut name = [0u16; 64];
        let n = GetClassNameW(top, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
        if matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "MultitaskingViewFrame" | "XamlExplorerHostIslandWindow" | "ForegroundStaging" | "Windows.UI.Core.CoreWindow") { return false; }
        let monitor = MonitorFromWindow(mine, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let mut over: RECT = std::mem::zeroed();
        if GetMonitorInfoW(monitor, &mut info) == 0 || GetWindowRect(top, &mut over) == 0 { return false; }
        let inside = |a: &RECT, b: &RECT| a.left >= b.left && a.top >= b.top && a.right <= b.right && a.bottom <= b.bottom;
        if !inside(&info.rcMonitor, &over) { return false; }
        // Part of lucid may reach onto the next monitor. Maximised, it only seems to.
        if IsZoomed(mine) == 0 {
            let (mut client, mut at): (RECT, POINT) = (std::mem::zeroed(), std::mem::zeroed());
            if GetClientRect(mine, &mut client) == 0 || ClientToScreen(mine, &mut at) == 0 { return false; }
            if !inside(&RECT { left: at.x, top: at.y, right: at.x + client.right, bottom: at.y + client.bottom }, &over) { return false; }
        }
        // It has to be above lucid, not merely active.
        let mut above = mine;
        for _ in 0..2000 {
            above = GetWindow(above, GW_HWNDPREV);
            if above.is_null() { return false; }
            if above == top { return true; }
        }
        false
    }
}

/// Decides when the page may stop drawing: a second after it was covered, and back at once.
pub(super) struct Cover { pub(super) covered: bool, pub(super) next: Option<Instant>, since: Option<Instant>, changed: Instant }

impl Cover {
    pub(super) fn new() -> Cover { Cover { covered: false, next: None, since: None, changed: Instant::now() } }

    pub(super) fn foreground_changed(&mut self, window: &Window) { self.changed = Instant::now(); self.look(window); }

    pub(super) fn look(&mut self, window: &Window) {
        let now = Instant::now();
        let s = Duration::from_secs;
        if covers(window.hwnd() as HWND) {
            let since = *self.since.get_or_insert(now);
            self.covered = now - since >= s(1);
            // Leaving full screen without switching apps sends no message, so a covered lucid keeps an eye on it.
            self.next = Some(if self.covered { now + Duration::from_millis(300) } else { since + s(1) });
        } else {
            (self.covered, self.since) = (false, None);
            // Games and videos often go full-screen a little after they come forward.
            let quiet = is_foreground(window) || window.is_minimized();
            self.next = [1, 4, 15].map(|n| self.changed + s(n)).into_iter().find(|t| *t > now && !quiet);
        }
    }

    pub(super) fn look_if_due(&mut self, window: &Window) {
        if self.next.is_some_and(|t| Instant::now() >= t) { self.look(window); }
    }
}
