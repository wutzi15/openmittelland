//! Ours (Extras "Musik"): the original's `MIDSONGS/SONGx.MID` played through a General MIDI SoundFont with
//! rustysynth. The original sent the files unchanged to a Roland LAPC-I (MT-32 class); the songs carry GM
//! program numbers and GM drums, so a GM SoundFont is the closest practical sound (rules-73 §1.2). No SoundFont
//! ships with us.

use rodio::{ChannelCount, SampleRate, Source};
use rustysynth::{MidiFile, MidiFileSequencer, SoundFont, Synthesizer, SynthesizerSettings};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const RATE: u32 = 44100;
const BLOCK: usize = 1024;

/// `SONG<c>.MID` for song `n` (1..24), `c` from "0123456789abcdefghijklmno" (rules-14 §1.4).
pub fn song_file(n: u8) -> Option<String> {
    let c = b"0123456789ABCDEFGHIJKLMNO".get(n as usize).filter(|_| n > 0)?;
    Some(format!("SONG{}.MID", *c as char))
}

/// The first SoundFont found: `--soundfont` / `MAD_SOUNDFONT`, `soundfont.sf2` in our save folder, then the
/// usual Linux system paths.
pub fn find_font(arg: Option<PathBuf>, user_dir: &Path) -> Option<PathBuf> {
    arg.into_iter()
        .chain([user_dir.join("soundfont.sf2")])
        .chain(["/usr/share/soundfonts/default.sf2", "/usr/share/sounds/sf2/FluidR3_GM.sf2", "/usr/share/soundfonts/FluidR3_GM.sf2"].map(PathBuf::from))
        .find(|p| p.is_file())
}

/// The songs folder and the SoundFont, loaded on the first song.
pub struct Midi {
    dir: PathBuf,
    font_path: Option<PathBuf>,
    font: Option<Arc<SoundFont>>,
}

impl Midi {
    pub fn new(dir: PathBuf, font_path: Option<PathBuf>) -> Self {
        Self { dir, font_path, font: None }
    }

    /// A looping source of song `n`, or None (no SoundFont, bad file); errors are printed once per cause.
    pub fn source(&mut self, n: u8) -> Option<MidiSource> {
        if self.font.is_none() {
            let path = self.font_path.take()?;
            match std::fs::File::open(&path).map_err(|e| e.to_string()).and_then(|mut f| SoundFont::new(&mut f).map_err(|e| e.to_string())) {
                Ok(f) => (self.font, self.font_path) = (Some(Arc::new(f)), Some(path)),
                Err(e) => {
                    eprintln!("soundfont {}: {e}", path.display());
                    return None;
                }
            }
        }
        let path = self.dir.join(song_file(n)?);
        let song = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|d| MidiFile::new(&mut &d[..]).map_err(|e| e.to_string()));
        match song {
            Ok(s) => MidiSource::new(self.font.as_ref()?, &Arc::new(s)),
            Err(e) => {
                eprintln!("music {}: {e}", path.display());
                None
            }
        }
    }
}

/// Stereo stream of one song, played once and then silent like the original (rules-73 §1.4: the LAPC-I
/// path never restarts a song; `Audio::song` stays set, as the original's `current` does).
pub struct MidiSource {
    seq: MidiFileSequencer,
    l: Vec<f32>,
    r: Vec<f32>,
    pos: usize,
}

impl MidiSource {
    pub fn new(font: &Arc<SoundFont>, song: &Arc<MidiFile>) -> Option<Self> {
        let synth = Synthesizer::new(font, &SynthesizerSettings::new(RATE as i32)).map_err(|e| eprintln!("synth: {e}")).ok()?;
        let mut seq = MidiFileSequencer::new(synth);
        seq.play(song, false);
        Some(Self { seq, l: vec![0.0; BLOCK], r: vec![0.0; BLOCK], pos: 2 * BLOCK })
    }
}

