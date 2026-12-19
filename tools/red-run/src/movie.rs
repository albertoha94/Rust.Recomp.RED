//! The game's movie (MPMoviePlayerController): `intro.mp4` in the app bundle,
//! MPEG-4 video with AAC sound, 17 seconds. Decoded here (mpeg4.rs; the sound
//! by symphonia), so it plays the same on every system.
//!
//! uikit.rs's run loop shows each new picture over the whole window (gfx.rs
//! `show_movie`) instead of the game's frames, and posts
//! `MPMoviePlayerPlaybackDidFinishNotification` at the end or when the player
//! skips it (a key that goes on or back, a controller button, a click).
//!
//! `--no-movies` skips them at once (scripted runs: a movie's pictures count
//! as presented frames, so they move every scripted frame number).

use crate::mpeg4::{Decoder, Track};

/// Sound of a movie: interleaved i16, rate, channels.
pub type Sound = (Vec<i16>, u32, u32);

pub struct Movie {
    /// The MPMoviePlayerController.
    pub player: u32,
    pub name: String,
    pub size: (u32, u32),
    /// Length in seconds.
    pub duration: f64,
    /// Host time when it started.
    pub start: f64,
    pub frames_shown: u64,
    data: Vec<u8>,
    track: Track,
    video: Decoder,
    /// The next picture to decode.
    next: usize,
}

/// Reads a movie file: its pictures (decoded as they are due) and its whole
/// sound.
pub fn open(player: u32, name: &str, data: Vec<u8>) -> Result<(Movie, Option<Sound>), String> {
    let track = crate::mpeg4::track(&data)?;
    let video = Decoder::new(&track.header)?;
    let sound = crate::audio::decode(data.clone()).ok();
    let pictures = track.samples.last().map_or(0.0, |s| s.2 + s.3);
    let heard = sound.as_ref().map_or(0.0, |(p, rate, ch)| p.len() as f64 / (*ch).max(1) as f64 / (*rate).max(1) as f64);
    let size = (video.width as u32, video.height as u32);
    Ok((Movie { player, name: name.into(), size, duration: pictures.max(heard), start: 0.0, frames_shown: 0, data, track, video, next: 0 }, sound))
}

impl Movie {
    /// Decodes every picture due at `t` seconds into the movie; whether a new
    /// one came out, as RGB rows top down in `rgb`.
    pub fn advance(&mut self, t: f64, rgb: &mut Vec<u8>) -> Result<bool, String> {
        let from = self.next;
        while let Some(&(at, n, _, _)) = self.track.samples.get(self.next).filter(|s| s.2 <= t) {
            self.video.decode(&self.data[at..at + n])?;
            self.next += 1;
        }
        if self.next > from {
            self.video.rgb(rgb);
        }
        Ok(self.next > from)
    }

    /// Host time of the next picture, or of the end.
    pub fn next_at(&self) -> f64 {
        self.start + self.track.samples.get(self.next).map_or(self.duration, |s| s.2)
    }
}
