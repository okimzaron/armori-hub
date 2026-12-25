//! Talks to the RK R75 keyboard. It understands VIA, the language that usevia.app uses too:
//! questions of 32 bytes over USB, and each answer starts with a copy of its question.
//! This only changes settings. The command that starts the keyboard's update mode is not here on purpose.

use std::ffi::CString;
use std::ops::RangeInclusive;

use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};

use crate::keyboard_pretend::{self, Pretend};

pub const ROWS: usize = 6;
pub const COLS: usize = 15;
pub const KEYS: usize = ROWS * COLS;

const ROYAL_KLUDGE: u16 = 0x342d;
/// The wired R75 (UK, US) and the wireless one with its receiver.
const KNOWN: [u16; 4] = [0xe483, 0xe484, 0xe485, 0xe487];
/// Where VIA listens. The normal typing part of the keyboard has other numbers.
const VIA_PAGE: (u16, u16) = (0xff60, 0x61);
const VIA_VERSIONS: RangeInclusive<u16> = 12..=13;

pub const LONGEST: usize = 32;
/// An answer with data has 4 bytes in front of it.
const CHUNK: usize = LONGEST - 4;
pub type Report = [u8; LONGEST];

const VERSION: u8 = 0x01;
const SET_KEY: u8 = 0x05;
const RESET_KEYS: u8 = 0x06;
const SET_LIGHT: u8 = 0x07;
const GET_LIGHT: u8 = 0x08;
const SAVE_LIGHTS: u8 = 0x09;
const MACRO_COUNT: u8 = 0x0c;
const MACRO_ROOM: u8 = 0x0d;
const READ_MACROS: u8 = 0x0e;
const WRITE_MACROS: u8 = 0x0f;
const CLEAR_MACROS: u8 = 0x10;
const LAYER_COUNT: u8 = 0x11;
const READ_KEYS: u8 = 0x12;
const GET_KNOB: u8 = 0x14;
const SET_KNOB: u8 = 0x15;
pub const REFUSED: u8 = 0xff;

/// The lights of single keys, in VIA's list of things that can be set.
pub const LIGHTS: u8 = 3;
const BRIGHTNESS: u8 = 1;
const EFFECT: u8 = 2;
const SPEED: u8 = 3;
const COLOR: u8 = 4;

const ASLEEP: &str = "The keyboard does not answer. Press a key on it, and close usevia.app if it is open.";
pub const MISSING: &str = "I can't find the keyboard. Plug it in with its cable.";

/// Everything that is set on the keyboard. A saved copy is the same thing in a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contents {
    pub product: u16,
    /// For every layer the key codes, row after row.
    pub layers: Vec<Vec<u16>>,
    /// For every layer the two ways to turn the knob. Empty when the keyboard can't change it.
    pub knob: Vec<[u16; 2]>,
    pub macros: Vec<Vec<u8>>,
    /// How many bytes all macros can have together.
    pub macro_room: usize,
    pub lights: Option<Lights>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lights {
    pub brightness: u8,
    pub effect: u8,
    pub speed: u8,
    pub hue: u8,
    pub saturation: u8,
}

/// A keyboard that is plugged in, not opened yet.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub id: String,
    pub product: u16,
}

/// Carries questions to the keyboard and answers back.
pub trait Wire: Send {
    fn send(&mut self, question: &Report) -> Result<(), String>;
    fn receive(&mut self, wait_ms: i32) -> Result<Option<Report>, String>;
}

impl Wire for HidDevice {
    fn send(&mut self, question: &Report) -> Result<(), String> {
        let mut bytes = [0; LONGEST + 1]; // Windows wants a report number first, and this one has none
        bytes[1..].copy_from_slice(question);
        self.write(&bytes).map(drop).map_err(|_| MISSING.into())
    }

    fn receive(&mut self, wait_ms: i32) -> Result<Option<Report>, String> {
        let mut answer = [0; LONGEST];
        match self.read_timeout(&mut answer, wait_ms) {
            Ok(0) => Ok(None),
            Ok(_) => Ok(Some(answer)),
            Err(_) => Err(MISSING.into()),
        }
    }
}

/// All keyboards of this brand that VIA can change. The R75 comes first.
pub fn find() -> Vec<Found> {
    if let Some(file) = keyboard_pretend::file() {
        return Pretend::open(&file).map(|pretend| Found { id: "pretend".into(), product: pretend.product() }).into_iter().collect();
    }
    let Ok(windows) = HidApi::new() else { return Vec::new() };
    let mut found: Vec<_> = windows
        .device_list()
        .filter(|device| device.vendor_id() == ROYAL_KLUDGE && (device.usage_page(), device.usage()) == VIA_PAGE)
        .map(|device| Found { id: device.path().to_string_lossy().into_owned(), product: device.product_id() })
        .collect();
    found.sort_by_key(|device| !KNOWN.contains(&device.product));
    found
}

