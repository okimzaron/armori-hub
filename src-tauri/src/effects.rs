//! The voices: how the sound of your mic is changed. All math, no devices.

use std::f32::consts::{SQRT_2, TAU};

use serde::{Deserialize, Serialize};

use crate::sound::RATE;
use crate::throat::{Throat, Usual};

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Voice {
    /// Only the pitch changes. Deep, High and Chipmunk on the page are this with another pitch.
    #[default]
    Plain,
    Monster,
    Robot,
    Radio,
    Cave,
    Egirl,
    Goth,
    Mommy,
}

/// What makes a woman's voice. The numbers come from measuring real recordings.
struct Woman {
    /// Where she talks, in waves a second. Women are mostly around 200, men around 120.
    /// Your own voice is measured, so she ends up there with a deep voice and with a light one.
    pitch: f32,
    /// Women's throats are smaller, so the resonances are 10 to 20% higher than a man's.
    throat: f32,
    /// More (or with a minus, less) of the high sounds.
    bright: f32,
    /// More of the lowest part, which is strong in a soft voice.
    warm: f32,
}

fn woman(voice: Voice) -> Option<Woman> {
    match voice {
        Voice::Egirl => Some(Woman { pitch: 240.0, throat: 1.22, bright: 0.2, warm: 0.0 }),
        Voice::Goth => Some(Woman { pitch: 170.0, throat: 1.13, bright: -0.35, warm: 0.6 }),
        Voice::Mommy => Some(Woman { pitch: 200.0, throat: 1.18, bright: 0.0, warm: 0.4 }),
        _ => None,
    }
}

/// Changes one voice, bit by bit, and remembers what it needs from the bit before.
pub struct Changer {
    pitch: PitchShifter,
    wave: Wave,
    tube: Echo,
    no_bass: Filter,
    no_treble: Filter,
    cave: [Echo; 4],
    usual: Usual,
    throat: Throat,
    highs: Filter,
    lows: Filter,
}

impl Changer {
    pub fn new() -> Changer {
        Changer {
            pitch: PitchShifter::new(),
            wave: Wave(0.0),
            tube: Echo::new(9.0, 0.7),
            no_bass: Filter::high_pass(500.0),
            no_treble: Filter::low_pass(2600.0),
            // Uneven lengths, so the echoes never line up and it sounds like a room.
            cave: [Echo::new(53.0, 0.72), Echo::new(67.0, 0.7), Echo::new(79.0, 0.68), Echo::new(97.0, 0.65)],
            usual: Usual::new(),
            throat: Throat::new(),
            highs: Filter::high_pass(2500.0),
            lows: Filter::low_pass(350.0),
        }
    }

    /// `pitch` is in half steps, like the keys of a piano. 12 is twice as high.
    pub fn change(&mut self, sound: &mut [f32], voice: Voice, pitch: i8) {
        // Also for the other voices, so it knows you already when you choose a woman.
        sound.iter().for_each(|sample| self.usual.hear(*sample));
        if let Some(woman) = woman(voice) {
            return self.change_to(sound, woman, pitch);
        }
        self.pitch.shift(sound, pitch);
        for sample in sound {
            let dry = *sample;
            *sample = match voice {
                Voice::Plain | Voice::Egirl | Voice::Goth | Voice::Mommy => dry,
                Voice::Monster => (dry * (1.0 + 0.5 * self.wave.next(32.0)) * 2.0).tanh() * 0.7,
                Voice::Robot => self.tube.next(dry * (0.5 + 0.5 * self.wave.next(55.0))),
                Voice::Radio => (self.no_treble.next(self.no_bass.next(dry)) * 5.0).tanh() * 0.4,
                Voice::Cave => dry * 0.7 + self.cave.iter_mut().map(|echo| echo.next(dry)).sum::<f32>() * 0.13,
            };
        }
    }

