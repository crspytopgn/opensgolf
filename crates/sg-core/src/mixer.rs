//! Sound mixer. All of the game's sounds are plain PCM .wav files under Sounds/, so there is nothing to decode beyond the WAV
//! reader (a content pack may replace a .wav with an OGG Vorbis file, which `assets::decode_sound` decodes); clips are
//! converted to 44.1 kHz stereo and mixed in a handful of voices with looping. The mixer has no device dependency, so it
//! can render to a buffer for tests; the game feeds an output device from [`Mixer::mix`].
use crate::assets::decode_sound;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const RATE: u32 = 44100;
const MAX_VOICES: usize = 32;

struct Voice {
    id: i32,
    clip: Arc<Vec<i16>>,
    pos: usize,
    vol: f32,
    /// -1 left .. 1 right.
    pan: f32,
    /// Samples (interleaved) of silence before the clip starts.
    delay: usize,
    /// Volume lost per sample while fading out (0: not fading); the voice ends at zero.
    fade: f32,
    looping: bool,
    /// Playback rate (1 = as recorded); the exe sets a pitch offset in cents on every positional play.
    rate: f64,
    /// Position in frames while `rate` is not 1 (`pos` follows it in samples).
    fpos: f64,
}

/// The index key of a path under Sounds/: lower case, forward slashes, and underscores read as spaces (the exe asks for
/// "Golf sfx/..." and "Tropical Music/..."; copies of the game whose folder names had their spaces turned into underscores
/// still match).
fn key_of(rel: &str) -> String {
    rel.to_lowercase().replace('\\', "/").replace('_', " ")
}

/// A sound's bare file name for matching across folder layouts: the last part of the key, without spaces, underscores and
/// hyphens ("Golf sfx/Ball In Hole.wav" and "sounds/BallInHole.wav" match).
fn name_key(key: &str) -> String {
    key.rsplit('/').next().unwrap_or(key).chars().filter(|c| !matches!(c, ' ' | '_' | '-')).collect()
}

/// `name_key` without its digits: a copy whose files are numbered differently ("GolfAmbience22.wav" for the
/// "GolfAmbience122.wav" the game asks for) still plays its own sound.
fn loose_key(key: &str) -> String {
    name_key(key).chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// The playback rate of a pitch offset in cents, clamped to the exe's -1200..1200.
fn cents_rate(cents: i32) -> f64 {
    if cents == 0 {
        1.0
    } else {
        2f64.powf(cents.clamp(-1200, 1200) as f64 / 1200.0)
    }
}

/// The sounds of the property in play that a world pack brings ([`Mixer::set_world`]).
#[derive(Default)]
struct World {
    /// The property's properties.toml id.
    id: String,
    /// Index key -> the file's path in the pack (crate::vfs::world_file).
    files: BTreeMap<String, String>,
    clips: BTreeMap<String, Arc<Vec<i16>>>,
}

struct State {
    /// The world pack's sounds, played before any other of the same name; None on every other property.
    world: Option<World>,
    clips: BTreeMap<String, Arc<Vec<i16>>>,
    voices: Vec<Voice>,
    next_id: i32,
    master: f32,
    last_error: String,
    /// Clips the player's copy has no file for, in the order first asked (for the sound report).
    missing: Vec<String>,
    /// Clips found under another folder of the player's copy: (asked for, file used).
    aliased: Vec<(String, String)>,
    /// Clips the free set stood in for, missing or undecodable.
    stand_ins: usize,
    /// Clips of the player's copy that could not be decoded, with the reason (for the sound report).
    unreadable: Vec<(String, String)>,
    /// The start's check of the codings of all the player's files ([`Mixer::unplayable`]), for the sound report.
    codings: Option<Unplayable>,
}

/// The player's sound files in a coding OpenSGolf cannot play ([`Mixer::unplayable`]); the free set's sounds stand in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unplayable {
    /// How many of the player's files cannot be played, of how many.
    pub bad: usize,
    pub of: usize,
    /// The coding (or fault) of the first of them ("GSM 6.10", "DSP Group TrueSpeech"), and its file.
    pub example: String,
    pub file: String,
}

/// What the player's copy lacks of the game's sounds ([`Mixer::shortfall`]); the free set's sounds stand in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shortfall {
    /// No sound files at all (empty or missing Sounds and SimsFX folders).
    NoneAtAll,
    /// Nothing under Sounds; only the Sims' voice clips in SimsFX.
    NoSoundsFolder { voices: usize },
    /// More than a quarter of the game's sounds are not in the copy.
    Missing { missing: usize, of: usize },
}

pub struct Mixer {
    /// lower-case relative path (forward slashes) -> real path
    index: BTreeMap<String, PathBuf>,
    /// The free base set's sounds (crate::freeset), by the same keys -> path in that set: played for a clip of the
    /// player's copy that cannot be decoded, or for every clip when the copy has no sounds at all ([`Mixer::with_fallback`]).
    free: BTreeMap<String, String>,
    /// True when the copy had no sounds at all, so every clip comes from `free`.
    all_free: bool,
    /// The player's files by bare name (`name_key`), for a clip asked for under a folder the copy lays out differently.
    by_name: BTreeMap<String, Vec<String>>,
    /// The same without digits (`loose_key`), for a copy that numbers its files differently.
    by_loose: BTreeMap<String, Vec<String>>,
    /// The whole output paused ([`Mixer::set_paused`]); outside `state`, so the output device's thread reads it without
    /// waiting for the lock.
    paused: AtomicBool,
    state: Mutex<State>,
}