pub struct Keyboard {
    wire: Box<dyn Wire>,
    product: u16,
    lights: Option<Lights>,
}

impl Keyboard {
    /// Opens the first keyboard that answers. A receiver stays plugged in while the keyboard hangs on its cable, and is silent then.
    pub fn connect(found: &[Found]) -> Result<Keyboard, String> {
        let mut problem = MISSING.to_string();
        for device in found {
            let wire: Result<Box<dyn Wire>, String> = match keyboard_pretend::file() {
                Some(file) => Pretend::open(&file).map(|pretend| Box::new(pretend) as _).ok_or(MISSING.into()),
                None => open(&device.id),
            };
            match wire.and_then(|wire| Keyboard::start(wire, device.product)) {
                Ok(keyboard) => return Ok(keyboard),
                Err(error) => problem = error,
            }
        }
        Err(problem)
    }

    pub fn start(wire: Box<dyn Wire>, product: u16) -> Result<Keyboard, String> {
        let mut keyboard = Keyboard { wire, product, lights: None };
        let answer = keyboard.ask(&[VERSION], 1)?;
        if !VIA_VERSIONS.contains(&number(&answer[1..])) {
            return Err("The software in this keyboard is a version that Armori Hub doesn't know, so it leaves it alone. usevia.app may work.".into());
        }
        Ok(keyboard)
    }

    /// Asks one thing. `same` is how many bytes of the question the answer must repeat, so a late answer to an older question is never used.
    /// Asking again is safe: every question here has the same result the second time.
    fn ask(&mut self, question: &[u8], same: usize) -> Result<Report, String> {
        let (tries, wait_ms) = match question[0] {
            RESET_KEYS | CLEAR_MACROS => (1, 8000), // these write a lot at once
            _ => (3, 700),
        };
        let mut report = [0; LONGEST];
        report[..question.len()].copy_from_slice(question);
        while self.wire.receive(0)?.is_some() {}
        for _ in 0..tries {
            self.wire.send(&report)?;
            while let Some(answer) = self.wire.receive(wait_ms)? {
                if answer[1..same] != report[1..same] {
                    continue;
                }
                if answer[0] == report[0] {
                    return Ok(answer);
                }
                if answer[0] == REFUSED {
                    return Err("The keyboard can't do that.".into());
                }
            }
        }
        Err(ASLEEP.into())
    }

    /// Asks for something and expects the answer to repeat all of it.
    fn tell(&mut self, question: &[u8]) -> Result<(), String> {
        self.ask(question, question.len()).map(drop)
    }

    pub fn read(&mut self) -> Result<Contents, String> {
        let layers = self.ask(&[LAYER_COUNT], 1)?[1] as usize;
        let bytes = self.read_bytes(READ_KEYS, layers * KEYS * 2, |_| false)?;
        let codes: Vec<u16> = bytes.chunks_exact(2).map(number).collect();
        let knob = (0..layers as u8).map(|layer| Ok([self.knob(layer, 0)?, self.knob(layer, 1)?])).collect::<Result<_, String>>();

        let count = self.ask(&[MACRO_COUNT], 1)?[1] as usize;
        let macro_room = number(&self.ask(&[MACRO_ROOM], 1)?[1..]) as usize;
        let ends = |bytes: &[u8]| bytes.iter().filter(|byte| **byte == 0).count();
        let bytes = self.read_bytes(READ_MACROS, macro_room, |bytes| ends(bytes) >= count)?;
        self.lights = self.read_lights().ok();
        Ok(Contents {
            product: self.product,
            layers: codes.chunks_exact(KEYS).map(<[u16]>::to_vec).collect(),
            knob: knob.unwrap_or_default(),
            macros: split_macros(&bytes, count),
            macro_room,
            lights: self.lights,
        })
    }

