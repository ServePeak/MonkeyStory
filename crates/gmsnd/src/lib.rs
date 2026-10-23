//! Audio: music as an extracted file, effects as bytes, and nothing for the
//! resources that are not music.

pub mod backend;
pub mod music;
pub mod table;

#[cfg(feature = "real")]
pub mod backend_rodio;
