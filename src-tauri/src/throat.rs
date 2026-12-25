//! Changes how high a voice is and how big the throat behind it sounds, each on its own.
//! Turning only the pitch up makes the throat tiny too, and that is what a chipmunk sounds like.
//!
//! While you talk, your voice repeats a small wave over and over. This cuts those waves out one by one.
//! Putting them closer together makes the voice higher. Playing each one faster makes the throat smaller.

use crate::sound::RATE;

const RING: usize = 8192;
/// The highest and lowest voice it looks for: 500 and 65 waves a second.
const WAVES: std::ops::RangeInclusive<usize> = RATE / 500..=RATE / 65;
/// The search for the wave length uses every 4th sample first, because that is 16 times less work.
const ROUGH: usize = 4;
const LOOK: usize = 480; // looks for the wave length again every 10 ms
const COMPARE: usize = 1200; // 25 ms
/// Sounds like "s" have no waves. They are cut into pieces of 5 ms.
const PIECE: f32 = 240.0;

/// One wave while it plays. It fades in up to its middle and then out again.
struct Piece {
    /// Where its middle is in the sound that came in.
    middle: f32,
    /// How far it still is from there. Starts below 0.
    at: f32,
    half: f32,
    loudness: f32,
}

pub struct Throat {
    ring: [f32; RING],
    /// Runs from `RING` to twice that, so places in the ring stay small numbers.
    written: usize,
    /// How long one wave of the voice is now. Nothing: no voice, or a sound like "s".
    wave: Option<f32>,
    /// How high you talk most of the time, in octaves above 1 wave a second. It keeps learning.
    usual: f32,
    heard: f32,
    /// The middle of the last wave that was cut out.
    middle: f32,
    until_look: usize,
    until_next: f32,
    pieces: Vec<Piece>,
}

impl Throat {
    pub fn new() -> Throat {
        let pieces = Vec::with_capacity(16);
        Throat { ring: [0.0; RING], written: RING, wave: None, usual: 120f32.log2(), heard: 0.0, middle: RING as f32, until_look: LOOK, until_next: 0.0, pieces }
    }

    /// `higher` 2 is twice as high. `smaller` 1.2 is about a woman's throat, made from a man's.
    pub fn change(&mut self, sound: &mut [f32], higher: f32, smaller: f32) {
        for sample in sound {
            self.write(*sample);
            self.until_look -= 1;
            if self.until_look == 0 {
                self.until_look = LOOK;
                self.wave = self.find_wave();
                self.learn();
            }
            self.until_next -= 1.0;
            if self.until_next <= 0.0 {
                self.cut(higher, smaller);
            }
            *sample = 0.0;
            let mut pieces = std::mem::take(&mut self.pieces);
            for piece in &mut pieces {
                let fade = 0.5 + 0.5 * (piece.at / piece.half * std::f32::consts::PI).cos();
                *sample += self.read(piece.middle + piece.at) * fade * piece.loudness;
                piece.at += smaller;
            }
            pieces.retain(|piece| piece.at < piece.half);
            self.pieces = pieces;
        }
    }

    /// How many times higher you must get to talk at `pitch` waves a second.
    /// `lively` above 1 makes your ups and downs bigger, and below 1 flatter.
    pub fn way_to(&self, pitch: f32, lively: f32) -> f32 {
        let now = self.wave.map_or(0.0, |wave| self.octaves(wave) - self.usual);
        (pitch.log2() - self.usual + now.clamp(-0.6, 0.6) * (lively - 1.0)).exp2().clamp(0.5, 4.0)
    }

    fn octaves(&self, wave: f32) -> f32 {
        (RATE as f32 / wave).log2()
    }

    /// Quick in the first second of your voice, then slowly, so one loud laugh changes nothing.
    fn learn(&mut self) {
        if let Some(wave) = self.wave {
            self.heard = (self.heard + 1.0).min(400.0);
            self.usual += (self.octaves(wave) - self.usual) / (self.heard + 10.0);
        }
    }

