//! Windows' own media controls: the keys go to whichever app played last, and the song shows in the volume flyout.
use super::Msg;
use lucid::Player;
use tao::event_loop::EventLoopProxy;
use windows::core::{factory, Result, HSTRING};
use windows::Foundation::TypedEventHandler;
use windows::Media::{MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls, SystemMediaTransportControlsButton as Button, SystemMediaTransportControlsButtonPressedEventArgs};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;

pub(super) struct Media {
    controls: SystemMediaTransportControls,
    song: (String, String),
    status: MediaPlaybackStatus,
}

impl Media {
    pub(super) fn new(window: isize, proxy: EventLoopProxy<Msg>) -> Result<Media> {
        let interop: ISystemMediaTransportControlsInterop = factory::<SystemMediaTransportControls, _>()?;
        let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(HWND(window as _))? };
        controls.ButtonPressed(&TypedEventHandler::<SystemMediaTransportControls, SystemMediaTransportControlsButtonPressedEventArgs>::new(move |_, args| {
            let command = match args.ok()?.Button()? {
                Button::Play => "play",
                Button::Pause => "pause",
                Button::Next => "skip_next",
                Button::Previous => "skip_prev",
                _ => return Ok(()),
            };
            let _ = proxy.send_event(Msg::Media(command));
            Ok(())
        }))?;
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsNextEnabled(true)?;
        controls.SetIsPreviousEnabled(true)?;
        controls.SetPlaybackStatus(MediaPlaybackStatus::Stopped)?;
        controls.SetIsEnabled(true)?;
        Ok(Media { controls, song: Default::default(), status: MediaPlaybackStatus::Stopped })
    }

    /// Windows is told only about real changes; the engine reports far more often.
    pub(super) fn show(&mut self, p: &Player) {
        let status = if p.playing { MediaPlaybackStatus::Playing } else if p.track.name.is_empty() { MediaPlaybackStatus::Stopped } else { MediaPlaybackStatus::Paused };
        if self.song.0 != p.track.name || self.song.1 != p.track.artists {
            self.song = (p.track.name.clone(), p.track.artists.clone());
            let _ = self.name();
        }
        if self.status != status && self.controls.SetPlaybackStatus(status).is_ok() { self.status = status; }
    }

    fn name(&self) -> Result<()> {
        let shown = self.controls.DisplayUpdater()?;
        if self.song.0.is_empty() {
            shown.ClearAll()?;
        } else {
            shown.SetType(MediaPlaybackType::Music)?;
            let music = shown.MusicProperties()?;
            music.SetTitle(&HSTRING::from(&self.song.0))?;
            music.SetArtist(&HSTRING::from(&self.song.1))?;
        }
        shown.Update()
    }
}