impl Iterator for MidiSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.pos == 2 * BLOCK {
            if self.seq.end_of_sequence() {
                return None;
            }
            self.seq.render(&mut self.l, &mut self.r);
            self.pos = 0;
        }
        let i = self.pos;
        self.pos += 1;
        Some(if i.is_multiple_of(2) { self.l[i / 2] } else { self.r[i / 2] })
    }
}

impl Source for MidiSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-preset SoundFont (a looped sine, every key) so the songs render without a real GM bank.
    fn tiny_sf2() -> Vec<u8> {
        fn chunk(id: &[u8], body: &[u8]) -> Vec<u8> {
            [id, &(body.len() as u32).to_le_bytes(), body].concat()
        }
        fn list(kind: &[u8], parts: &[Vec<u8>]) -> Vec<u8> {
            chunk(b"LIST", &[kind, &parts.concat()].concat())
        }
        let name = |s: &str| { let mut n = s.as_bytes().to_vec(); n.resize(20, 0); n };
        let le16 = |v: &[u16]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let le32 = |v: &[u32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let mut pcm: Vec<u8> = (0..100).flat_map(|i| (((i as f32 / 100.0 * std::f32::consts::TAU).sin() * 8000.0) as i16).to_le_bytes()).collect();
        pcm.resize(pcm.len() + 92, 0); // 46 zero samples after the sample, as the spec asks
        let phdr = [[name("p"), le16(&[0, 0, 0]), le32(&[0, 0, 0])].concat(), [name("EOP"), le16(&[0, 0, 1]), le32(&[0, 0, 0])].concat()].concat();
        let inst = [[name("i"), le16(&[0])].concat(), [name("EOI"), le16(&[1])].concat()].concat();
        let shdr = [[name("s"), le32(&[0, 100, 0, 100, RATE]), vec![69, 0], le16(&[0, 1])].concat(), [name("EOS"), vec![0; 26]].concat()].concat();
        let pdta = list(
            b"pdta",
            &[
                chunk(b"phdr", &phdr),
                chunk(b"pbag", &le16(&[0, 0, 1, 0])),
                chunk(b"pmod", &[0; 10]),
                chunk(b"pgen", &le16(&[41, 0, 0, 0])),
                chunk(b"inst", &inst),
                chunk(b"ibag", &le16(&[0, 0, 2, 0])),
                chunk(b"imod", &[0; 10]),
                chunk(b"igen", &le16(&[54, 1, 53, 0, 0, 0])),
                chunk(b"shdr", &shdr),
            ],
        );
        let info = list(b"INFO", &[chunk(b"ifil", &le16(&[2, 1])), chunk(b"isng", b"EMU8000\0"), chunk(b"INAM", b"tiny\0\0")]);
        chunk(b"RIFF", &[&b"sfbk"[..], &info, &list(b"sdta", &[chunk(b"smpl", &pcm)]), &pdta].concat())
    }

    /// Every song of the original parses, and three seconds of each render to finite, non-silent samples
    /// (needs `MAD_DATA`).
    #[test]
    fn real_songs_parse_and_render() {
        let Ok(root) = std::env::var("MAD_DATA") else { return };
        let font = Arc::new(SoundFont::new(&mut &tiny_sf2()[..]).unwrap());
        let mut m = Midi { dir: Path::new(&root).join("MIDSONGS"), font_path: None, font: Some(font) };
        for n in 1..=24u8 {
            let mut src = m.source(n).unwrap_or_else(|| panic!("song {n}"));
            let s: Vec<f32> = src.by_ref().take(3 * 2 * RATE as usize).collect();
            assert!(s.iter().all(|x| x.is_finite()), "song {n}");
            assert!(s.iter().any(|x| x.abs() > 1e-4), "song {n} silent");
        }
        // song 7 (fanfare, 10.2 s of MIDI in rules-14 §4.2) ends instead of looping
        let len = m.source(7).unwrap().count() as f32 / (2 * RATE) as f32;
        assert!((9.0..12.0).contains(&len), "song 7 lasts {len} s");
        assert_eq!(song_file(0x18).as_deref(), Some("SONGO.MID"));
        assert!(song_file(0).is_none() && song_file(25).is_none());
    }
}
