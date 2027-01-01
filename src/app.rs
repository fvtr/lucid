//! A frameless window with the interface in WebView2, between the engine, the Web API and the page.
mod desk;
mod media;
mod page;
use crate::engine::{self, Shared};
use crate::jobs::{Jobs, SIGNING_IN};
use crate::web::Web;
use media::Media;
use lucid::*;
use page::Page;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{EventLoopBuilderExtWindows, IconExtWindows, WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, ResizeDirection, Window, WindowBuilder};
use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use wry::{WebView, WebViewExtWindows};

pub(crate) fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

pub(crate) enum Msg {
    Ipc(String),
    Page(Value),
    Engine,
    /// A media key or button: an engine command, or "toggle".
    Media(&'static str),
    Updated,
    /// Which page lost a process, and which kind of process it was.
    Failed(u32, i32),
    /// Another window became the active one.
    Foreground,
}

/// The only things the page may tell the engine.
fn allowed(c: &Value) -> bool {
    matches!(c["command"].as_str(), Some("play" | "pause" | "skip_next" | "skip_prev" | "seek" | "set_volume" | "set_shuffle" | "set_repeat_context" | "set_repeat_track" | "add_to_queue"))
}

fn player_message(shared: &Mutex<Shared>) -> Value {
    let (p, trouble, starting, no_key) = { let g = shared.lock().unwrap(); (g.player.clone(), g.trouble.clone(), g.starting, g.no_key) };
    let track = |t: &Track| json!({"uri":t.uri,"name":t.name,"artists":t.artists,"album":t.album,"cover":t.cover,"duration_ms":t.duration_ms});
    json!({"type":"player","trouble":trouble,"starting":starting,"no_key":no_key,"player":{
        "logged_in":p.logged_in,"playing":p.playing,"track":track(&p.track),"position_ms":p.position(now_ms()),
        "volume":p.volume,"shuffle":p.shuffle,"repeat":p.repeat,"queue":p.queue.iter().map(track).collect::<Vec<_>>() }})
}

fn open_window(event_loop: &EventLoop<Msg>, shot: bool) -> Window {
    let window = WindowBuilder::new()
        .with_title("lucid")
        .with_window_classname(if shot { "LucidShot" } else { desk::CLASS })
        .with_decorations(false)
        .with_undecorated_shadow(true)
        // The page's own colour, for the moments it is not there.
        .with_background_color((11, 13, 33, 255))
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(760.0, 520.0))
        .with_visible(false)
        .build(event_loop)
        .expect("a window");
    // The same picture as the exe's, sized for the title bar and the taskbar.
    let icon = |n: u32| Icon::from_resource(1, Some(PhysicalSize::new(n, n))).ok();
    window.set_window_icon(icon((16.0 * window.scale_factor()) as u32));
    window.set_taskbar_icon(icon((32.0 * window.scale_factor()) as u32));
    if !shot { desk::put_back(&window); }
    window
}

/// The new build sits at our own name; the running one was moved aside. It waits for us to finish closing.
fn start_new_build(window: &Window) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let mut next = std::process::Command::new(exe.with_extension("exe"));
    next.args(["--after", &std::process::id().to_string()]);
    if window.is_minimized() { next.arg("--min"); }
    next.spawn().is_ok()
}

/// `--shot file.png`: the page with a made-up song, rendered off screen and saved, for checking the design.
fn capture(webview: &WebView, path: &str, done: EventLoopProxy<Msg>) -> windows::core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
    use windows::core::HSTRING;
    use windows::Win32::System::Com::{STGM_CREATE, STGM_WRITE};
    use windows::Win32::UI::Shell::SHCreateStreamOnFileEx;
    unsafe {
        let stream = SHCreateStreamOnFileEx(&HSTRING::from(path), (STGM_CREATE | STGM_WRITE).0, 0x80, true, None)?;
        let finished = webview2_com::CapturePreviewCompletedHandler::create(Box::new(move |_| {
            let _ = done.send_event(Msg::Ipc(r#"{"do":"captured"}"#.into()));
            Ok(())
        }));
        webview.webview().CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &finished)
    }
}