    /// Never more than an octave higher. With more, a very deep voice sounds broken.
    fn change_to(&mut self, sound: &mut [f32], woman: Woman, pitch: i8) {
        for sample in sound {
            let higher = (self.usual.way_to(woman.pitch) * times(pitch)).clamp(0.5, 2.0);
            let shifted = self.pitch.next(*sample, higher);
            let voice = self.throat.next(*sample, shifted, higher, woman.throat);
            let voice = voice + self.highs.next(voice) * woman.bright + self.lows.next(voice) * woman.warm;
            *sample = voice / (1.0 + woman.warm * 0.5); // louder than you would sound squashed
        }
    }
}

/// How many times higher a number of half steps is.
fn times(half_steps: i8) -> f32 {
    2f32.powf(f32::from(half_steps.clamp(-12, 12)) / 12.0)
}

/// Keeps sound between -1 and 1. Only loud parts change, and softly, so it does not crackle.
pub fn soften(sample: f32) -> f32 {
    const START: f32 = 0.8;
    let over = sample.abs() - START;
    if over <= 0.0 {
        return sample;
    }
    (START + (1.0 - START) * (over / (1.0 - START)).tanh()).copysign(sample)
}

/// A slow or fast wobble between -1 and 1.
struct Wave(f32);

impl Wave {
    fn next(&mut self, times_a_second: f32) -> f32 {
        self.0 = (self.0 + times_a_second / RATE as f32).fract();
        (self.0 * TAU).sin()
    }
}

/// Repeats the sound after a while, every time a bit softer.
struct Echo {
    past: Vec<f32>,
    place: usize,
    strength: f32,
}

impl Echo {
    fn new(milliseconds: f32, strength: f32) -> Echo {
        Echo { past: vec![0.0; (RATE as f32 * milliseconds / 1000.0) as usize], place: 0, strength }
    }

    fn next(&mut self, sample: f32) -> f32 {
        let new = sample + self.past[self.place] * self.strength;
        self.past[self.place] = new;
        self.place = (self.place + 1) % self.past.len();
        new
    }
}

/// Takes the low or the high sounds away. The numbers are from the well known "Audio EQ Cookbook".
struct Filter {
    now: [f32; 3],
    before: [f32; 2],
    seen: [f32; 2],
    made: [f32; 2],
}

impl Filter {
    fn new(frequency: f32, middle: f32) -> Filter {
        let (sin, cos) = (frequency * TAU / RATE as f32).sin_cos();
        let side = sin * SQRT_2 / 2.0;
        let edge = (1.0 + middle * -cos) / 2.0;
        let all = 1.0 + side;
        let now = [edge / all, middle * 2.0 * edge / all, edge / all];
        Filter { now, before: [-2.0 * cos / all, (1.0 - side) / all], seen: [0.0; 2], made: [0.0; 2] }
    }

    fn low_pass(frequency: f32) -> Filter {
        Filter::new(frequency, 1.0)
    }

    fn high_pass(frequency: f32) -> Filter {
        Filter::new(frequency, -1.0)
    }

    fn next(&mut self, sample: f32) -> f32 {
        let new = self.now[0] * sample + self.now[1] * self.seen[0] + self.now[2] * self.seen[1]
            - self.before[0] * self.made[0]
            - self.before[1] * self.made[1];
        self.seen = [sample, self.seen[0]];
        self.made = [new, self.made[0]];
        new
    }
}

const RING: usize = 4096;
/// The reader is never closer to the newest sound than this, and never further away than `FAR`.
const NEAR: f32 = 264.0;
const FAR: f32 = 1000.0;
const COMPARE: usize = 480; // 10 ms
const FADE: usize = 240; // 5 ms
/// Every voice above 66 waves a second has one or more whole waves with a length in here.
/// A jump also covers a whole fade, or else the reader would run past the newest sound.
const JUMPS: std::ops::RangeInclusive<usize> = FADE..=720;

/// Reads the sound faster or slower than it comes in, which makes it higher or lower.
/// To stay close to now, the reader jumps back or ahead. It picks the jump where the sound
/// looks the most the same, so you do not hear it. It is never more than about 20 ms late.
struct PitchShifter {
    ring: [f32; RING],
    written: usize,
    /// How far the reader is behind the newest sound.
    behind: f32,
    /// After a jump the old place fades out.
    old_behind: f32,
    fade: usize,
}

