//! The WebView2 page: building it, bringing it back when its process dies, and keeping quiet while nobody can see it.
use super::Msg;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tao::event_loop::EventLoopProxy;
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler, ProcessFailedEventHandler, TrySuspendCompletedHandler};
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{E_POINTER, E_UNEXPECTED};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyWindow, FindWindowExW, GetForegroundWindow};
use wry::{NewWindowResponse, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

const PAGE: &str = "http://lucid.localhost/";
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate --renderer-process-limit=1 --disk-cache-size=67108864";
/// "File not found": there is no WebView2 on this PC, so trying again is pointless.
const NOT_INSTALLED: i32 = 0x8007_0002_u32 as i32;

/// The page and everything it loads travel inside the exe.
fn asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(match path {
        "/" | "/index.html" => ("text/html; charset=utf-8", include_bytes!("../../ui/index.html")),
        "/style.css" => ("text/css", include_bytes!("../../ui/style.css")),
        "/app.css" => ("text/css", include_bytes!("../../ui/app.css")),
        "/app.js" => ("text/javascript; charset=utf-8", include_bytes!("../../ui/app.js")),
        "/sky.webp" => ("image/webp", include_bytes!("../../ui/sky.webp")),
        "/font1.woff2" => ("font/woff2", include_bytes!("../../ui/font1.woff2")),
        "/font2.woff2" => ("font/woff2", include_bytes!("../../ui/font2.woff2")),
        "/font3.woff2" => ("font/woff2", include_bytes!("../../ui/font3.woff2")),
        _ => return None,
    })
}

/// What wry would create, minus tracking prevention: the page only ever loads its own files and Spotify's covers.
fn environment(data: &PathBuf) -> webview2_com::Result<ICoreWebView2Environment> {
    let (tx, rx) = mpsc::channel();
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        options.set_additional_browser_arguments(BROWSER_ARGS.into());
        options.set_enable_tracking_prevention(false);
        // Crash reports stay on this PC instead of going to Microsoft.
        options.set_is_custom_crash_reporting_enabled(true);
        let mut name = [0u16; 85];
        let n = LCIDToLocaleName(GetUserDefaultUILanguage() as u32, name.as_mut_ptr(), name.len() as i32, 0);
        if n > 1 { options.set_language(String::from_utf16_lossy(&name[..n as usize - 1])); }
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(data.as_path()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |code, made| {
                let made = code.and_then(|_| made.ok_or_else(|| E_POINTER.into()));
                tx.send(made).map_err(|_| E_UNEXPECTED.into())
            })),
        )?;
    }
    Ok(webview2_com::wait_with_pump(rx)??)
}

pub(super) struct Page {
    pub(super) view: Option<WebView>,
    /// The page has said it is listening.
    pub(super) ready: bool,
    pub(super) hidden: bool,
    asleep: bool,
    /// Replies that arrived while the page could not take them.
    waiting: Vec<Value>,
    /// When to build a new page after the old one died.
    pub(super) rebuild_at: Option<Instant>,
    /// Which page a failure report is about, so a late one cannot kill its successor.
    number: u32,
    deaths: Vec<Instant>,
    stuck: Option<Instant>,
    data: PathBuf,
    query: &'static str,
    proxy: EventLoopProxy<Msg>,
}

impl Page {
    /// The first page. A browser left over from the last run can hold the profile for a moment, so this is patient.
    pub(super) fn open(window: &Window, data: PathBuf, query: &'static str, proxy: EventLoopProxy<Msg>) -> Result<Page, String> {
        let mut page = Page { view: None, ready: false, hidden: false, asleep: false, waiting: Vec::new(), rebuild_at: None, number: 0, deaths: Vec::new(), stuck: None, data, query, proxy };
        let until = Instant::now() + Duration::from_secs(8);
        loop {
            match page.build(window, true) {
                Ok(()) => return Ok(page),
                Err((e, again)) if !again || Instant::now() > until => return Err(e),
                Err(_) => std::thread::sleep(Duration::from_millis(300)),
            }
        }
    }

