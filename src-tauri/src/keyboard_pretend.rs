//! A pretend keyboard for the tests. It answers like the software in a real one (QMK) does.
//! `check-app.ps1 -Keyboard` gives the app a file in place of a keyboard: what the file says is what is set on it,
//! and taking the file away unplugs it.

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};

use crate::keyboard::{split_macros, Contents, Lights, Report, Wire, COLS, KEYS, LIGHTS, REFUSED};

pub fn file() -> Option<PathBuf> {
    std::env::var_os("ARMORI_HUB_KEYBOARD").map(PathBuf::from)
}

pub struct Pretend {
    now: Contents,
    /// The keys it came with.
    first: Contents,
    macros: Vec<u8>,
    lights: Lights,
    answers: VecDeque<Report>,
    file: Option<PathBuf>,
}

impl Pretend {
    pub fn new(contents: Contents) -> Pretend {
        let mut macros: Vec<u8> = contents.macros.iter().flat_map(|one| one.iter().copied().chain([0])).collect();
        macros.resize(contents.macro_room, 0);
        let lights = contents.lights.expect("the pretend keyboard has lights");
        Pretend { now: contents.clone(), first: contents, macros, lights, answers: VecDeque::new(), file: None }
    }

    pub fn open(file: &Path) -> Option<Pretend> {
        let contents = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        Some(Pretend { file: Some(file.into()), ..Pretend::new(contents) })
    }

    pub fn product(&self) -> u16 {
        self.now.product
    }

    #[cfg(test)]
    pub fn contents(&self) -> &Contents {
        &self.now
    }

    /// Changes the question into its answer.
    fn answer(&mut self, report: &mut Report) {
        let at = u16::from_be_bytes([report[1], report[2]]) as usize;
        let size = report[3] as usize;
        let layer = report[1] as usize;
        match report[0] {
            0x01 => report[1..3].copy_from_slice(&[0, 12]),
            0x05 => {
                let key = report[2] as usize * COLS + report[3] as usize;
                self.now.layers[layer][key] = u16::from_be_bytes([report[4], report[5]]);
            }
            0x06 => {
                self.now.layers.clone_from(&self.first.layers);
                self.now.knob.clone_from(&self.first.knob);
            }
            0x07 if report[1] == LIGHTS => match report[2] {
                1 => self.lights.brightness = report[3],
                2 => self.lights.effect = report[3],
                3 => self.lights.speed = report[3],
                _ => (self.lights.hue, self.lights.saturation) = (report[3], report[4]),
            },
            0x08 if report[1] == LIGHTS => match report[2] {
                1 => report[3] = self.lights.brightness,
                2 => report[3] = self.lights.effect,
                3 => report[3] = self.lights.speed,
                _ => (report[3], report[4]) = (self.lights.hue, self.lights.saturation),
            },
            0x09 if report[1] == LIGHTS => self.now.lights = Some(self.lights),
            0x0a | 0x0b => panic!("the app must never erase the keyboard or start its update mode"),
            0x0c => report[1] = self.now.macros.len() as u8,
            0x0d => report[1..3].copy_from_slice(&(self.macros.len() as u16).to_be_bytes()),
            0x0e => report[4..4 + size].copy_from_slice(&self.macros[at..at + size]),
            0x0f => self.macros[at..at + size].copy_from_slice(&report[4..4 + size]),
            0x10 => self.macros.fill(0),
            0x11 => report[1] = self.now.layers.len() as u8,
            0x12 => {
                let bytes = self.now.layers.iter().flatten().flat_map(|code| code.to_be_bytes());
                for (place, byte) in report[4..4 + size].iter_mut().zip(bytes.skip(at)) {
                    *place = byte;
                }
            }
            0x14 => report[4..6].copy_from_slice(&self.now.knob[layer][size].to_be_bytes()), // here byte 3 is the way it turns
            0x15 => self.now.knob[layer][report[3] as usize] = u16::from_be_bytes([report[4], report[5]]),
            _ => report[0] = REFUSED,
        }
        if self.macros.last() == Some(&0) {
            self.now.macros = split_macros(&self.macros, self.now.macros.len());
        }
    }
}

impl Wire for Pretend {
    fn send(&mut self, question: &Report) -> Result<(), String> {
        if self.file.as_ref().is_some_and(|file| !file.exists()) {
            return Err(crate::keyboard::MISSING.into());
        }
        assert!(self.now.layers.iter().all(|layer| layer.len() == KEYS));
        let mut report = *question;
        self.answer(&mut report);
        self.answers.push_back(report);
        let changes = matches!(question[0], 0x05 | 0x06 | 0x09 | 0x0f | 0x10 | 0x15);
        if let (Some(file), true) = (&self.file, changes) {
            let text = serde_json::to_vec(&self.now).map_err(|error| error.to_string())?;
            fs::write(file, text).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    fn receive(&mut self, _wait_ms: i32) -> Result<Option<Report>, String> {
        Ok(self.answers.pop_front())
    }
}