impl PitchShifter {
    fn new() -> PitchShifter {
        PitchShifter { ring: [0.0; RING], written: RING, behind: NEAR, old_behind: NEAR, fade: 0 }
    }

    fn shift(&mut self, sound: &mut [f32], half_steps: i8) {
        for sample in sound {
            let changed = self.next(*sample, times(half_steps));
            if half_steps != 0 {
                *sample = changed; // or else no change and no delay
            }
        }
    }

    /// `speed` 2 is twice as high, and the most it can do.
    fn next(&mut self, sample: f32, speed: f32) -> f32 {
        self.written += 1;
        self.ring[self.written % RING] = sample;
        if self.fade == 0 {
            let jump = if speed > 1.0 && self.behind < NEAR {
                self.best_jump(1.0)
            } else if speed < 1.0 && self.behind > FAR {
                self.best_jump(-1.0)
            } else {
                0.0
            };
            if jump != 0.0 {
                self.old_behind = self.behind;
                self.behind += jump;
                self.fade = FADE;
            }
        }
        let mut new = self.read(self.behind);
        if self.fade > 0 {
            let old = self.fade as f32 / FADE as f32;
            new += (self.read(self.old_behind) - new) * old;
            self.old_behind += 1.0 - speed;
            self.fade -= 1;
        }
        self.behind += 1.0 - speed;
        new
    }

    fn at(&self, behind: usize) -> f32 {
        self.ring[(self.written - behind) % RING]
    }

    /// The sound between two samples, on a smooth curve through the four around it.
    fn read(&self, behind: f32) -> f32 {
        let whole = behind as usize;
        let part = behind - whole as f32;
        let [a, b, c, d] = [self.at(whole - 1), self.at(whole), self.at(whole + 1), self.at(whole + 2)];
        b + part * 0.5 * (c - a + part * (2.0 * a - 5.0 * b + 4.0 * c - d + part * (d - a + 3.0 * (b - c))))
    }