    /// Reads a long list piece by piece, until its end or until `enough`.
    fn read_bytes(&mut self, command: u8, length: usize, enough: impl Fn(&[u8]) -> bool) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::with_capacity(length);
        while bytes.len() < length && !enough(&bytes) {
            let size = CHUNK.min(length - bytes.len());
            let [high, low] = (bytes.len() as u16).to_be_bytes();
            let answer = self.ask(&[command, high, low, size as u8], 4)?;
            bytes.extend_from_slice(&answer[4..4 + size]);
        }
        Ok(bytes)
    }

    fn knob(&mut self, layer: u8, way: u8) -> Result<u16, String> {
        Ok(number(&self.ask(&[GET_KNOB, layer, 0, way], 4)?[4..]))
    }

    fn read_lights(&mut self) -> Result<Lights, String> {
        let mut get = |what| self.ask(&[GET_LIGHT, LIGHTS, what], 3).map(|answer| (answer[3], answer[4]));
        let (hue, saturation) = get(COLOR)?;
        Ok(Lights { brightness: get(BRIGHTNESS)?.0, effect: get(EFFECT)?.0, speed: get(SPEED)?.0, hue, saturation })
    }

    pub fn set_key(&mut self, layer: u8, row: u8, col: u8, code: u16) -> Result<(), String> {
        check_code(code)?;
        let layers = self.ask(&[LAYER_COUNT], 1)?[1];
        if layer >= layers || row as usize >= ROWS || col as usize >= COLS {
            return Err("The keyboard has no such key.".into());
        }
        let [high, low] = code.to_be_bytes();
        self.tell(&[SET_KEY, layer, row, col, high, low])
    }

    pub fn set_knob(&mut self, layer: u8, way: u8, code: u16) -> Result<(), String> {
        check_code(code)?;
        let [high, low] = code.to_be_bytes();
        self.tell(&[SET_KNOB, layer, 0, way.min(1), high, low])
    }

    /// Back to the keys the keyboard came with. Macros and lights stay.
    pub fn reset_keys(&mut self) -> Result<(), String> {
        self.tell(&[RESET_KEYS])
    }

    /// Shows new lights right away. Without `save_lights` they are gone when the keyboard loses power.
    pub fn set_lights(&mut self, new: Lights) -> Result<(), String> {
        let old = self.lights;
        let differs = |part: fn(&Lights) -> (u8, u8)| old.is_none_or(|old| part(&old) != part(&new));
        for (what, part) in [
            (BRIGHTNESS, (|all| (all.brightness, 0)) as fn(&Lights) -> (u8, u8)),
            (EFFECT, |all| (all.effect, 0)),
            (SPEED, |all| (all.speed, 0)),
            (COLOR, |all| (all.hue, all.saturation)),
        ] {
            if differs(part) {
                let (first, second) = part(&new);
                self.ask(&[SET_LIGHT, LIGHTS, what, first, second], 3)?;
            }
        }
        self.lights = Some(new);
        Ok(())
    }

    pub fn save_lights(&mut self) -> Result<(), String> {
        self.tell(&[SAVE_LIGHTS, LIGHTS])
    }

    pub fn set_macros(&mut self, macros: &[Vec<u8>]) -> Result<(), String> {
        let count = self.ask(&[MACRO_COUNT], 1)?[1] as usize;
        let room = number(&self.ask(&[MACRO_ROOM], 1)?[1..]) as usize;
        if macros.len() != count || macros.iter().flatten().any(|byte| *byte == 0) {
            return Err("These macros don't fit this keyboard.".into());
        }
        let bytes: Vec<u8> = macros.iter().flat_map(|one| one.iter().copied().chain([0])).collect();
        if bytes.len() > room {
            return Err("These macros are too long for the keyboard. Make one shorter.".into());
        }
        self.tell(&[CLEAR_MACROS])?;
        // While its last byte is not 0, the keyboard plays no macro. So a half written one never runs.
        let [high, low] = (room as u16 - 1).to_be_bytes();
        self.tell(&[WRITE_MACROS, high, low, 1, 0xff])?;
        for (index, piece) in bytes.chunks(CHUNK).enumerate() {
            let [high, low] = ((index * CHUNK) as u16).to_be_bytes();
            self.tell(&[&[WRITE_MACROS, high, low, piece.len() as u8], piece].concat())?;
        }
        self.tell(&[WRITE_MACROS, high, low, 1, 0])
    }

    /// Puts a saved copy back. Only things that differ are written. Gives back how many keys it changed.
    pub fn restore(&mut self, copy: &Contents) -> Result<usize, String> {
        let now = self.read()?;
        let shape = |all: &Contents| (all.layers.iter().map(Vec::len).collect::<Vec<_>>(), all.knob.len(), all.macros.len());
        if shape(copy) != shape(&now) {
            return Err("That copy is from another kind of keyboard.".into());
        }
        let mut changed = 0;
        for (layer, (new, old)) in copy.layers.iter().zip(&now.layers).enumerate() {
            for (at, (new, old)) in new.iter().zip(old).enumerate() {
                if new != old && check_code(*new).is_ok() {
                    self.set_key(layer as u8, (at / COLS) as u8, (at % COLS) as u8, *new)?;
                    changed += 1;
                }
            }
        }
        for (layer, (new, old)) in copy.knob.iter().zip(&now.knob).enumerate() {
            for way in 0..2 {
                if new[way] != old[way] && check_code(new[way]).is_ok() {
                    self.set_knob(layer as u8, way as u8, new[way])?;
                    changed += 1;
                }
            }
        }
        if copy.macros != now.macros {
            self.set_macros(&copy.macros)?;
        }
        if let (Some(new), true) = (copy.lights, copy.lights != now.lights) {
            self.set_lights(new)?;
            self.save_lights()?;
        }
        Ok(changed)
    }
}