    fn write(&mut self, sample: f32) {
        self.written += 1;
        self.ring[self.written % RING] = sample;
        if self.written == RING * 2 {
            self.written -= RING;
            self.middle -= RING as f32;
            self.pieces.iter_mut().for_each(|piece| piece.middle -= RING as f32);
        }
    }

    /// Starts the next piece, and plans when the one after it comes.
    fn cut(&mut self, higher: f32, smaller: f32) {
        let now = self.written as f32;
        let (half, step) = match self.wave {
            Some(wave) => {
                // One wave further, as long as all of that wave was heard already.
                let newest = now - wave * 0.6;
                if self.middle < now - wave * 4.0 {
                    self.middle = newest - wave;
                }
                while self.middle + wave <= newest {
                    self.middle = self.loudest_near(self.middle + wave, wave);
                }
                (wave, wave / higher)
            }
            None => {
                self.middle = now - PIECE;
                (PIECE, PIECE / smaller)
            }
        };
        // More pieces at once would be louder.
        let loudness = (step * smaller / half).sqrt().min(1.0);
        self.pieces.push(Piece { middle: self.middle, at: -half, half, loudness });
        self.until_next += step;
    }

    /// Each wave starts with a small bang in the throat. The cut is right only with that bang in the middle.
    fn loudest_near(&self, place: f32, wave: f32) -> f32 {
        let (reach, before, after) = ((wave * 0.12) as usize, (wave * 0.1) as usize, (wave * 0.25) as usize);
        let start = place as usize - reach;
        let power = |place: usize| self.ring[place % RING].powi(2);
        let mut sum: f32 = (start - before..start + after).map(power).sum();
        let mut best = (sum, start);
        for place in start..start + reach * 2 {
            sum += power(place + after) - power(place - before);
            if sum > best.0 {
                best = (sum, place + 1);
            }
        }
        // Only goes there slowly, or else the voice would tremble.
        place + (best.1 as f32 - place) * 0.2
    }

    /// How long one wave is: the distance at which the sound looks the most like itself.
    fn find_wave(&self) -> Option<f32> {
        let rough: Vec<f32> = (0..(COMPARE + WAVES.end()) / ROUGH + 1)
            .map(|index| (0..ROUGH).map(|part| self.ring[(self.written - index * ROUGH - part) % RING]).sum())
            .collect();
        let size = COMPARE / ROUGH;
        let power: f32 = rough[..size].iter().map(|sample| sample * sample).sum();
        if power < 1e-5 {
            return None; // silence
        }
        let lengths = WAVES.start() / ROUGH..WAVES.end() / ROUGH;
        let same: Vec<f32> = lengths.clone().map(|length| likeness(&rough[..size], &rough[length..length + size])).collect();
        let best = same.iter().copied().fold(0.0, f32::max);
        if best < 0.6 {
            return None;
        }
        // Two waves look as much alike as one, so the first good one counts.
        let top = |index: usize| same[index] >= same[index - 1] && same[index] >= same[index + 1];
        let first = (1..same.len() - 1).find(|index| same[*index] > best * 0.9 && top(*index))?;
        // Then exactly, between the samples: the top of a curve through the best one and its neighbors.
        let [left, middle, right] = [same[first - 1], same[first], same[first + 1]];
        let between = 0.5 * (left - right) / (left - 2.0 * middle + right).min(-1e-6);
        Some(((lengths.start + first) as f32 + between.clamp(-0.5, 0.5)) * ROUGH as f32)
    }

