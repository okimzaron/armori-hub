//! Makes the throat behind a voice sound smaller or bigger, without touching the pitch.
//! Turning only the pitch up makes the throat tiny too, and that is what a chipmunk sounds like.
//!
//! A throat makes some sounds louder and others softer. That shape is what you hear as "aah" or "ooh",
//! and as big or small. This measures the shape in the sound of the mic, 200 times a second. In the voice
//! that was made higher, it takes the wrong shape away and puts the right one in. It is one smooth filter,
//! so nothing is cut in pieces and nothing is added.

use std::f64::consts::TAU;

use crate::sound::RATE;

/// How exactly the shape is described. More would copy the single waves of the voice as well.
const ORDER: usize = 44;
const HEARD: usize = 1200; // measures the shape in the last 25 ms
const LOOK: usize = 240; // every 5 ms
/// The shape is looked at in this many places, from the lowest sound to the highest.
const PLACES: usize = 256;
/// Lifts the highs while it measures, or else it would only see the loud lows.
const LIFT: f64 = 0.9;

type Shape = [f64; ORDER + 1];

pub struct Throat {
    heard: [f32; HEARD],
    place: usize,
    until_look: usize,
    window: Vec<f64>,
    cos: Vec<f64>,
    /// Takes the shape of the higher voice away...
    remove: Shape,
    /// ...and this puts in the one of the wanted throat.
    add: Shape,
    gain: f64,
    came: [f64; ORDER],
    went: [f64; ORDER],
}

impl Throat {
    pub fn new() -> Throat {
        let round = |index: usize, all: usize| index as f64 * TAU / all as f64;
        let mut plain = [0.0; ORDER + 1];
        plain[0] = 1.0;
        Throat {
            heard: [0.0; HEARD],
            place: 0,
            until_look: LOOK,
            window: (0..HEARD).map(|index| 0.5 - 0.5 * round(index, HEARD).cos()).collect(),
            cos: (0..PLACES * 2).map(|index| round(index, PLACES * 2).cos()).collect(),
            remove: plain,
            add: plain,
            gain: 1.0,
            came: [0.0; ORDER],
            went: [0.0; ORDER],
        }
    }

    /// `voice` is what the mic heard, `shifted` is that voice made `higher` times higher.
    /// Gives back `shifted` with a throat that is `smaller` times smaller than the one in `voice`.
    pub fn next(&mut self, voice: f32, shifted: f32, higher: f32, smaller: f32) -> f32 {
        self.heard[self.place] = voice;
        self.place = (self.place + 1) % HEARD;
        self.until_look -= 1;
        if self.until_look == 0 {
            self.until_look = LOOK;
            self.look(f64::from(higher), f64::from(smaller));
        }
        let shifted = f64::from(shifted);
        let sum = |shape: &Shape, past: &[f64; ORDER]| shape[1..].iter().zip(past).map(|(a, b)| a * b).sum::<f64>();
        let flat = shifted + sum(&self.remove, &self.came);
        let new = flat * self.gain - sum(&self.add, &self.went);
        self.came.copy_within(..ORDER - 1, 1);
        self.came[0] = shifted;
        self.went.copy_within(..ORDER - 1, 1);
        self.went[0] = new;
        new as f32
    }

    /// Measures the throat in the voice, and gets the filter ready.
    fn look(&mut self, higher: f64, smaller: f64) {
        let mut before = 0.0;
        let sound: Vec<f64> = (0..HEARD)
            .map(|index| {
                let sample = f64::from(self.heard[(self.place + index) % HEARD]);
                let lifted = sample - LIFT * before;
                before = sample;
                lifted * self.window[index]
            })
            .collect();
        let mut alike = [0.0; ORDER + 1];
        for (lag, sum) in alike.iter_mut().enumerate() {
            *sum = sound[lag..].iter().zip(&sound).map(|(a, b)| a * b).sum();
        }
        alike[0] += 1e-7; // silence has no shape
        let (shape, _) = solve(&alike);

        // How loud the throat lets each place through, from low to high.
        let loud: Vec<f64> = (0..=PLACES)
            .map(|place| {
                let (mut real, mut other) = (0.0, 0.0);
                for (index, part) in shape.iter().enumerate() {
                    real += part * self.cos[place * index % (PLACES * 2)];
                    other += part * self.cos[(place * index + PLACES / 2 * 3) % (PLACES * 2)];
                }
                let lift = 1.0 + LIFT * LIFT - 2.0 * LIFT * self.cos[place];
                1.0 / ((real * real + other * other).max(1e-9) * lift)
            })
            .collect();
        let (remove, was) = self.stretched(&loud, higher);
        let (add, wanted) = self.stretched(&loud, smaller);
        (self.remove, self.add, self.gain) = (remove, add, (wanted / was).sqrt());
    }