fn probe() -> String {
    let Some(web) = Web::load() else { return "no saved sign-in".into() };
    let mut out = format!("outdated: {:?}\nprofile: {:?}\n", web.outdated(), web.me().map(|m| !m["id"].is_null()));
    let first = |kind: &str, uri: &str| {
        let mut n = 0;
        let r = web.tracks(kind, uri, &mut |s| { n = s.len(); false });
        format!("{n} songs, {r:?}")
    };
    out += &format!("liked: {}\n", first("Liked", ""));
    match web.library() {
        Ok(l) => for (list, kind) in [("playlists", "Playlist"), ("albums", "Album"), ("artists", "Artist")] {
            let all = l[list].as_array().cloned().unwrap_or_default();
            out += &format!("{list}: {}", all.len());
            // Followed playlists are refused, so try a few until one of the user's own answers.
            for g in all.iter().take(4) {
                let got = first(kind, g["uri"].as_str().unwrap_or_default());
                out += &format!(" | {got}");
                if got.ends_with("Ok(())") { break; }
            }
            out += "\n";
        },
        Err(e) => out += &format!("library: {e}\n"),
    }
    out + &format!("search: {:?}\n", web.search("swim").map(|s| s.len()))
}

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    if args.first().is_some_and(|a| a == "--update-now") {
        let result = crate::update::apply();
        if let Some(p) = args.get(1) { let _ = std::fs::write(p, format!("{result:?}")); }
        return;
    }
    // `--probe file`: asks Spotify for the library with the saved sign-in and writes only how much came back.
    if let Some(path) = after("--probe") {
        let _ = std::fs::write(path, probe());
        return;
    }
    let shot = after("--shot").cloned();
    unsafe {
        // Started by the build it replaces: let that one finish closing first.
        if let Some(pid) = after("--after").and_then(|p| p.parse().ok()) {
            let old = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !old.is_null() { WaitForSingleObject(old, 15_000); windows_sys::Win32::Foundation::CloseHandle(old); }
        }
    }
    if shot.is_none() && !desk::only_one() { return; }

    let mut builder = EventLoopBuilder::<Msg>::with_user_event();
    let hotkeys: Arc<Mutex<Option<EventLoopProxy<Msg>>>> = Arc::default();
    let hook = hotkeys.clone();
    builder.with_msg_hook(move |m| {
        let m = unsafe { &*(m as *const MSG) };
        if m.message == WM_HOTKEY {
            if let Some(p) = hook.lock().unwrap().as_ref() { let _ = p.send_event(Msg::Media(match m.wParam { 1 => "toggle", 2 => "skip_next", _ => "skip_prev" })); }
        }
        false
    });
    let event_loop = builder.build();
    let proxy = event_loop.create_proxy();
    *hotkeys.lock().unwrap() = Some(proxy.clone());

    // The engine takes a few seconds to come up, so it starts before the page.
    let (engine, commands) = channel();
    let shared: Arc<Mutex<Shared>> = Arc::default();
    if shot.is_none() {
        let (s, p) = (shared.clone(), proxy.clone());
        std::thread::spawn(move || engine::run(s, commands, move || { let _ = p.send_event(Msg::Engine); }));
    }

    let window = open_window(&event_loop, shot.is_some());
    let data = if shot.is_some() { std::env::temp_dir().join("lucid-shot") } else { folder("LOCALAPPDATA").join("webview") };
    let mut page = match Page::open(&window, data, if shot.is_some() { "?demo" } else { "" }, proxy.clone()) {
        Ok(p) => p,
        Err(e) => unsafe {
            if let Some(path) = shot { let _ = std::fs::write(path + ".error.txt", e); }
            else { MessageBoxW(std::ptr::null_mut(), wide(&format!("lucid needs Microsoft Edge WebView2.\n\n{e}")).as_ptr(), wide("lucid").as_ptr(), MB_ICONERROR); }
            return;
        },
    };
    let jobs = Jobs { web: Arc::new(Mutex::new(if shot.is_none() { Web::load().map(Arc::new) } else { None })), proxy: proxy.clone(), engine, latest: Arc::default() };

    let mut media = None;
    if shot.is_some() {
        window.set_outer_position(PhysicalPosition::new(-32000, -32000));
        window.set_visible(true);
    } else {
        desk::appear(&window);
        if args.iter().any(|a| a == "--min") { window.set_minimized(true); }
        desk::watch(&window, proxy.clone());
        media = Media::new(window.hwnd(), proxy.clone()).ok();
        if media.is_none() {
            // Taking the keys from every other app is only for when Windows' media controls are missing.
            let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
            for (id, key) in [(1, VK_MEDIA_PLAY_PAUSE), (2, VK_MEDIA_NEXT_TRACK), (3, VK_MEDIA_PREV_TRACK)] {
                unsafe { RegisterHotKey(hwnd, id, MOD_NOREPEAT, key as u32); }
            }
        }
        let p = proxy.clone();
        std::thread::spawn(move || {
            // Out of the way of the start.
            std::thread::sleep(Duration::from_secs(10));
            loop {
                if let Ok(true) = crate::update::apply() { let _ = p.send_event(Msg::Updated); return; }
                std::thread::sleep(Duration::from_secs(4 * 3600));
            }
        });
    }

    let started = Instant::now();
    let (mut quiet_since, mut played, mut playing) = (Instant::now(), false, false);
    // Set while a new build waits for a good moment: when to look again.
    let mut update_at: Option<Instant> = None;
    let (mut focused, mut maximised, mut minimised) = (true, window.is_maximized(), window.is_minimized());
    let mut cover = desk::Cover::new();
    let mut next_key = DoublePress::default();
    let mut shot_at: Option<Instant> = None;
    let (shot_path, mut capturing) = (shot, false);
    let is_shot = shot_path.is_some();

    event_loop.run(move |event, _, flow| {
        let state = |focused: bool, maximised: bool| json!({"type":"window","focused":focused,"maximised":maximised});
        let mut leave = false;
        match event {
            Event::UserEvent(Msg::Ipc(text)) => {
                let v = serde_json::from_str::<Value>(&text).unwrap_or_default();
                if v["do"] != "ready" { quiet_since = Instant::now(); }
                match v["do"].as_str().unwrap_or_default() {
                    "" => {}
                    "ready" => {
                        page.ready = true;
                        crate::update::healthy();
                        if is_shot { shot_at = Some(Instant::now() + Duration::from_secs(4)); }
                        else {
                            if page.live() { page.catch_up([state(desk::is_foreground(&window), maximised), player_message(&shared)]); }
                            jobs.run(json!({"do":"library"}));
                        }
                    }
                    "captured" => leave = true,
                    "window" => match v["act"].as_str().unwrap_or_default() {
                        "min" => window.set_minimized(true),
                        "max" => window.set_maximized(!window.is_maximized()),
                        "drag" => { let _ = window.drag_window(); }
                        "resize" => {
                            use ResizeDirection::*;
                            let d = match v["edge"].as_str().unwrap_or_default() { "n" => North, "s" => South, "e" => East, "w" => West, "ne" => NorthEast, "nw" => NorthWest, "se" => SouthEast, _ => SouthWest };
                            let _ = window.drag_resize_window(d);
                        }
                        "close" => leave = true,
                        _ => {}
                    },
                    "engine" => if allowed(&v["command"]) {
                        let c = v["command"].clone();
                        if c["command"] == "play" { jobs.engine(json!({"command":"activate"})); }
                        jobs.engine(c);
                    },
                    _ => jobs.run(v),
                }
            }
            Event::UserEvent(Msg::Page(v)) => page.reply(v),
            Event::UserEvent(Msg::Engine) => {
                let was = playing;
                {
                    let shared = shared.lock().unwrap();
                    playing = shared.player.playing;
                    if let Some(m) = &mut media { m.show(&shared.player); }
                }
                played |= playing;
                // Between songs the engine says nothing, so the quiet starts when the music stops.
                if playing || was { quiet_since = Instant::now(); }
                if page.live() { page.tell(player_message(&shared)); }
            }
            // A single "next" does nothing: a skip takes two presses.
            Event::UserEvent(Msg::Media(command)) if command != "skip_next" || next_key.press(Instant::now()) => {
                let command = match command { "toggle" => if playing { "pause" } else { "play" }, c => c };
                // Becoming the active device first, so the key works even after the phone took over.
                if command == "play" { jobs.engine(json!({"command":"activate"})); }
                jobs.engine(json!({ "command": command }));
            }
            Event::UserEvent(Msg::Updated) => update_at = Some(Instant::now()),
            Event::UserEvent(Msg::Failed(number, kind)) => page.failed(number, kind),
            Event::UserEvent(Msg::Foreground) => cover.foreground_changed(&window),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => leave = true,
            Event::WindowEvent { event: WindowEvent::Focused(now), .. } => {
                focused = now;
                cover.look(&window);
                page.tell(state(focused, maximised));
            }
            Event::WindowEvent { event: WindowEvent::Moved(_), .. } if !is_shot => desk::remember(&window),
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } if !is_shot => {
                desk::remember(&window);
                minimised = window.is_minimized();
                cover.look(&window);
                if !minimised && window.is_maximized() != maximised {
                    maximised = !maximised;
                    page.tell(state(focused, maximised));
                }
            }
            Event::LoopDestroyed => { if !is_shot { desk::save(); } return; }
            _ => {}
        }

        page.rebuild_if_due(&window);
        cover.look_if_due(&window);
        // Out of sight, the page stops drawing; minimised, it stops altogether.
        let hidden = minimised || cover.covered;
        if hidden && !page.hidden { page.hide(); }
        if !hidden && page.hidden {
            let active = desk::is_foreground(&window);
            page.show([state(active, maximised), player_message(&shared)], active);
        }
        if minimised { page.sleep(); }

        if !capturing && shot_at.is_some_and(|t| Instant::now() >= t) {
            capturing = true;
            if let (Some(path), Some(view)) = (shot_path.as_deref(), &page.view) {
                if let Err(e) = capture(view, path, proxy.clone()) { let _ = std::fs::write(format!("{path}.error.txt"), e.to_string()); leave = true; }
            }
        }

        if !leave && update_at.is_some_and(|t| Instant::now() >= t) {
            // A new build starts at once if nothing has played yet, or once lucid has been left alone for a while.
            let fresh = !played && started.elapsed() < Duration::from_secs(60);
            let idle = !playing && quiet_since.elapsed() > Duration::from_secs(600) && (minimised || !desk::is_foreground(&window));
            let now = (fresh || idle) && !SIGNING_IN.load(Ordering::SeqCst);
            leave = now && start_new_build(&window);
            // If the new build would not start, this one stays and tries again later.
            update_at = Some(Instant::now() + Duration::from_secs(if now { 600 } else { 15 }));
        }
        if leave {
            window.set_visible(false);
            // Exiting closes the job object, which ends the engine.
            *flow = ControlFlow::Exit;
            return;
        }
        let shot_next = shot_at.filter(|_| !capturing);
        *flow = [page.rebuild_at, cover.next, update_at, shot_next].into_iter().flatten().min().map_or(ControlFlow::Wait, ControlFlow::WaitUntil);
    });
}
