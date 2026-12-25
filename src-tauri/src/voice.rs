//! The voice changer: your mic, changed, together with sound files, into the pretend mic of VB-CABLE.
//! Nothing is ever recorded or saved.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use wasapi::{Direction, WasapiError};

use crate::effects::{soften, Changer, Voice};
use crate::jobs::lock;
use crate::process::{stream, Tools};
use crate::sound::{cable, factor, find, hurry, plain, Ear, Speaker, RATE};

/// One sound file of the soundboard.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub path: PathBuf,
    pub name: String,
    /// Like "Control+Digit1". Empty: no hotkey.
    pub hotkey: String,
}

/// What the user chose on the voice page.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceSettings {
    pub on: bool,
    pub voice: Voice,
    /// In half steps, -12 to 12.
    pub pitch: i8,
    /// Your own changed voice in your headphones. Sounds are always there too.
    pub hear: bool,
    pub sound_volume: u8,
    pub sounds: Vec<Sound>,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        VoiceSettings { on: false, voice: Voice::Plain, pitch: 0, hear: false, sound_volume: 70, sounds: Vec::new() }
    }
}

/// Everything that can change while it runs.
#[derive(Clone, PartialEq, Default)]
pub struct Mix {
    pub mic: String,
    /// Your headphones.
    pub output: String,
    pub voice: Voice,
    pub pitch: i8,
    pub hear: bool,
    pub loudness: u8,
    pub sound_volume: u8,
}

/// What the page and the sound thread share.
#[derive(Default)]
struct Live {
    stop: AtomicBool,
    mix: Mutex<Mix>,
    problem: Mutex<Option<String>>,
    /// The loudest sound since the page last asked. For positive numbers the bits are in order too.
    level: AtomicU32,
    clip: Mutex<Option<Clip>>,
}

/// Changes your voice until it is dropped.
pub struct Engine {
    live: Arc<Live>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn start(mix: Mix) -> Engine {
        let live = Arc::new(Live { mix: Mutex::new(mix), ..Default::default() });
        let shared = live.clone();
        Engine { live, thread: Some(std::thread::spawn(move || shared.run())) }
    }

    pub fn set(&self, mix: Mix) {
        *lock(&self.live.mix) = mix;
    }

