#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod jobs;
#[cfg(windows)]
mod update;
#[cfg(windows)]
mod web;
fn main() {
    #[cfg(windows)]
    {
        if update::start() { return; }
        // Only comes back when it did not get to open its window.
        app::run();
        update::no_window();
    }
}