    /// The same shape, but everything `times` higher.
    fn stretched(&self, loud: &[f64], times: f64) -> (Shape, f64) {
        let at = |place: usize| {
            let from = (place as f64 / times).min(PLACES as f64 - 1e-6);
            let part = from.fract();
            loud[from as usize] * (1.0 - part) + loud[from as usize + 1] * part
        };
        let new: Vec<f64> = (0..=PLACES).map(at).collect();
        let mut alike = [0.0; ORDER + 1];
        for (lag, sum) in alike.iter_mut().enumerate() {
            let middle: f64 = (1..PLACES).map(|place| new[place] * self.cos[place * lag % (PLACES * 2)]).sum();
            let ends = new[0] + new[PLACES] * if lag % 2 == 0 { 1.0 } else { -1.0 };
            *sum = (middle * 2.0 + ends) / (PLACES * 2) as f64;
        }
        solve(&alike)
    }
}

/// Finds the filter that has the shape of a sound, from how much the sound looks like itself a bit later.
/// This is the well known "Levinson-Durbin" way. The filter it finds never runs away.
/// The second number is how loud the sound is without its shape.
fn solve(alike: &Shape) -> (Shape, f64) {
    // Rounds off sharp tops, so it follows the throat and not the single waves of the voice.
    let round = |lag: usize| (-0.5 * (TAU * 60.0 * lag as f64 / RATE as f64).powi(2)).exp();
    let mut shape = [0.0; ORDER + 1];
    shape[0] = 1.0;
    // This little bit of extra keeps the filter calm, or else the sudden start of a word gives a loud pop.
    let mut left = alike[0] * 1.001;
    for size in 1..=ORDER {
        let sum: f64 = (0..size).map(|index| shape[index] * alike[size - index] * round(size - index)).sum();
        let turn = -sum / left;
        let old = shape;
        for index in 1..=size {
            shape[index] += turn * old[size - index];
        }
        left *= 1.0 - turn * turn;
    }
    (shape, left)
}

/// Learns how high somebody talks most of the time.
pub struct Usual {
    ring: [f32; PAST],
    written: usize,
    /// How often it heard each pitch, from low to high.
    times: [f32; PITCHES],
    /// All of `times` together.
    heard: f32,
    /// The pitch it works with, in octaves above 1 wave a second.
    settled: f32,
    /// How long there was no voice, in steps of `LISTEN`.
    pause: usize,
}

const PITCHES: usize = 72;
/// 24 pitches in an octave, starting at 65 waves a second.
const LOWEST: f32 = 6.02;
const STEP: f32 = 1.0 / 24.0;
const PAST: usize = 2048;
/// The highest and lowest voice it looks for: 500 and 65 waves a second.
const WAVES: std::ops::RangeInclusive<usize> = RATE / 500..=RATE / 65;
/// Looks only at every 4th sample, because that is 16 times less work.
const ROUGH: usize = 4;
const COMPARE: usize = 1200; // 25 ms
const LISTEN: usize = 480; // every 10 ms

impl Usual {
    pub fn new() -> Usual {
        Usual { ring: [0.0; PAST], written: PAST, times: [0.0; PITCHES], heard: 0.0, settled: 120f32.log2(), pause: 0 }
    }

    pub fn hear(&mut self, sample: f32) {
        self.written += 1;
        self.ring[self.written % PAST] = sample;
        if self.written % LISTEN != 0 {
            return;
        }
        let Some(wave) = self.find_wave() else {
            self.pause += 1;
            return;
        };
        let between_words = self.pause >= 5;
        self.pause = 0;
        self.learn((RATE as f32 / wave).log2());
        // A pitch that keeps moving sounds off key. So after the first half second of your voice it only
        // moves between words, and only when it was really wrong: by more than a half step.
        let usual = self.middle();
        if self.heard < 50.0 || (between_words && (usual - self.settled).abs() > 1.0 / 12.0) {
            self.settled = usual;
        }
    }

    fn learn(&mut self, pitch: f32) {
        self.times[(((pitch - LOWEST) / STEP) as usize).min(PITCHES - 1)] += 1.0;
        self.heard += 1.0;
        if self.heard > 3000.0 {
            // Half a minute of voice. What is older counts less and less, in case somebody else talks now.
            self.times.iter_mut().for_each(|times| *times /= 2.0);
            self.heard /= 2.0;
        }
    }

    /// The pitch with as much above it as below it. A loud laugh or a wrong guess changes almost nothing.
    fn middle(&self) -> f32 {
        let mut left = self.heard / 2.0;
        for (index, times) in self.times.iter().enumerate() {
            if left <= *times {
                return LOWEST + (index as f32 + left / times.max(1.0)) * STEP;
            }
            left -= times;
        }
        self.settled
    }
    /// How many times higher you must get to talk at `pitch` waves a second.
    pub fn way_to(&self, pitch: f32) -> f32 {
        (pitch.log2() - self.settled).exp2()
    }

