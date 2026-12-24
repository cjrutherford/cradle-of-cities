//! Voices, music and other sounds, as Ogg Vorbis: it is free to use, and every phone and
//! browser has the time to unpack it while it is heard.

use std::io::Cursor;
use std::sync::Arc;

use lewton::inside_ogg::OggStreamReader;

use crate::picture::hash;

pub const LARGEST: usize = 4 * 1024 * 1024;
/// In seconds.
pub const LONGEST: u32 = 300;
const RATES: std::ops::RangeInclusive<u32> = 8_000..=48_000;

type Reader = OggStreamReader<Cursor<Arc<[u8]>>>;

/// A sound while it is heard: its samples, those of all channels in turn. It is
/// unpacked bit by bit, and ends where it cannot be read.
pub struct Sound {
    reader: Reader,
    unpacked: std::vec::IntoIter<i16>,
    /// Samples it may still have, whatever the file said about its length.
    left: usize,
    pub channels: u8,
    /// Samples of one channel in a second.
    pub rate: u32,
}

impl Sound {
    pub fn read(bytes: &Arc<[u8]>) -> Result<Self, String> {
        if bytes.len() > LARGEST {
            return Err("this is too large. Up to 4 MB can be used.".into());
        }
        let reader = Reader::new(Cursor::new(bytes.clone()))
            .map_err(|_| "this is not a sound in the format Ogg Vorbis.")?;
        let (channels, rate) = (
            reader.ident_hdr.audio_channels,
            reader.ident_hdr.audio_sample_rate,
        );
        if !(1..=2).contains(&channels) {
            return Err("this has more than two channels.".into());
        }
        if !RATES.contains(&rate) {
            return Err("this does not have 8000 to 48000 samples a second.".into());
        }
        Ok(Self {
            reader,
            unpacked: Vec::new().into_iter(),
            left: (LONGEST * rate) as usize * usize::from(channels),
            channels,
            rate,
        })
    }
}

impl Iterator for Sound {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        self.left = self.left.checked_sub(1)?;
        loop {
            if let Some(sample) = self.unpacked.next() {
                return Some(sample);
            }
            // Some packets hold nothing, the first one always.
            let packet = self.reader.read_dec_packet_itl().ok().flatten();
            let Some(packet) = packet else {
                self.left = 0;
                return None;
            };
            self.unpacked = packet.into_iter();
        }
    }
}

/// Whether the game can play it, without unpacking all of it.
pub fn check(bytes: &Arc<[u8]>) -> Result<(), String> {
    let sound = Sound::read(bytes)?;
    // The last page says how many samples there were up to its end.
    let last = bytes.windows(4).rposition(|w| w == b"OggS");
    let end = last.and_then(|at| bytes.get(at + 6..at + 14));
    let end = end.and_then(|e| e.try_into().ok()).map(u64::from_le_bytes);
    match end.ok_or("this ends too early.")? {
        0 => Err("there is nothing to hear.".into()),
        end if end > u64::from(LONGEST * sound.rate) => {
            Err(format!("this is longer than {} minutes.", LONGEST / 60))
        }
        _ => Ok(()),
    }
}

/// Checks what a creator brings in, and names it by what is in it.
pub fn prepare(bytes: Vec<u8>) -> Result<(String, Arc<[u8]>), String> {
    let bytes: Arc<[u8]> = bytes.into();
    check(&bytes)?;
    Ok((format!("{:016x}.ogg", hash(&bytes)), bytes))
}