    /// The sound between two samples, on a smooth curve through the four around it.
    fn read(&self, place: f32) -> f32 {
        let whole = place as usize;
        let part = place - whole as f32;
        let [a, b, c, d] = [whole - 1, whole, whole + 1, whole + 2].map(|place| self.ring[place % RING]);
        b + part * 0.5 * (c - a + part * (2.0 * a - 5.0 * b + 4.0 * c - d + part * (d - a + 3.0 * (b - c))))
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
mod tests {
    use super::*;
    use crate::effects::tests::{loudness, strength};
    use std::f32::consts::TAU;

    /// A buzz through a throat with one resonance: a simple but fair voice.
    fn talk(pitch: f32, resonance: f32, seconds: f32) -> Vec<f32> {
        let (mut phase, mut before, mut result) = (0.0, [0.0f32; 2], Vec::new());
        let narrow = (-std::f32::consts::PI * 90.0 / RATE as f32).exp();
        let turn = 2.0 * narrow * (resonance * TAU / RATE as f32).cos();
        for _ in 0..(RATE as f32 * seconds) as usize {
            phase += pitch / RATE as f32;
            let bang = if phase >= 1.0 { 1.0 } else { 0.0 };
            phase = phase.fract();
            let new = bang * 0.2 + turn * before[0] - narrow * narrow * before[1];
            before = [new, before[0]];
            result.push(new);
        }
        result
    }

    fn change(sound: &mut [f32], higher: f32, smaller: f32) {
        let mut throat = Throat::new();
        sound.chunks_mut(480).for_each(|bit| throat.change(bit, higher, smaller));
    }

    #[test]
    fn pitch_and_throat_move_on_their_own() {
        for pitch in [85.0, 120.0, 190.0] {
            for (higher, smaller) in [(1.0, 1.0), (1.4, 1.12), (1.6, 1.17), (2.0, 1.2), (0.8, 1.0)] {
                let mut sound = talk(pitch, 1000.0, 1.0);
                let before = sound.clone();
                change(&mut sound, higher, smaller);
                let sound = &sound[RATE / 4..];
                let at = |part: usize| strength(sound, pitch * higher * part as f32);
                // Between the overtones there is nothing, so the pitch is right and clean.
                let between = (1..12).map(|part| strength(sound, pitch * higher * (part as f32 + 0.5))).fold(0.0, f32::max);
                let loudest = (1..40).max_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap();
                assert!(between < at(loudest) * 0.15, "{pitch} Hz x{higher}: {between} between {}", at(loudest));
                let resonance = pitch * higher * loudest as f32;
                let off = (resonance - 1000.0 * smaller).abs();
                assert!(off < pitch * higher * 0.75, "{pitch} Hz x{higher}, throat {smaller}: resonance at {resonance}");
                let ratio = loudness(sound) / loudness(&before[RATE / 4..]);
                assert!((0.7..1.4).contains(&ratio), "{pitch} Hz x{higher}, throat {smaller}: loudness times {ratio}");
            }
        }
    }

    #[test]
    fn it_is_never_far_behind() {
        for pitch in [90.0, 200.0] {
            let mut sound = vec![0.0; RATE / 2];
            sound.extend(talk(pitch, 700.0, 0.5));
            change(&mut sound, 1.6, 1.17);
            let start = sound.iter().position(|sample| sample.abs() > 0.02).unwrap();
            let late = (start as f32 / RATE as f32 - 0.5) * 1000.0;
            assert!((0.0..25.0).contains(&late), "{pitch} Hz comes out {late} ms late");
        }
    }

    #[test]
    fn a_hiss_stays_a_hiss() {
        let mut dice = 1u32;
        let mut sound: Vec<f32> = (0..RATE)
            .map(|_| {
                dice = dice.wrapping_mul(1664525).wrapping_add(1013904223);
                dice as f32 / u32::MAX as f32 * 0.4 - 0.2
            })
            .collect();
        let before = loudness(&sound);
        change(&mut sound, 2.0, 1.2);
        let ratio = loudness(&sound[4800..]) / before;
        assert!((0.6..1.3).contains(&ratio), "loudness times {ratio}");
    }
}