/// The index key of a sound file found in a folder, or None for a file that is not a sound. A copy whose sounds were
/// converted to OGG Vorbis (`Applause.ogg`) is read as the WAVs the game asks for, as content packs are (crate::vfs).
fn sound_key(rel: &Path) -> Option<(String, bool)> {
    let key = key_of(&rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"));
    // macOS keeps resource forks in "._" files next to the real ones on drives that are not its own
    if key.rsplit('/').next().is_some_and(|n| n.starts_with("._")) {
        return None;
    }
    if key.ends_with(".wav") {
        Some((key, true))
    } else {
        // (an .mp3 or .mp2 likewise: copies repacked to save space; assets::decode_sound tells the codings apart by their bytes)
        ["ogg", "mp3", "mp2"].iter().find_map(|e| key.strip_suffix(&format!(".{e}"))).map(|stem| (format!("{stem}.wav"), false))
    }
}

/// [`crate::assets::probe_sound`] over a whole file, for a WAV whose fmt or data chunk is not in its first 64 KiB.
fn probe_whole(path: &Path) -> Result<(), String> {
    crate::fsutil::read_file(path).ok_or_else(|| "cannot read".to_string()).and_then(|d| crate::assets::probe_sound(&d))
}

/// Converts PCM (8-bit unsigned or 16-bit signed, mono or stereo, any rate) to 44.1 kHz interleaved stereo i16, with linear
/// interpolation.
pub fn to_stereo_44k(channels: u16, bits: u16, rate: u32, pcm: &[u8]) -> Option<Vec<i16>> {
    if channels == 0 || channels > 2 || rate == 0 || (bits != 8 && bits != 16) {
        return None;
    }
    let ch = channels as usize;
    let bps = bits as usize / 8;
    let frames = pcm.len() / (ch * bps);
    let sample = |f: usize, c: usize| -> f32 {
        let o = (f * ch + c.min(ch - 1)) * bps;
        if bits == 8 {
            (pcm[o] as f32 - 128.0) * 256.0
        } else {
            i16::from_le_bytes([pcm[o], pcm[o + 1]]) as f32
        }
    };
    if frames == 0 {
        return Some(Vec::new());
    }
    let out_frames = (frames as u64 * RATE as u64 / rate as u64) as usize;
    let mut out = Vec::with_capacity(out_frames * 2);
    let step = rate as f64 / RATE as f64;
    for i in 0..out_frames {
        let src = i as f64 * step;
        let f0 = (src as usize).min(frames - 1);
        let f1 = (f0 + 1).min(frames - 1);
        let k = (src - f0 as f64) as f32;
        for c in 0..2 {
            let v = sample(f0, c) * (1.0 - k) + sample(f1, c) * k;
            out.push(v.clamp(-32768.0, 32767.0) as i16);
        }
    }
    Some(out)
}

impl Mixer {
    /// Indexes every .wav under `sounds_dir` (recursively).
    pub fn new(sounds_dir: &Path) -> Mixer {
        let mut m = Mixer {
            index: BTreeMap::new(),
            free: BTreeMap::new(),
            all_free: false,
            by_name: BTreeMap::new(),
            by_loose: BTreeMap::new(),
            paused: AtomicBool::new(false),
            state: Mutex::new(State {
                world: None,
                clips: BTreeMap::new(),
                voices: Vec::new(),
                next_id: 1,
                master: 0.8,
                last_error: String::new(),
                missing: Vec::new(),
                aliased: Vec::new(),
                stand_ins: 0,
                unreadable: Vec::new(),
                codings: None,
            }),
        };
        m.add_dir("", sounds_dir);
        if m.index.is_empty() {
            m.set_error(format!("no sounds found in {}", sounds_dir.display()));
        }
        m
    }

    fn set_error(&self, e: String) {
        if let Ok(mut s) = self.state.lock() {
            s.last_error = e;
        }
    }

    /// Also indexes every sound under `dir` (.wav, or .ogg standing for one), keyed under `prefix/` (the exe reads its Sims
    /// voice clips from SimsFX). A WAV wins over an OGG of the same name.
    pub fn add_dir(&mut self, prefix: &str, dir: &Path) {
        let prefix = if prefix.is_empty() { String::new() } else { format!("{}/", key_of(prefix)) };
        for p in crate::fsutil::walk(dir) {
            let Some((key, wav)) = p.strip_prefix(dir).ok().and_then(sound_key) else { continue };
            let key = format!("{prefix}{key}");
            if wav {
                self.index.insert(key, p.clone());
            } else {
                self.index.entry(key).or_insert(p.clone());
            }
        }
    }

    /// Lets the free base set's sounds (crate::freeset) stand in where the player's copy fails: for a clip that cannot be
    /// decoded, and for every clip when the copy holds no sounds at all. The original's 1:1 sound stays as it is wherever
    /// its own file plays (a clip the original lacks stays silent).
    pub fn with_fallback(&mut self) {
        for f in crate::freeset::files() {
            let low = f.to_lowercase();
            let key = if let Some(r) = low.strip_prefix("sfx/sounds/") {
                key_of(r)
            } else if let Some(r) = low.strip_prefix("sfx/simsfx/") {
                format!("simsfx/{}", key_of(r))
            } else {
                continue;
            };
            self.free.insert(key, f);
        }
        self.all_free = self.index.is_empty() && !self.free.is_empty();
        self.by_name.clear();
        self.by_loose.clear();
        for k in self.index.keys() {
            self.by_name.entry(name_key(k)).or_default().push(k.clone());
            self.by_loose.entry(loose_key(k)).or_default().push(k.clone());
        }
    }

    /// The player's file for a clip the copy has under another folder (the same name, its spaces, underscores and hyphens
    /// aside): the one in a folder of the same name if there is one, else the first.
    /// Failing that, a file whose name differs only in its digits.
    fn alias_of(&self, key: &str) -> Option<&String> {
        let found = self.by_name.get(&name_key(key)).or_else(|| self.by_loose.get(&loose_key(key)).filter(|_| loose_key(key).len() > 4))?;
        let parent = |k: &str| k.rsplit('/').nth(1).map(|p| p.replace(' ', ""));
        found.iter().find(|k| parent(k) == parent(key)).or_else(|| found.first())
    }

    /// What the sound is made of, for the player to send with a report (sound.txt in the save folder, and the log): the
    /// player's files, the clips found under another folder, the clips the free set stood in for and the last error.
    pub fn report(&self) -> String {
        let Ok(s) = self.state.lock() else { return String::new() };
        let mut r = if self.all_free {
            format!("sounds: the free set ({} clips); the player's copy has none\n", self.free.len())
        } else {
            format!(
                "sounds: {} files from the player's copy, the free set's {} standing in where needed\n",
                self.index.len(),
                self.free.len()
            )
        };
        r += &format!("clips the free set stood in for so far: {}\n", s.stand_ins);
        if !s.missing.is_empty() {
            r += &format!("not in the player's copy ({}): {}\n", s.missing.len(), s.missing.join(", "));
        }
        for (a, b) in &s.aliased {
            r += &format!("found elsewhere: {a} -> {b}\n");
        }
        if let Some(u) = &s.codings {
            r += &format!("codings: {} of {} files cannot be played", u.bad, u.of);
            r += &if u.bad > 0 { format!(" (e.g. {}: {})\n", u.file, u.example) } else { "\n".into() };
        }
        for (a, e) in &s.unreadable {
            r += &format!("cannot be read: {a} ({e})\n");
        }
        if !s.last_error.is_empty() {
            r += &format!("last error: {}\n", s.last_error);
        }
        r
    }

    /// True when every clip comes from the free set (the player's copy has no sounds).
    pub fn all_free(&self) -> bool {
        self.all_free
    }

    /// The player's own sound files: (under Sounds, under SimsFX).
    pub fn own_counts(&self) -> (usize, usize) {
        let voices = self.index.keys().filter(|k| k.starts_with("simsfx/")).count();
        (self.index.len() - voices, voices)
    }

    /// How much of the game's sound the free set has to make up for (the port's own check, said to the player once at
    /// start): None when the player's copy has its sounds. A copy whose Sounds and SimsFX folders are empty (some
    /// downloaded copies leave them out, and a zip's Deflate64 sounds were left out before crate::inflate64) used to play
    /// the free set's sounds with nothing said, and one that kept only SimsFX even logged its 76 voice clips as "sounds
    /// from your SimGolf files".
    pub fn shortfall(&self) -> Option<Shortfall> {
        if self.free.is_empty() {
            return None;
        }
        let (sounds, voices) = self.own_counts();
        if sounds + voices == 0 {
            return Some(Shortfall::NoneAtAll);
        }
        if sounds == 0 {
            return Some(Shortfall::NoSoundsFolder { voices });
        }
        // the free set mirrors the original's Sounds folder clip for clip: the ones the copy has no file for, not even
        // under another folder or name (alias_of)
        let wanted: Vec<&String> = self.free.keys().filter(|k| !k.starts_with("simsfx/")).collect();
        let missing = wanted.iter().filter(|k| !self.index.contains_key(k.as_str()) && self.alias_of(k).is_none()).count();
        (missing * 4 > wanted.len()).then_some(Shortfall::Missing { missing, of: wanted.len() })
    }

    /// Checks the coding of every one of the player's sound files from its first few kilobytes (headers only: a tenth
    /// of a second for the whole game), once at start: None when they all play, else how many do not and an example of
    /// their coding. A copy whose sounds were shrunk to a coding the port does not decode (a "rip" re-encoding its WAVs)
    /// played the free set's sounds with the original's art and only "N sounds from your SimGolf files" said (the port's
    /// own check).
    pub fn unplayable(&self) -> Option<Unplayable> {
        if self.all_free || self.index.is_empty() {
            return None;
        }
        let mut u = Unplayable { bad: 0, of: self.index.len(), example: String::new(), file: String::new() };
        for (k, path) in &self.index {
            // a WAV's fmt chunk comes in its first bytes, after a LIST chunk at most
            let res = crate::fsutil::read_head(path, 64 * 1024)
                .ok_or_else(|| "cannot read".to_string())
                .and_then(|d| crate::assets::probe_sound(&d).or_else(|e| if d.len() < 64 * 1024 { Err(e) } else { probe_whole(path) }));
            if let Err(e) = res {
                if u.bad == 0 {
                    u.example = e;
                    u.file = k.clone();
                }
                u.bad += 1;
            }
        }
        if let Ok(mut s) = self.state.lock() {
            s.codings = Some(u.clone());
        }
        (u.bad > 0).then_some(u)
    }

    /// Decodes a few of the game's most used clips and says whether the player's own sounds play: Err names what failed.
    /// Used once at start to tell the player when their copy's sounds cannot be played (an unreadable coding, no files).
    pub fn check(&self) -> Result<(), String> {
        if self.all_free || self.index.is_empty() {
            return Err(self.last_error());
        }
        let Ok(mut s) = self.state.lock() else { return Ok(()) };
        let probe: Vec<String> = ["golfambience122.wav", "applause.wav", "golf sfx/drive with ball.wav"]
            .iter()
            .map(|k| k.to_string())
            .filter(|k| self.index.contains_key(k))
            .chain(self.index.keys().take(3).cloned())
            .collect();
        let mut err = String::new();
        for k in probe {
            match self.decode_own(&k) {
                Ok(pcm) => {
                    s.clips.insert(k, Arc::new(pcm));
                    return Ok(());
                }
                Err(e) => err = e,
            }
        }
        Err(err)
    }

    /// Decodes every clip now, as the game does when it first asks for one (the test hook `SG_SOUND_LOAD_ALL`): (clips
    /// from the player's files, clips the free set stood in for).
    pub fn load_all(&self) -> (usize, usize) {
        let keys: Vec<String> = self.keys().cloned().collect();
        let stand_ins = || self.state.lock().map(|s| s.stand_ins).unwrap_or(0);
        let before = stand_ins();
        for k in &keys {
            self.load(k);
        }
        let free = if self.all_free { keys.len() } else { stand_ins() - before };
        (keys.len() - free, free)
    }

    /// The player's own file of a clip, decoded to 44.1 kHz stereo.
    fn decode_own(&self, key: &str) -> Result<Vec<i16>, String> {
        let path = self.index.get(key).ok_or_else(|| format!("unknown sound {key}"))?;
        crate::fsutil::read_file(path)
            .ok_or_else(|| "cannot read".to_string())
            .and_then(|d| decode_sound(&d))
            .and_then(|w| to_stereo_44k(w.channels, w.bits, w.sample_rate, &w.pcm).ok_or_else(|| "unsupported PCM layout".to_string()))
            .map_err(|e| format!("cannot load {}: {e}", path.display()))
    }

    /// The free set's clip for a key, decoded. A key the set spells a little differently (the exe asks for
    /// "effects/lake 1.wav" and "effects/Alligator.wav", the folders hold "LAKE1.wav" and "Alligator .wav") finds its
    /// clip by the bare name, as the player's own files do ([`Mixer::alias_of`]).
    fn decode_free(&self, key: &str) -> Option<Vec<i16>> {
        let file = self.free.get(key).or_else(|| {
            let want = name_key(key);
            self.free.iter().find(|(k, _)| name_key(k) == want).map(|(_, f)| f)
        })?;
        let w = decode_sound(&crate::freeset::read(file)?).ok()?;
        to_stereo_44k(w.channels, w.bits, w.sample_rate, &w.pcm)
    }

    /// The clips the game can play: the player's, or the free set's when they have none.
    fn keys(&self) -> Box<dyn Iterator<Item = &String> + '_> {
        if self.all_free {
            Box::new(self.free.keys())
        } else {
            Box::new(self.index.keys())
        }
    }
    pub fn is_empty(&self) -> bool {
        self.keys().next().is_none()
    }
    pub fn known(&self, rel: &str) -> bool {
        let k = key_of(rel);
        self.index.contains_key(&k) || (self.all_free && self.free.contains_key(&k))
    }
    /// Relative paths under a folder (lower case), sorted. On a property whose world pack has files in that folder, those
    /// alone (its own tunes for the M key).
    pub fn list(&self, folder_prefix: &str) -> Vec<String> {
        let p = key_of(folder_prefix);
        if let Some(w) = self.state.lock().ok().and_then(|s| {
            let own: Vec<String> = s.world.as_ref()?.files.keys().filter(|k| k.starts_with(&p)).cloned().collect();
            (!own.is_empty()).then_some(own)
        }) {
            return w;
        }
        self.keys().filter(|k| k.starts_with(&p)).cloned().collect()
    }
    pub fn last_error(&self) -> String {
        self.state.lock().map(|s| s.last_error.clone()).unwrap_or_default()
    }
    pub fn set_master(&self, v: f32) {
        if let Ok(mut s) = self.state.lock() {
            s.master = v;
        }
    }

    /// The course in play (or about to be) is on the property `id` (its properties.toml id; None: on one no pack added): the
    /// sounds its world pack brings under `sfx/` and `music/` play in place of the game's of the same name, and only there.
    /// Voices already sounding go on.
    pub fn set_world(&self, id: Option<&str>) {
        if self.world().as_deref() == id {
            return;
        }
        let world = id.and_then(|id| {
            let mut files = BTreeMap::new();
            for (path, file) in crate::vfs::world_sounds(id) {
                let Some((key, _)) = sound_key(Path::new(&path)) else { continue };
                files.insert(key.strip_prefix("sounds/").unwrap_or(&key).to_string(), file);
            }
            (!files.is_empty()).then(|| World { id: id.to_string(), files, clips: BTreeMap::new() })
        });
        if let Ok(mut s) = self.state.lock() {
            s.world = world;
        }
    }

    /// The property whose own sounds are playing ([`Mixer::set_world`]); None where the game's are.
    pub fn world(&self) -> Option<String> {
        self.state.lock().ok()?.world.as_ref().map(|w| w.id.clone())
    }

    /// The world pack's clip for a key; None when it has none, or it cannot be read (the game's own plays then).
    fn load_world(&self, key: &str) -> Option<Arc<Vec<i16>>> {
        let (id, file) = {
            let s = self.state.lock().ok()?;
            let w = s.world.as_ref()?;
            if let Some(c) = w.clips.get(key) {
                return Some(c.clone());
            }
            (w.id.clone(), w.files.get(key)?.clone())
        };
        let pcm = crate::vfs::world_file(&id, &file)
            .ok_or_else(|| "cannot read".to_string())
            .and_then(|d| decode_sound(&d))
            .and_then(|w| to_stereo_44k(w.channels, w.bits, w.sample_rate, &w.pcm).ok_or_else(|| "unsupported PCM layout".to_string()));
        let mut s = self.state.lock().ok()?;
        match pcm {
            Ok(pcm) => {
                let clip = Arc::new(pcm);
                if let Some(w) = s.world.as_mut().filter(|w| w.id == id) {
                    w.clips.insert(key.to_string(), clip.clone());
                }
                Some(clip)
            }
            Err(e) => {
                // said once: the file is forgotten and the game's own sound plays
                eprintln!("sound: cannot load {file} of {id}: {e}");
                s.unreadable.push((file, e));
                if let Some(w) = s.world.as_mut().filter(|w| w.id == id) {
                    w.files.remove(key);
                }
                None
            }
        }
    }

    /// A clip, decoded the first time it is asked for. The decoding (a tenth of a second for the original's longest music)
    /// runs without the lock, so the output device's thread goes on mixing the voices already playing meanwhile instead of
    /// waiting for it (a gap in the sound).
    fn load(&self, key: &str) -> Option<Arc<Vec<i16>>> {
        if let Some(c) = self.load_world(key) {
            return Some(c);
        }
        if let Some(c) = self.state.lock().ok()?.clips.get(key) {
            return Some(c.clone());
        }
        let pcm = if self.all_free {
            self.decode_free(key)?
        } else {
            // a copy laid out or named a little differently (another version, a partial install) still plays its own
            // file; a clip it lacks altogether is the free set's rather than silence (players heard nothing at all)
            let own = if self.index.contains_key(key) {
                Some(key.to_string())
            } else if let Some(a) = self.alias_of(key).cloned() {
                if let Ok(mut s) = self.state.lock() {
                    s.aliased.push((key.to_string(), a.clone()));
                }
                Some(a)
            } else {
                if let Ok(mut s) = self.state.lock() {
                    s.missing.push(key.to_string());
                }
                None
            };
            match own.map(|k| self.decode_own(&k)) {
                Some(Ok(pcm)) => pcm,
                failed => {
                    // said once per clip: the clip is remembered (as the free set's, or as silence) and not read again
                    if let Some(Err(e)) = failed {
                        eprintln!("sound: {e}");
                        if let Ok(mut st) = self.state.lock() {
                            st.unreadable.push((key.to_string(), e.clone()));
                        }
                        self.set_error(e);
                    }
                    let free = self.decode_free(key);
                    if free.is_some() {
                        if let Ok(mut s) = self.state.lock() {
                            s.stand_ins += 1;
                        }
                    }
                    free.unwrap_or_default()
                }
            }
        };
        let mut s = self.state.lock().ok()?;
        Some(s.clips.entry(key.to_string()).or_insert_with(|| Arc::new(pcm)).clone())
    }

    /// Finds a clip by path relative to Sounds/ (case-insensitive, forward slashes) and plays it. Returns a voice id, or -1.
    pub fn play(&self, rel: &str, volume: f32, looping: bool) -> i32 {
        self.play_at(rel, volume, 0.0, 0, looping)
    }

    /// Plays a clip panned (-1 left .. 1 right) and starting `delay_ms` from now. Returns a voice id, or -1.
    pub fn play_at(&self, rel: &str, volume: f32, pan: f32, delay_ms: u32, looping: bool) -> i32 {
        self.play_pitched(rel, volume, pan, delay_ms, 0, looping)
    }

    /// `play_at` with a pitch offset in cents (100 a semitone; the exe clamps it to -1200..1200).
    pub fn play_pitched(&self, rel: &str, volume: f32, pan: f32, delay_ms: u32, cents: i32, looping: bool) -> i32 {
        let Some(clip) = self.load(&key_of(rel)) else { return -1 };
        let Ok(mut s) = self.state.lock() else { return -1 };
        if clip.is_empty() {
            return -1;
        }
        if s.voices.len() >= MAX_VOICES {
            // steal the oldest voice that is not looping (music and ambience stay)
            let i = s.voices.iter().position(|v| !v.looping).unwrap_or(0);
            s.voices.remove(i);
        }
        let id = s.next_id;
        s.next_id += 1;
        let delay = (delay_ms as usize * RATE as usize / 1000) * 2;
        let rate = cents_rate(cents);
        s.voices.push(Voice { id, clip, pos: 0, vol: volume, pan: pan.clamp(-1.0, 1.0), delay, fade: 0.0, looping, rate, fpos: 0.0 });
        id
    }

    /// Sets a sounding voice's volume, pan and pitch, as the exe's play does on a slot whose buffer is still playing (its
    /// setters run on the playing buffer, which keeps playing at the new pitch).
    pub fn retune(&self, voice: i32, volume: f32, pan: f32, cents: i32) {
        if let Ok(mut s) = self.state.lock() {
            for v in s.voices.iter_mut().filter(|v| v.id == voice && v.fade == 0.0) {
                if v.rate == 1.0 {
                    v.fpos = (v.pos / 2) as f64;
                }
                v.vol = volume;
                v.pan = pan.clamp(-1.0, 1.0);
                v.rate = cents_rate(cents);
            }
        }
    }

    /// Fades a voice out over `ms` milliseconds, then stops it.
    pub fn fade_out(&self, voice: i32, ms: u32) {
        if let Ok(mut s) = self.state.lock() {
            for v in s.voices.iter_mut().filter(|v| v.id == voice) {
                let n = (ms.max(1) as f32 * RATE as f32 / 1000.0) * 2.0;
                v.fade = v.vol / n;
            }
        }
    }

    /// Whether a voice is still sounding (or waiting to start).
    pub fn playing(&self, voice: i32) -> bool {
        self.state.lock().map(|s| s.voices.iter().any(|v| v.id == voice)).unwrap_or(false)
    }

    pub fn stop(&self, voice: i32) {
        if let Ok(mut s) = self.state.lock() {
            s.voices.retain(|v| v.id != voice);
        }
    }
    pub fn stop_all(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.voices.clear();
        }
    }
    pub fn set_voice_volume(&self, voice: i32, volume: f32) {
        if let Ok(mut s) = self.state.lock() {
            s.voices.iter_mut().filter(|v| v.id == voice).for_each(|v| v.vol = volume);
        }
    }

    /// Pauses or unpauses the whole output (the game's Pause in the background extra). While paused the mix is silence and
    /// no voice moves on, so what was sounding (a loop, music, a clip half played) goes on from where it was when the output
    /// is unpaused; voices started or stopped meanwhile are kept or dropped as at any other time.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Interleaved stereo S16 at 44100 Hz; thread safe. `out.len()` is 2 x frames.
    pub fn mix(&self, out: &mut [i16]) {
        if self.paused() {
            out.fill(0);
            return;
        }
        let mut acc = vec![0i32; out.len()];
        if let Ok(mut s) = self.state.lock() {
            let master = s.master;
            for v in s.voices.iter_mut() {
                let total = v.clip.len();
                let mut i = v.delay.min(acc.len()) & !1;
                v.delay -= i;
                let (pl, pr) = ((1.0 - v.pan).min(1.0), (1.0 + v.pan).min(1.0));
                if v.rate != 1.0 {
                    // resampled with linear interpolation, one output frame at a time
                    let frames = total / 2;
                    while i < acc.len() {
                        if v.fpos + 1.0 >= frames as f64 {
                            if v.looping && frames > 1 {
                                v.fpos = 0.0;
                            } else {
                                v.fpos = frames as f64;
                                break;
                            }
                        }
                        if v.fade > 0.0 && v.vol <= 0.0 {
                            break;
                        }
                        let f = v.fpos as usize;
                        let t = (v.fpos - f as f64) as f32;
                        let at = |c: usize| v.clip[2 * f + c] as f32 * (1.0 - t) + v.clip[2 * f + 2 + c] as f32 * t;
                        let g = v.vol * master;
                        acc[i] += (at(0) * g * pl) as i32;
                        acc[i + 1] += (at(1) * g * pr) as i32;
                        if v.fade > 0.0 {
                            v.vol = (v.vol - v.fade * 2.0).max(0.0);
                        }
                        v.fpos += v.rate;
                        i += 2;
                    }
                    v.pos = (v.fpos as usize * 2).min(total);
                    continue;
                }
                while i < acc.len() {
                    if v.pos >= total {
                        if v.looping {
                            v.pos = 0;
                        } else {
                            break;
                        }
                    }
                    if v.fade > 0.0 && v.vol <= 0.0 {
                        break;
                    }
                    let n = (acc.len() - i).min(total - v.pos) & !1;
                    if n == 0 {
                        break;
                    }
                    // gains per channel, stepped every 64 frames while fading
                    let mut k = 0;
                    while k < n {
                        let m = (n - k).min(128);
                        let gl = (v.vol * master * pl * 256.0) as i32;
                        let gr = (v.vol * master * pr * 256.0) as i32;
                        for j in (0..m).step_by(2) {
                            acc[i + k + j] += (v.clip[v.pos + k + j] as i32 * gl) >> 8;
                            acc[i + k + j + 1] += (v.clip[v.pos + k + j + 1] as i32 * gr) >> 8;
                        }
                        if v.fade > 0.0 {
                            v.vol = (v.vol - v.fade * m as f32).max(0.0);
                        }
                        k += m;
                    }
                    v.pos += n;
                    i += n;
                }
            }
            s.voices.retain(|v| (v.looping || v.pos < v.clip.len() || v.delay > 0) && !(v.fade > 0.0 && v.vol <= 0.0));
        }
        for (o, a) in out.iter_mut().zip(acc) {
            *o = a.clamp(-32768, 32767) as i16;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 16-bit mono 22.05 kHz WAV of `n` samples of a square wave.
    fn tone_wav(n: u32) -> Vec<u8> {
        let mut w = Vec::new();
        let data = n * 2;
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&(36 + data).to_le_bytes());
        w.extend_from_slice(b"WAVEfmt ");
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&22050u32.to_le_bytes());
        w.extend_from_slice(&44100u32.to_le_bytes());
        w.extend_from_slice(&2u16.to_le_bytes());
        w.extend_from_slice(&16u16.to_le_bytes());
        w.extend_from_slice(b"data");
        w.extend_from_slice(&data.to_le_bytes());
        for i in 0..n {
            w.extend_from_slice(&(if i % 20 < 10 { 8000i16 } else { -8000 }).to_le_bytes());
        }
        w
    }

    #[test]
    fn mono_22k_doubles_in_length() {
        let pcm: Vec<u8> = (0..100i16).flat_map(|v| (v * 100).to_le_bytes()).collect();
        let out = to_stereo_44k(1, 16, 22050, &pcm).unwrap();
        assert_eq!(out.len(), 200 * 2);
        assert_eq!(out[0], out[1]); // mono goes to both channels
        assert_eq!(out[2 * 2], 100); // frame 2 at 44.1k is source frame 1
    }

    #[test]
    fn an_octave_up_plays_in_half_the_time() {
        let d = std::env::temp_dir().join(format!("sg_mixer_pitch_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("t.wav"), tone_wav(2205)).unwrap(); // 0.1 s, 4410 frames at 44.1 kHz
        let m = Mixer::new(&d);
        let up = m.play_pitched("t.wav", 1.0, 0.0, 0, 1200, false);
        let plain = m.play("t.wav", 1.0, false);
        let mut buf = vec![0i16; 2300 * 2];
        m.mix(&mut buf);
        assert!(!m.playing(up) && m.playing(plain));
        assert!(buf[2000 * 2] != 0);
        // retuning a sounding voice keeps it going at the new rate
        m.retune(plain, 1.0, 0.0, -1200);
        m.mix(&mut buf);
        assert!(m.playing(plain));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_paused_output_is_silent_and_goes_on_where_it_was() {
        let d = std::env::temp_dir().join(format!("sg_mixer_pause_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("t.wav"), tone_wav(2205)).unwrap(); // 0.1 s, 4410 frames at 44.1 kHz
        let (paused, plain) = (Mixer::new(&d), Mixer::new(&d));
        let mut voices = Vec::new();
        for m in [&paused, &plain] {
            // a loop (the ambience) and a clip half played, one of them pitched
            voices.push((m.play("t.wav", 0.5, true), m.play_pitched("t.wav", 0.5, 0.3, 0, 300, false)));
        }
        let (mut a, mut b) = (vec![0i16; 1000 * 2], vec![0i16; 1000 * 2]);
        paused.mix(&mut a);
        plain.mix(&mut b);
        assert_eq!(a, b);
        paused.set_paused(true);
        assert!(paused.paused());
        let mut quiet = vec![1i16; 1024 * 2];
        for _ in 0..3 {
            paused.mix(&mut quiet);
            assert!(quiet.iter().all(|&s| s == 0));
        }
        // nothing moved on meanwhile: the clip still sounds, and both mixers go on alike
        let (looped, clip) = voices[0];
        assert!(paused.playing(looped) && paused.playing(clip));
        paused.set_paused(false);
        let (mut a, mut b) = (vec![0i16; 3000 * 2], vec![0i16; 3000 * 2]);
        paused.mix(&mut a);
        plain.mix(&mut b);
        assert!(a.iter().any(|&s| s != 0));
        assert_eq!(a, b);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The worlds in this repository (worlds/) each have a background sound, a theme and three jingles, and every sound file
    /// in them can be played.
    #[test]
    fn every_worlds_sounds_can_be_played() {
        use crate::{packs, vfs};
        let _l = vfs::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let found = packs::discover(&[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../worlds")]);
        for p in &found.packs {
            let Some(world) = p.manifest.world.clone() else { continue };
            vfs::mount(Path::new("/nowhere"), vec![vfs::Layer::new(&world, p.source.clone()).for_world(Some(world.clone()))]);
            let m = Mixer::new(Path::new("/nowhere"));
            m.set_world(Some(&world));
            let files: Vec<String> = m.state.lock().unwrap().world.as_ref().map(|w| w.files.keys().cloned().collect()).unwrap_or_default();
            for f in ["golfambience122.wav", "buy1short.wav", "buy3short.wav", "buy4short.wav"] {
                assert!(files.iter().any(|k| k == f), "{world} has no {f}: {files:?}");
            }
            assert_eq!(m.list("music/misc_music/").len(), 1, "{world}'s theme");
            for f in &files {
                let clip = m.load(f).unwrap_or_else(|| panic!("{world}: {f} cannot be played"));
                assert!(clip.len() > 44100 && clip.iter().any(|&s| s.unsigned_abs() > 1000), "{world}: {f} is empty");
            }
            vfs::unmount();
        }
    }

    /// A world pack's sounds play on its property alone, and a broken one leaves the game's own.
    #[test]
    fn a_world_packs_sounds_play_on_its_property_alone() {
        use crate::vfs;
        let _l = vfs::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join(format!("sg_mixer_world_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for sub in ["Effects", "Music/Misc_Music"] {
            std::fs::create_dir_all(d.join("Sounds").join(sub)).unwrap();
        }
        for f in ["GolfAmbience122.wav", "Effects/Moose 2.wav", "Music/Misc_Music/Jazz.wav"] {
            std::fs::write(d.join("Sounds").join(f), tone_wav(100)).unwrap();
        }
        let (long, longer) = (tone_wav(400), tone_wav(700));
        let files: &[(&str, &[u8])] = &[
            ("sfx/Sounds/GolfAmbience122.wav", &long),
            ("sfx/Sounds/Effects/Moose 2.wav", b"not a sound"),
            ("music/Sounds/Music/Misc_Music/Garden.wav", &longer),
        ];
        let zip = crate::zip::Zip::open(crate::zip::write(files)).unwrap();
        let source = vfs::Source::Zip { zip: Arc::new(zip), prefix: String::new() };
        vfs::mount(&d, vec![vfs::Layer::new("garden", Arc::new(source)).for_world(Some("garden".into()))]);
        let m = Mixer::new(&d.join("Sounds"));
        let len = |k: &str| m.load(k).unwrap().len();
        let (own, jazz) = (len("golfambience122.wav"), "music/misc music/jazz.wav".to_string());
        assert_eq!(m.list("music/misc_music/"), [jazz.clone()]);
        m.set_world(Some("alpine"));
        assert_eq!((m.world(), len("golfambience122.wav")), (None, own), "no pack brings that property");
        m.set_world(Some("garden"));
        assert_eq!((m.world().as_deref(), len("golfambience122.wav")), (Some("garden"), own * 4));
        assert_eq!(m.list("music/misc_music/"), ["music/misc music/garden.wav"]);
        assert_eq!(len("music/misc music/garden.wav"), own * 7);
        assert_eq!(len("effects/moose 2.wav"), own, "a file that is no sound");
        m.set_world(None);
        assert_eq!((m.world(), len("golfambience122.wav")), (None, own));
        assert_eq!(m.list("music/misc_music/"), [jazz]);
        vfs::unmount();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn underscores_read_as_spaces() {
        assert_eq!(key_of("Golf sfx/Ball In Hole.wav"), key_of("Golf_Sfx/Ball_In_Hole.wav"));
        assert_eq!(key_of("music/Tropical Music/x.wav"), "music/tropical music/x.wav");
    }

    #[test]
    fn a_clip_under_another_folder_is_found_by_its_name() {
        let d = std::env::temp_dir().join(format!("sg_mixer_alias_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Sfx")).unwrap();
        std::fs::create_dir_all(d.join("Golf_Sfx")).unwrap();
        let wav = tone_wav(200);
        std::fs::write(d.join("Sfx/BallInHole.wav"), &wav).unwrap();
        std::fs::write(d.join("Golf_Sfx/Putt.wav"), &wav).unwrap();
        let mut m = Mixer::new(&d);
        m.with_fallback();
        // the exact path, a path under another folder, and a name with its spaces taken out
        assert!(m.play("Golf sfx/Putt.wav", 1.0, false) > 0);
        assert!(m.play("Other/Putt.wav", 1.0, false) > 0);
        assert!(m.play("Golf sfx/Ball In Hole.wav", 1.0, false) > 0);
        // numbered differently: the game's GolfAmbience122.wav from a copy's GolfAmbience22.wav
        std::fs::write(d.join("GolfAmbience22.wav"), tone_wav(200)).unwrap();
        let mut m2 = Mixer::new(&d);
        m2.with_fallback();
        assert!(m2.play("GolfAmbience122.wav", 1.0, true) > 0);
        assert!(m2.report().contains("golfambience122.wav -> golfambience22.wav"), "{}", m2.report());
        let r = m.report();
        assert!(r.contains("found elsewhere: golf sfx/ball in hole.wav -> sfx/ballinhole.wav"), "{r}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_clip_the_copy_lacks_is_the_free_sets() {
        let d = std::env::temp_dir().join(format!("sg_mixer_lack_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("Something.wav"), tone_wav(200)).unwrap();
        let mut m = Mixer::new(&d);
        m.with_fallback();
        assert!(!m.all_free());
        // a clip of the free set that this copy does not have plays the free set's instead of nothing
        let k = m.free.keys().next().cloned().expect("the free set has sounds");
        assert!(m.play(&k, 1.0, false) > 0, "{k}");
        let r = m.report();
        assert!(r.contains("not in the player's copy (1)"), "{r}");
        assert!(r.contains("stood in for so far: 1"), "{r}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_trimmed_copy_says_what_it_lacks() {
        let d = std::env::temp_dir().join(format!("sg_mixer_trim_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Sounds")).unwrap();
        std::fs::create_dir_all(d.join("SimsFX")).unwrap();
        let mixer = || {
            let mut m = Mixer::new(&d.join("Sounds"));
            m.add_dir("simsfx", &d.join("SimsFX"));
            m.with_fallback();
            m
        };
        // both folders empty (some downloaded copies)
        assert_eq!(mixer().shortfall(), Some(Shortfall::NoneAtAll));
        assert!(mixer().all_free());
        // only the Sims' voices kept
        std::fs::write(d.join("SimsFX/Hello.wav"), tone_wav(100)).unwrap();
        assert_eq!(mixer().shortfall(), Some(Shortfall::NoSoundsFolder { voices: 1 }));
        // a few sounds, an .mp3 among them
        std::fs::write(d.join("Sounds/Applause.wav"), tone_wav(100)).unwrap();
        std::fs::write(d.join("Sounds/Putt.mp3"), [0xff, 0xfb, 0x90, 0]).unwrap();
        let m = mixer();
        assert_eq!(m.own_counts(), (2, 1));
        assert!(matches!(m.shortfall(), Some(Shortfall::Missing { missing, of }) if missing + 2 >= of && of > 100));
        // every clip of the game there (as the free set names them): nothing to say
        for k in m.free.keys().filter(|k| !k.starts_with("simsfx/")) {
            let p = d.join("Sounds").join(k);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, tone_wav(10)).unwrap();
        }
        assert_eq!(mixer().shortfall(), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_copy_in_a_coding_the_port_cannot_play_says_how_many_and_which() {
        let d = std::env::temp_dir().join(format!("sg_mixer_coding_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Sounds")).unwrap();
        let mixer = || {
            let mut m = Mixer::new(&d.join("Sounds"));
            m.with_fallback();
            m
        };
        std::fs::write(d.join("Sounds/Applause.wav"), tone_wav(100)).unwrap();
        // an .mp2, and a GSM 6.10 WAV (crate::gsm): both play
        std::fs::write(d.join("Sounds/Putt.mp2"), [0xff, 0xfd, 0x90, 0]).unwrap();
        std::fs::write(d.join("Sounds/Splash.wav"), include_bytes!("../tests/data/tone_gsm.wav")).unwrap();
        assert_eq!(mixer().unplayable(), None);
        assert!(mixer().known("putt.wav"));
        // TrueSpeech (format 0x22) does not: named, counted and in the report
        let mut ts = tone_wav(100);
        ts[20] = 0x22;
        std::fs::write(d.join("Sounds/Hole.wav"), &ts).unwrap();
        std::fs::write(d.join("Sounds/Wind.wav"), &ts).unwrap();
        let m = mixer();
        let u = m.unplayable().unwrap();
        assert_eq!((u.bad, u.of, u.example.as_str(), u.file.as_str()), (2, 5, "DSP Group TrueSpeech", "hole.wav"));
        assert!(m.report().contains("codings: 2 of 5 files cannot be played (e.g. hole.wav: DSP Group TrueSpeech)"), "{}", m.report());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn mixing_a_missing_file_is_silent() {
        let m = Mixer::new(Path::new("/nonexistent"));
        assert_eq!(m.play("x.wav", 1.0, false), -1);
        let mut buf = [1i16; 8];
        m.mix(&mut buf);
        assert_eq!(buf, [0; 8]);
    }
}