fn open(id: &str) -> Result<Box<dyn Wire>, String> {
    let path = CString::new(id).map_err(|_| MISSING)?;
    let windows = HidApi::new().map_err(|_| MISSING)?;
    let device = windows.open_path(&path).map_err(|_| "Another app is using the keyboard. Close it first.")?;
    Ok(Box::new(device))
}

/// Keys that restart the keyboard, start its update mode or erase it are too easy to press by accident.
fn check_code(code: u16) -> Result<(), String> {
    match code {
        0x7c00..=0x7c04 => Err("That action restarts or erases the keyboard, so Armori Hub does not put it on a key. Reset all keys brings it back.".into()),
        _ => Ok(()),
    }
}

fn number(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}

/// Every macro ends with a 0.
pub fn split_macros(bytes: &[u8], count: usize) -> Vec<Vec<u8>> {
    let mut macros: Vec<_> = bytes.split(|byte| *byte == 0).take(count).map(<[u8]>::to_vec).collect();
    macros.resize(count, Vec::new());
    macros
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn contents() -> Contents {
        let mut base = vec![0u16; KEYS];
        base[0] = 0x29;
        base[1] = 0x7c00;
        Contents {
            product: 0xe484,
            layers: vec![base, vec![1; KEYS], vec![0; KEYS]],
            knob: vec![[0xaa, 0xa9], [1, 1], [0, 0]],
            macros: vec![b"hi".to_vec(), Vec::new(), vec![1, 1, 0x28], Vec::new()],
            macro_room: 100,
            lights: Some(Lights { brightness: 200, effect: 5, speed: 128, hue: 10, saturation: 255 }),
        }
    }

    /// Keeps a second hand on the pretend keyboard, and can be slow or silent like a real one.
    #[derive(Clone)]
    struct Line {
        keyboard: Arc<Mutex<Pretend>>,
        late: Arc<Mutex<Vec<Report>>>,
        deaf: Arc<Mutex<usize>>,
        asked: Arc<Mutex<Vec<u8>>>,
    }

    impl Wire for Line {
        fn send(&mut self, question: &Report) -> Result<(), String> {
            self.asked.lock().unwrap().push(question[0]);
            let mut deaf = self.deaf.lock().unwrap();
            if *deaf > 0 {
                *deaf -= 1;
                return Ok(());
            }
            self.keyboard.lock().unwrap().send(question)
        }
        fn receive(&mut self, wait_ms: i32) -> Result<Option<Report>, String> {
            // Late answers come after the line looked empty, so just before the right one.
            if wait_ms > 0 {
                if let Some(answer) = self.late.lock().unwrap().pop() {
                    return Ok(Some(answer));
                }
            }
            self.keyboard.lock().unwrap().receive(wait_ms)
        }
    }

    fn start(contents: Contents) -> (Keyboard, Line) {
        let product = contents.product;
        let line = Line { keyboard: Arc::new(Mutex::new(Pretend::new(contents))), late: Default::default(), deaf: Default::default(), asked: Default::default() };
        (Keyboard::start(Box::new(line.clone()), product).unwrap(), line)
    }

    #[test]
    fn reads_everything() {
        let (mut keyboard, _) = start(contents());
        assert_eq!(keyboard.read().unwrap(), contents());
    }

    #[test]
    fn changes_one_key_and_the_knob() {
        let (mut keyboard, _) = start(contents());
        keyboard.set_key(1, 5, 14, 0x0106).unwrap();
        keyboard.set_knob(0, 1, 0x7704).unwrap();
        let mut wanted = contents();
        wanted.layers[1][KEYS - 1] = 0x0106;
        wanted.knob[0][1] = 0x7704;
        assert_eq!(keyboard.read().unwrap(), wanted);
    }

    #[test]
    fn never_writes_dangerous_or_missing_keys() {
        let (mut keyboard, _) = start(contents());
        assert!(keyboard.set_key(0, 0, 0, 0x7c00).is_err());
        assert!(keyboard.set_knob(0, 0, 0x7c03).is_err());
        assert!(keyboard.set_key(3, 0, 0, 4).is_err());
        assert!(keyboard.set_key(0, 6, 0, 4).is_err());
        assert!(keyboard.set_key(0, 0, 15, 4).is_err());
        assert_eq!(keyboard.read().unwrap(), contents());
    }

    #[test]
    fn macros_are_written_whole_or_not_at_all() {
        let (mut keyboard, _) = start(contents());
        let long: Vec<Vec<u8>> = vec![vec![b'a'; 60], Vec::new(), vec![b'b'; 20], b"end".to_vec()];
        keyboard.set_macros(&long).unwrap();
        assert_eq!(keyboard.read().unwrap().macros, long);
        // 96 letters and 4 ends are exactly 100 bytes.
        let full: Vec<Vec<u8>> = vec![vec![b'a'; 96], Vec::new(), Vec::new(), Vec::new()];
        keyboard.set_macros(&full).unwrap();
        assert_eq!(keyboard.read().unwrap().macros, full);
        assert!(keyboard.set_macros(&[vec![b'a'; 97], Vec::new(), Vec::new(), Vec::new()]).unwrap_err().contains("too long"));
        assert!(keyboard.set_macros(&[Vec::new()]).is_err());
        assert!(keyboard.set_macros(&[vec![1, 0], Vec::new(), Vec::new(), Vec::new()]).is_err());
        assert_eq!(keyboard.read().unwrap().macros, full);
    }

    #[test]
    fn lights_send_only_what_changed_and_stay_after_saving() {
        let (mut keyboard, line) = start(contents());
        let mut lights = keyboard.read().unwrap().lights.unwrap();
        lights.hue = 99;
        line.asked.lock().unwrap().clear();
        keyboard.set_lights(lights).unwrap();
        keyboard.save_lights().unwrap();
        assert_eq!(*line.asked.lock().unwrap(), [SET_LIGHT, SAVE_LIGHTS]);
        assert_eq!(line.keyboard.lock().unwrap().contents().lights, Some(lights));
    }

    #[test]
    fn a_copy_puts_everything_back() {
        let (mut keyboard, _) = start(contents());
        let copy = keyboard.read().unwrap();
        keyboard.set_key(0, 0, 0, 4).unwrap();
        keyboard.set_key(0, 0, 1, 5).unwrap(); // this one held the update mode, which is never written
        keyboard.set_knob(0, 0, 6).unwrap();
        keyboard.set_macros(&vec![Vec::new(); 4]).unwrap();
        keyboard.set_lights(Lights { brightness: 0, effect: 0, speed: 0, hue: 0, saturation: 0 }).unwrap();
        assert_eq!(keyboard.restore(&copy).unwrap(), 2);
        let mut wanted = copy.clone();
        wanted.layers[0][1] = 5;
        assert_eq!(keyboard.read().unwrap(), wanted);
        assert_eq!(keyboard.restore(&wanted).unwrap(), 0);
        let mut other = copy;
        other.layers.pop();
        assert!(keyboard.restore(&other).unwrap_err().contains("another kind"));
    }

    #[test]
    fn a_reset_brings_back_the_first_keys() {
        let (mut keyboard, _) = start(contents());
        keyboard.set_key(0, 0, 0, 4).unwrap();
        keyboard.set_knob(0, 0, 6).unwrap();
        keyboard.reset_keys().unwrap();
        assert_eq!(keyboard.read().unwrap(), contents());
    }

    #[test]
    fn late_answers_are_not_mixed_up_and_lost_ones_are_asked_again() {
        let (mut keyboard, line) = start(contents());
        let mut late = [0; LONGEST];
        late[..6].copy_from_slice(&[GET_KNOB, 1, 0, 0, 0x55, 0x55]);
        line.late.lock().unwrap().push(late);
        assert_eq!(keyboard.knob(0, 0).unwrap(), 0xaa);
        *line.deaf.lock().unwrap() = 2;
        assert_eq!(keyboard.knob(0, 1).unwrap(), 0xa9);
        *line.deaf.lock().unwrap() = 3;
        assert_eq!(keyboard.knob(0, 1).unwrap_err(), ASLEEP);
    }
}