    /// How long one wave of the voice is: the distance at which the sound looks the most like itself.
    fn find_wave(&self) -> Option<f32> {
        let rough: Vec<f32> = (0..(COMPARE + WAVES.end()) / ROUGH + 1)
            .map(|index| (0..ROUGH).map(|part| self.ring[(self.written - index * ROUGH - part) % PAST]).sum())
            .collect();
        let size = COMPARE / ROUGH;
        let power: f32 = rough[..size].iter().map(|sample| sample * sample).sum();
        if power < 0.05 {
            return None; // silence, or only the hiss of the mic
        }
        let lengths = WAVES.start() / ROUGH..WAVES.end() / ROUGH;
        let same: Vec<f32> = lengths.clone().map(|length| likeness(&rough[..size], &rough[length..length + size])).collect();
        let best = same.iter().copied().fold(0.0, f32::max);
        if best < 0.8 {
            return None; // a sound like "s"
        }
        // Two waves look as much alike as one, so the first good one counts.
        let top = |index: usize| same[index] >= same[index - 1] && same[index] >= same[index + 1];
        let first = (1..same.len() - 1).find(|index| same[*index] > best * 0.9 && top(*index))?;
        Some(((lengths.start + first) * ROUGH) as f32)
    }
}

/// 1: the same, only louder or softer. 0: nothing alike.
fn likeness(one: &[f32], other: &[f32]) -> f32 {
    let (mut same, mut first, mut second) = (0.0, 1e-9, 1e-9);
    for (a, b) in one.iter().zip(other) {
        same += a * b;
        first += a * a;
        second += b * b;
    }
    same / f32::sqrt(first * second)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::effects::tests::strength;

    /// A buzz like the one of a throat, that is loudest around `resonance`. `pitch` gets the time in seconds.
    pub fn talk(pitch: impl Fn(f32) -> f32, resonance: f32, seconds: f32) -> Vec<f32> {
        let (mut wave, mut one, mut two) = (0.0, 0.0, 0.0);
        let wide = (-std::f32::consts::PI * 150.0 / RATE as f32).exp();
        let turn = 2.0 * wide * (std::f32::consts::TAU * resonance / RATE as f32).cos();
        let sample = |index: usize| {
            wave += pitch(index as f32 / RATE as f32) / RATE as f32;
            let push = if wave >= 1.0 { 0.2 } else { 0.0 };
            wave %= 1.0;
            (one, two) = (push + turn * one - wide * wide * two, one);
            one
        };
        (0..(RATE as f32 * seconds) as usize).map(sample).collect()
    }

    #[test]
    fn a_smaller_throat_keeps_the_pitch() {
        let voice = talk(|_| 100.0, 1000.0, 1.0);
        for (smaller, wanted) in [(1.0, 1000), (1.2, 1200), (0.8, 800)] {
            let mut throat = Throat::new();
            let new: Vec<f32> = voice.iter().map(|sample| throat.next(*sample, *sample, 1.0, smaller)).collect();
            let end = &new[RATE / 2..];
            let loudest = (300..2500).step_by(50).max_by(|a, b| strength(end, *a as f32).total_cmp(&strength(end, *b as f32)));
            assert_eq!(loudest, Some(wanted), "a throat {smaller} times smaller");
        }
    }

    #[test]
    fn finds_how_high_you_talk() {
        for pitch in [80.0, 120.0, 180.0, 260.0] {
            let mut usual = Usual::new();
            talk(|_| pitch, 700.0, 0.5).into_iter().for_each(|sample| usual.hear(sample));
            let found = 200.0 / usual.way_to(200.0);
            assert!((found / pitch - 1.0).abs() < 0.03, "{found} and not {pitch}");
        }
    }

    /// It was off key when it followed every word.
    #[test]
    fn stays_in_tune_while_you_go_up_and_down() {
        let mut usual = Usual::new();
        let voice = talk(|time| 130.0 * (1.0 + 0.25 * (time * 4.0).sin()), 700.0, 5.0);
        let mut ways: Vec<f32> = voice.into_iter().map(|sample| { usual.hear(sample); usual.way_to(200.0) }).collect();
        let settled = ways.split_off(RATE);
        assert!(settled.iter().all(|way| *way == settled[0]));
    }

    #[test]
    fn learns_a_new_voice_after_a_pause() {
        let mut usual = Usual::new();
        for (pitch, seconds) in [(110.0, 2.0), (210.0, 3.0), (210.0, 0.5)] {
            let pause = std::iter::repeat_n(0.0, RATE / 5);
            talk(|_| pitch, 700.0, seconds).into_iter().chain(pause).for_each(|sample| usual.hear(sample));
        }
        assert!((usual.way_to(210.0) - 1.0).abs() < 0.03, "{}", usual.way_to(210.0));
    }
}