    /// Why nobody can hear you right now. It keeps trying, so this can go away by itself.
    pub fn problem(&self) -> Option<String> {
        lock(&self.live.problem).clone()
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.live.level.swap(0, Ordering::Relaxed))
    }

    pub fn playing(&self) -> Option<PathBuf> {
        lock(&self.live.clip).as_ref().map(|clip| clip.path.clone())
    }

    /// Only one sound plays at a time. Nothing stops it.
    pub fn play(&self, clip: Option<Clip>) {
        *lock(&self.live.clip) = clip;
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.live.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// How often it looks if you chose another default mic or speaker in Windows.
const LOOK_AGAIN: Duration = Duration::from_secs(2);

impl Live {
    fn stopping(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    /// Starts again when a device changes, and tries again after a problem.
    fn run(&self) {
        while !self.stopping() {
            let Err(problem) = self.move_sound() else { continue };
            *lock(&self.problem) = Some(problem);
            *lock(&self.clip) = None;
            for _ in 0..10 {
                if !self.stopping() {
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }

    /// Runs until `stop`, or until it needs other devices.
    fn move_sound(&self) -> Result<(), String> {
        let cable = cable().ok_or("VB-CABLE is not installed yet.")?;
        let first = lock(&self.mix).clone();
        let devices = || -> Result<_, WasapiError> {
            let (mic, output) = (find(&first.mic, Direction::Capture)?, find(&first.output, Direction::Render));
            let names = (mic.get_id()?, output.as_ref().ok().and_then(|output| output.get_id().ok()));
            Ok((mic, output, names))
        };
        let (mic, output, names) = devices().map_err(plain)?;
        let mut ear = Ear::open(&mic).map_err(plain)?;
        let mut speaker = find(&cable.id, Direction::Render).and_then(|cable| Speaker::open(&cable)).map_err(plain)?;
        // Without headphones others can still hear you, so a problem there stops nothing.
        let mut headphones = output.and_then(|output| Speaker::open(&output)).ok();
        *lock(&self.problem) = None;

        hurry();
        let mut changer = Changer::new();
        let mut looked = Instant::now();
        while !self.stopping() {
            let mix = lock(&self.mix).clone();
            if (&mix.mic, &mix.output) != (&first.mic, &first.output) {
                return Ok(());
            }
            if looked.elapsed() > LOOK_AGAIN {
                if devices().map_err(plain)?.2 != names {
                    return Ok(());
                }
                looked = Instant::now();
            }
            let heard = ear.listen().map_err(plain)?;
            let mut voice: Vec<f32> = heard.chunks_exact(2).map(|frame| (frame[0] + frame[1]) / 2.0).collect();
            changer.change(&mut voice, mix.voice, mix.pitch);
            let sounds = self.next_of_clip(voice.len(), factor(mix.sound_volume));
            speaker.play(&self.measure(blend(&voice, 1.0, &sounds))).map_err(plain)?;

            let own = if mix.hear { factor(mix.loudness) } else { 0.0 };
            if headphones.as_mut().is_some_and(|headphones| headphones.play(&blend(&voice, own, &sounds)).is_err()) {
                headphones = None;
            }
        }
        Ok(())
    }

    fn next_of_clip(&self, frames: usize, volume: f32) -> Vec<f32> {
        let mut clip = lock(&self.clip);
        let mut sound = Vec::with_capacity(frames * 2);
        if clip.as_mut().is_some_and(|clip| !clip.read(&mut sound, frames * 2)) {
            *clip = None;
        }
        sound.resize(frames * 2, 0.0);
        sound.iter_mut().for_each(|sample| *sample *= volume);
        sound
    }

    fn measure(&self, sound: Vec<f32>) -> Vec<f32> {
        let loudest = sound.iter().fold(0f32, |loudest, sample| loudest.max(sample.abs()));
        self.level.fetch_max(loudest.to_bits(), Ordering::Relaxed);
        sound
    }
}

/// Puts the voice in the middle of the sounds.
fn blend(voice: &[f32], volume: f32, sounds: &[f32]) -> Vec<f32> {
    sounds.iter().enumerate().map(|(index, sample)| soften(sample + voice[index / 2] * volume)).collect()
}

/// A sound file that is playing. FFmpeg reads it a second ahead and stops when this is dropped.
pub struct Clip {
    path: PathBuf,
    parts: Receiver<Vec<f32>>,
    ready: std::vec::IntoIter<f32>,
}

impl Clip {
    /// `tell` gets a text when the file cannot be played.
    pub fn start(tools: &Tools, path: &Path, tell: impl FnOnce(String) + Send + 'static) -> Clip {
        const PART: usize = RATE / 50 * 2 * 4; // 20 ms
        let mut command = tools.command("ffmpeg.exe");
        command.args(["-v", "error", "-i"]).arg(path).args(["-vn", "-ac", "2", "-ar", &RATE.to_string(), "-f", "f32le", "-"]);
        let (send, parts) = sync_channel(50);
        std::thread::spawn(move || {
            let each = |bytes: &[u8]| {
                // A whole number of frames, or else left and right would swap.
                let samples = bytes.chunks_exact(8).flat_map(|frame| [&frame[..4], &frame[4..]]);
                let samples = samples.map(|sample| f32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]));
                send.send(samples.collect()).is_ok()
            };
            if stream(command, PART, each).is_err() {
                tell("There is no sound in that file, or it is broken.".into());
            }
        });
        Clip { path: path.into(), parts, ready: Vec::new().into_iter() }
    }

    /// Adds up to `wanted` samples. False: that was the end. While FFmpeg starts there is nothing yet.
    fn read(&mut self, into: &mut Vec<f32>, wanted: usize) -> bool {
        while into.len() < wanted {
            let missing = wanted - into.len();
            into.extend(self.ready.by_ref().take(missing));
            if into.len() < wanted {
                match self.parts.try_recv() {
                    Ok(part) => self.ready = part.into_iter(),
                    Err(TryRecvError::Empty) => return true,
                    Err(TryRecvError::Disconnected) => return false,
                }
            }
        }
        true
    }
}

/// The first start of FFmpeg takes seconds, because Windows checks the new file. Every later one is quick.
/// So this does the first one early, and the first sound comes right away.
pub fn warm_up(tools: &Tools) {
    let mut command = tools.command("ffmpeg.exe");
    command.arg("-version");
    std::thread::spawn(move || stream(command, 4096, |_| true));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::tests::strength;
    use crate::process::{run, test_tools};
    use crate::{mic, sound};
    use std::sync::mpsc::channel;

    fn make_beep(folder: &Path, seconds: f32) -> PathBuf {
        let path = folder.join("a beep.mp3");
        let mut command = test_tools().command("ffmpeg.exe");
        command.args(["-v", "error", "-f", "lavfi", "-i", &format!("sine=frequency=440:duration={seconds}"), "-af", "volume=6"]);
        run({ command.arg(&path); command }, &AtomicBool::new(false), |_| {}).unwrap();
        path
    }

    fn read_all(clip: &mut Clip) -> Vec<f32> {
        let (mut sound, start) = (Vec::new(), Instant::now());
        loop {
            let wanted = sound.len() + 960;
            if !clip.read(&mut sound, wanted) {
                return sound;
            }
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_sound_file_plays_to_its_end() {
        let folder = tempfile::tempdir().unwrap();
        let path = make_beep(folder.path(), 1.5);
        let sound = read_all(&mut Clip::start(&test_tools(), &path, |text| panic!("{text}")));
        let left: Vec<f32> = sound.iter().step_by(2).copied().collect();
        assert!((1.45..1.65).contains(&(left.len() as f32 / RATE as f32)), "{} frames", left.len());
        assert!(strength(&left, 440.0) > 0.3, "{}", strength(&left, 440.0));
    }

    #[test]
    fn a_file_without_sound_says_so() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("broken.mp3");
        std::fs::write(&path, "just text").unwrap();
        let (send, text) = channel();
        let sound = read_all(&mut Clip::start(&test_tools(), &path, move |text| send.send(text).unwrap()));
        assert!(sound.is_empty());
        assert!(text.recv_timeout(Duration::from_secs(5)).unwrap().contains("no sound"));
    }

    #[test]
    fn a_stopped_sound_lets_go_of_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = make_beep(folder.path(), 60.0);
        let mut clip = Clip::start(&test_tools(), &path, |text| panic!("{text}"));
        let mut sound = Vec::new();
        while sound.is_empty() {
            assert!(clip.read(&mut sound, 100));
        }
        drop(clip);
        let start = Instant::now();
        while std::fs::remove_file(&path).is_err() {
            assert!(start.elapsed() < Duration::from_secs(5), "FFmpeg still has the file open");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn voice_and_sounds_are_mixed() {
        assert_eq!(blend(&[0.5, -0.25], 1.0, &[0.1, 0.2, 0.0, 0.0]), [0.6, 0.7, -0.25, -0.25]);
        assert_eq!(blend(&[0.5], 0.0, &[0.1, 0.2]), [0.1, 0.2]);
        assert!(blend(&[1.0], 1.0, &[1.0, 1.0]).iter().all(|sample| *sample <= 1.0));
    }

    /// Needs a real mic and speaker: `cargo test --lib -- --ignored real_voice`.
    /// The speaker plays the part of VB-CABLE. It is muted, but Windows still lets us listen to it.
    #[test]
    #[ignore]
    fn real_voice() {
        let _alone = lock(&sound::REAL_DEVICES);
        let folder = tempfile::tempdir().unwrap();
        let path = make_beep(folder.path(), 3.0);
        let speaker = find("", Direction::Render).unwrap();
        let id = speaker.get_id().unwrap();
        let before = mic::state(&id).unwrap();
        mic::set_muted(&id, true).unwrap();
        let check = std::panic::catch_unwind(|| {
            std::env::set_var("ARMORI_HUB_CABLE", "no such device");
            let engine = Engine::start(Mix { sound_volume: 70, ..Default::default() });
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(engine.problem().unwrap(), "VB-CABLE is not installed yet.");

            // It appears while the app is open, and the voice starts by itself.
            std::env::set_var("ARMORI_HUB_CABLE", &before.name);
            std::thread::sleep(Duration::from_millis(1500));
            assert_eq!(engine.problem(), None);
            assert!(sound::cable().unwrap().silences);

            engine.play(Some(Clip::start(&test_tools(), &path, |text| panic!("{text}"))));
            let mut ear = Ear::open(&speaker).unwrap();
            let (mut heard, start) = (Vec::new(), Instant::now());
            while start.elapsed() < Duration::from_millis(2500) {
                heard.extend(ear.listen().unwrap().into_iter().step_by(2));
            }
            assert_eq!(engine.playing(), Some(path.clone()));
            let middle = &heard[RATE / 2..];
            let quiet = middle.chunks(480).filter(|part| part.iter().all(|sample| sample.abs() < 0.01)).count();
            println!("440 Hz: {}, level: {}, silent parts: {quiet} of {}", strength(middle, 440.0), engine.level(), middle.len() / 480);
            assert!(strength(middle, 440.0) > 0.1);
            assert!(quiet <= 3, "{quiet} gaps");
            assert!(engine.level() < 1.01);
            std::thread::sleep(Duration::from_millis(1500));
            assert_eq!(engine.playing(), None);

            let start = Instant::now();
            drop(engine);
            assert!(start.elapsed() < Duration::from_millis(500));
        });
        std::env::remove_var("ARMORI_HUB_CABLE");
        mic::set_muted(&id, before.muted).unwrap();
        check.unwrap();
    }
}