    /// The error comes with whether trying again could help.
    fn build(&mut self, window: &Window, focus: bool) -> Result<(), (String, bool)> {
        let environment = environment(&self.data).map_err(|e| {
            let gone = matches!(&e, webview2_com::Error::WindowsError(w) if w.code().0 == NOT_INSTALLED);
            (e.to_string(), !gone)
        })?;
        let ipc = self.proxy.clone();
        let made = WebViewBuilder::new()
            .with_environment(environment)
            .with_custom_protocol("lucid".into(), |_, request| {
                let (status, kind, body) = match asset(request.uri().path()) { Some((k, b)) => (200, k, b), None => (404, "text/plain", &b""[..]) };
                wry::http::Response::builder().status(status).header("Content-Type", kind).body(Cow::Borrowed(body)).unwrap()
            })
            .with_url(format!("lucid://localhost/index.html{}", self.query))
            .with_ipc_handler(move |r| if r.uri().to_string().starts_with(PAGE) { let _ = ipc.send_event(Msg::Ipc(r.into_body())); })
            .with_navigation_handler(|url| url.starts_with(PAGE) || url.starts_with("lucid://localhost/"))
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_background_color((11, 13, 33, 255))
            .with_focused(focus)
            .with_devtools(false)
            .with_hotkeys_zoom(false)
            .with_default_context_menus(false)
            .with_browser_accelerator_keys(false)
            .build(window);
        let view = made.map_err(|e| {
            // wry leaves its empty child window behind when it fails, and it would cover the next one.
            let class = super::wide("WRY_WEBVIEW");
            unsafe {
                loop {
                    let child = FindWindowExW(window.hwnd() as HWND, std::ptr::null_mut(), class.as_ptr(), std::ptr::null());
                    if child.is_null() || DestroyWindow(child) == 0 { break; }
                }
            }
            (e.to_string(), true)
        })?;
        self.number += 1;
        let (number, proxy) = (self.number, self.proxy.clone());
        let failed = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            if let Some(a) = args { unsafe { a.ProcessFailedKind(&mut kind)?; } }
            let _ = proxy.send_event(Msg::Failed(number, kind.0));
            Ok(())
        }));
        let mut token = 0;
        unsafe { let _ = view.webview().add_ProcessFailed(&failed, &mut token); }
        if self.hidden { let _ = view.set_visible(false); }
        self.view = Some(view);
        Ok(())
    }

    /// A WebView2 process died or hung. The helpers restart by themselves; the browser and the page do not.
    pub(super) fn failed(&mut self, number: u32, kind: i32) {
        if number != self.number || self.view.is_none() { return; }
        let now = Instant::now();
        match COREWEBVIEW2_PROCESS_FAILED_KIND(kind) {
            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {}
            // Reported again every few seconds for as long as it hangs; one report can be just a busy moment.
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                if !self.stuck.replace(now).is_some_and(|t| now - t < Duration::from_secs(30)) { return; }
            }
            _ => return,
        }
        self.stuck = None;
        self.view = None;
        self.ready = false;
        self.asleep = false;
        self.waiting.clear();
        self.retry(now);
    }

    /// At once the first time, then slower and slower if it keeps dying.
    fn retry(&mut self, now: Instant) {
        self.deaths.retain(|t| now - *t < Duration::from_secs(120));
        let wait = match self.deaths.len() { 0 => 0, n => 1 << n.min(5) };
        self.deaths.push(now);
        self.rebuild_at = Some(now + Duration::from_secs(wait));
    }

    pub(super) fn rebuild_if_due(&mut self, window: &Window) {
        let now = Instant::now();
        if !self.rebuild_at.is_some_and(|t| now >= t) { return; }
        self.rebuild_at = None;
        let focus = unsafe { GetForegroundWindow() } == window.hwnd() as HWND;
        if self.build(window, focus).is_err() { self.retry(now); }
    }

    pub(super) fn live(&self) -> bool { self.ready && !self.hidden }

    fn send(&self, all: &[Value]) {
        if let Some(view) = &self.view { let _ = view.evaluate_script(&format!("window.lucid&&{}.forEach(m=>window.lucid(m))", json!(all))); }
    }

    /// State the page can do without while it is hidden: it gets all of it again when it comes back.
    pub(super) fn tell(&self, v: Value) { if self.live() { self.send(&[v]); } }

    /// A reply, which waits for the page if it has to.
    pub(super) fn reply(&mut self, mut v: Value) {
        if self.live() { return self.send(&[v]); }
        // A long list arrives in pieces; waiting, they join up so the page draws it once.
        if let Some(last) = self.waiting.last_mut() {
            if v["type"] == "tracks" && last["type"] == "tracks" && v["key"] == last["key"] && v["first"] != true {
                if let (Some(have), Some(more)) = (last["songs"].as_array_mut(), v["songs"].as_array_mut()) { have.append(more); }
                last["done"] = v["done"].take();
                last["error"] = v["error"].take();
                return;
            }
        }
        self.waiting.push(v);
    }

    /// Everything the page missed, the state first because the replies refer to it.
    pub(super) fn catch_up(&mut self, state: [Value; 2]) {
        let mut all = Vec::from(state);
        all.append(&mut self.waiting);
        self.send(&all);
    }

    pub(super) fn hide(&mut self) {
        self.hidden = true;
        if let Some(view) = &self.view { let _ = view.set_visible(false); }
    }

    /// Stops the hidden page altogether, but never before it has loaded.
    pub(super) fn sleep(&mut self) {
        if self.asleep || !self.hidden || !self.ready { return; }
        let Some(Ok(core)) = self.view.as_ref().map(|v| v.webview().cast::<ICoreWebView2_3>()) else { return };
        let done = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
        self.asleep = unsafe { core.TrySuspend(&done) }.is_ok();
    }

    /// The page is brought up to date before it is shown, so its first picture is already right.
    pub(super) fn show(&mut self, state: [Value; 2], focus: bool) {
        self.hidden = false;
        if std::mem::take(&mut self.asleep) {
            if let Some(Ok(core)) = self.view.as_ref().map(|v| v.webview().cast::<ICoreWebView2_3>()) { unsafe { let _ = core.Resume(); } }
        }
        if self.ready { self.catch_up(state); }
        if let Some(view) = &self.view {
            let _ = view.set_visible(true);
            // A hidden page cannot take the keyboard, so it missed the window's own hand-over.
            if focus { let _ = view.focus(); }
        }
    }
}