    /// `direction` is 1 to jump to older sound and -1 to jump to newer sound.
    fn best_jump(&self, direction: f32) -> f32 {
        let here = self.behind as usize;
        let mut best = (f32::MIN, *JUMPS.end());
        for jump in JUMPS {
            let there = if direction > 0.0 { here + jump } else { here - jump };
            let (mut same, mut size) = (0.0, 1e-9);
            for step in (0..COMPARE).step_by(2) {
                let sample = self.at(there + step);
                same += self.at(here + step) * sample;
                size += sample * sample;
            }
            let score = same / size.sqrt();
            if score > best.0 {
                best = (score, jump);
            }
        }
        best.1 as f32 * direction
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::throat::tests::talk;

    /// Something like a sung "aah": many waves on top of each other.
    fn sing(pitch: f32, seconds: f32) -> Vec<f32> {
        let sample = |index: usize| {
            let time = index as f32 / RATE as f32;
            (1..12).map(|part| (time * pitch * part as f32 * TAU).sin() / part as f32).sum::<f32>() * 0.2
        };
        (0..(RATE as f32 * seconds) as usize).map(sample).collect()
    }

    /// In small bits, the way a mic gives it.
    fn change(sound: &mut [f32], voice: Voice, pitch: i8) {
        let mut changer = Changer::new();
        sound.chunks_mut(480).for_each(|bit| changer.change(bit, voice, pitch));
    }

    /// How strong one pitch is in the sound.
    pub fn strength(sound: &[f32], pitch: f32) -> f32 {
        let (mut sin, mut cos) = (0.0f64, 0.0f64);
        for (index, sample) in sound.iter().enumerate() {
            let angle = index as f64 * f64::from(pitch) * f64::from(TAU) / RATE as f64;
            sin += f64::from(*sample) * angle.sin();
            cos += f64::from(*sample) * angle.cos();
        }
        (2.0 * sin.hypot(cos) / sound.len() as f64) as f32
    }

    pub fn loudness(sound: &[f32]) -> f32 {
        (sound.iter().map(|sample| sample * sample).sum::<f32>() / sound.len() as f32).sqrt()
    }

    #[test]
    fn pitch_moves_to_the_right_place_without_clicks() {
        for start in [95.0, 140.0, 210.0, 320.0] {
            for half_steps in [-12, -7, -4, 3, 5, 9, 12] {
                let mut sound = sing(start, 1.0);
                let before = sound.clone();
                change(&mut sound, Voice::Plain, half_steps);
                let (sound, before) = (&sound[RATE / 5..], &before[RATE / 5..]);
                let wanted = start * 2f32.powf(f32::from(half_steps) / 12.0);
                let clean = strength(sound, wanted) / strength(before, start);
                assert!(clean > 0.85, "{start} Hz {half_steps:+}: only {clean} of the voice is at {wanted} Hz");
                let ratio = loudness(sound) / loudness(before);
                assert!((0.85..1.15).contains(&ratio), "{start} Hz {half_steps:+}: loudness times {ratio}");
                // Higher sound moves faster by itself. A click would move much faster than that.
                let step = |sound: &[f32]| sound.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
                let limit = step(before) * 2f32.powf(f32::from(half_steps) / 12.0) * 1.35;
                assert!(step(sound) < limit, "{start} Hz {half_steps:+}: a click of {} over {limit}", step(sound));
            }
        }
    }

    #[test]
    fn no_change_is_really_no_change() {
        let mut sound = sing(150.0, 0.2);
        let before = sound.clone();
        change(&mut sound, Voice::Plain, 0);
        assert_eq!(sound, before);
    }

    #[test]
    fn every_voice_is_about_as_loud_as_you() {
        let voices = [(Voice::Monster, -7), (Voice::Robot, 0), (Voice::Radio, 0), (Voice::Cave, 0)];
        for (voice, pitch) in voices.into_iter().chain([(Voice::Egirl, 0), (Voice::Goth, 0), (Voice::Mommy, 0)]) {
            for start in [110.0, 210.0] {
                let mut sound = sing(start, 1.0);
                let before = sound.clone();
                change(&mut sound, voice, pitch);
                let ratio = loudness(&sound[RATE / 5..]) / loudness(&before);
                assert!((0.5..1.8).contains(&ratio), "{voice:?} at {start} Hz: loudness times {ratio}");
                assert_ne!(sound, before);
            }
        }
    }

    #[test]
    fn women_talk_at_their_own_pitch_whoever_you_are() {
        for (voice, wanted) in [(Voice::Egirl, 240.0), (Voice::Goth, 170.0), (Voice::Mommy, 200.0)] {
            for start in [90.0, 125.0, 160.0] {
                let wanted = f32::min(wanted, start * 2.0);
                let mut sound = sing(start, 3.0);
                change(&mut sound, voice, 0);
                let end = &sound[RATE * 5 / 2..];
                // Close enough is less than a half step away.
                let near = (-40..=40).map(|step| strength(end, wanted * (1.0 + step as f32 / 1000.0)));
                let clean = near.fold(0.0, f32::max) / loudness(end);
                assert!(clean > 0.5, "{voice:?} from {start} Hz: only {clean} is near {wanted} Hz");
            }
        }
    }

    /// How much of the sound is not a clean wave: hiss, buzz and wobble.
    fn fuzz(sound: &[f32]) -> f32 {
        let (start, size) = (RATE / 2, RATE / 10);
        let one = &sound[start..start + size];
        let likeness = |length: usize| {
            let other = &sound[start + length..start + length + size];
            one.iter().zip(other).map(|(a, b)| a * b).sum::<f32>() / (loudness(one) * loudness(other) * size as f32)
        };
        1.0 - (100..500).map(likeness).fold(0.0, f32::max)
    }

    /// The first women hissed and buzzed, and High did not.
    #[test]
    fn women_are_as_clean_as_high() {
        for start in [100.0, 130.0, 170.0] {
            let voice = talk(|_| start, 700.0, 1.0);
            let made = |voice_name, pitch| {
                let mut sound = voice.clone();
                change(&mut sound, voice_name, pitch);
                fuzz(&sound)
            };
            let high = made(Voice::Plain, 9);
            for voice_name in [Voice::Egirl, Voice::Goth, Voice::Mommy] {
                let fuzz = made(voice_name, 0);
                println!("{voice_name:?} from {start} Hz: {fuzz}, High: {high}");
                assert!(fuzz < high + 0.03, "{voice_name:?} from {start} Hz: {fuzz}, High: {high}");
            }
        }
    }

    #[test]
    fn women_are_not_late() {
        for voice in [Voice::Egirl, Voice::Goth, Voice::Mommy] {
            let mut sound = vec![0.0; RATE / 2];
            sound.extend(sing(120.0, 0.5));
            change(&mut sound, voice, 0);
            let first = sound.iter().position(|sample| sample.abs() > 0.05).unwrap() - RATE / 2;
            assert!(first < RATE / 40, "{voice:?}: {} ms", first * 1000 / RATE);
        }
    }
    #[test]
    fn silence_stays_silent_and_pitch_can_change_while_you_talk() {
        for voice in [Voice::Monster, Voice::Cave, Voice::Egirl, Voice::Goth, Voice::Mommy] {
            let mut changer = Changer::new();
            let mut silence = vec![0.0; 9600];
            changer.change(&mut silence, voice, 12);
            assert!(silence.iter().all(|sample| *sample == 0.0));
            for pitch in (-12..=12).chain([12, -12, 0, -12, 12, 127, -128]) {
                let mut sound = sing(130.0, 0.05);
                changer.change(&mut sound, voice, pitch);
                assert!(sound.iter().all(|sample| sample.is_finite() && sample.abs() < 2.5));
            }
        }
    }

    #[test]
    fn loud_sound_is_softened() {
        assert_eq!(soften(0.5), 0.5);
        assert_eq!(soften(-0.79), -0.79);
        assert!(soften(3.0) <= 1.0 && soften(3.0) > 0.95 && soften(-3.0) >= -1.0);
    }

    /// The slowest part must be far faster than real time, also on a slow PC.
    #[test]
    fn fast_enough() {
        for voice in [Voice::Cave, Voice::Goth] {
            let mut sound = sing(100.0, 1.0);
            let start = std::time::Instant::now();
            change(&mut sound, voice, 12);
            assert!(start.elapsed().as_millis() < 500, "{voice:?}: {:?} for one second of sound", start.elapsed());
        }
    }

    /// Changes your own recordings, to hear or measure the voices without a mic. Put files with raw sound
    /// (FFmpeg: `-ac 1 -ar 48000 -f f32le name.raw`) in a folder and name it in ARMORI_HUB_SPEECH.
    #[test]
    #[ignore]
    fn change_recordings() {
        let folder = std::path::PathBuf::from(std::env::var_os("ARMORI_HUB_SPEECH").expect("no folder in ARMORI_HUB_SPEECH"));
        for (name, voice) in [("egirl", Voice::Egirl), ("goth", Voice::Goth), ("mommy", Voice::Mommy)] {
            for file in std::fs::read_dir(&folder).unwrap().flatten().map(|file| file.path()) {
                if file.extension().is_none_or(|ending| ending != "raw") {
                    continue;
                }
                let bytes = std::fs::read(&file).unwrap();
                let mut sound: Vec<f32> = bytes.chunks_exact(4).map(|part| f32::from_le_bytes(part.try_into().unwrap())).collect();
                change(&mut sound, voice, 0);
                let bytes: Vec<u8> = sound.iter().flat_map(|sample| soften(*sample).to_le_bytes()).collect();
                std::fs::write(file.with_extension(format!("{name}.changed")), bytes).unwrap();
            }
        }
    }
}
