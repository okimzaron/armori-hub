//! The microphone: its volume and mute in Windows, and hearing yourself.
//! Nothing is ever recorded or saved.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;

use serde::{Deserialize, Serialize};
use wasapi::{Device, DeviceEnumerator, Direction, SampleType, StreamMode, WasapiError, WaveFormat};
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};

use crate::jobs::lock;

/// What the user chose on the mic page. An empty id means the Windows default.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct MicSettings {
    pub mic: String,
    pub output: String,
    /// How loud you hear yourself, 0 to 100.
    pub loudness: u8,
    /// Like "Control+Shift+KeyM". Empty: no hotkey.
    pub hotkey: String,
    pub sounds: bool,
}

impl Default for MicSettings {
    fn default() -> Self {
        MicSettings { mic: String::new(), output: String::new(), loudness: 60, hotkey: String::new(), sounds: true }
    }
}

#[derive(Serialize)]
pub struct Named {
    id: String,
    name: String,
}

#[derive(Serialize)]
pub struct Devices {
    mics: Vec<Named>,
    outputs: Vec<Named>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MicState {
    pub id: String,
    pub name: String,
    pub volume: u8,
    pub muted: bool,
    /// The loudest sound of this moment, 0 to 1. Windows only measures while an app uses the mic.
    pub peak: f32,
}

/// Windows wants this once on every thread that touches sound.
fn use_sound() {
    thread_local!(static READY: bool = wasapi::initialize_mta().is_ok());
    READY.with(|_| {});
}

fn find(id: &str, direction: Direction) -> Result<Device, WasapiError> {
    use_sound();
    let all = DeviceEnumerator::new()?;
    if id.is_empty() {
        all.get_default_device(direction)
    } else {
        all.get_device(id)
    }
}

fn volume_of(device: &Device) -> Result<IAudioEndpointVolume, WasapiError> {
    // SAFETY: a plain COM call on a device that is alive.
    Ok(unsafe { device.as_immdevice().Activate(CLSCTX_ALL, None)? })
}

pub fn devices() -> Result<Devices, String> {
    let list = |direction| -> Result<Vec<Named>, WasapiError> {
        use_sound();
        let found = DeviceEnumerator::new()?.get_device_collection(direction)?;
        // A device can disappear while the list is read. Then it is simply not in the list.
        let named = |device: Device| Some(Named { id: device.get_id().ok()?, name: device.get_friendlyname().ok()? });
        Ok(found.into_iter().flatten().filter_map(named).collect())
    };
    Ok(Devices { mics: list(Direction::Capture).map_err(plain)?, outputs: list(Direction::Render).map_err(plain)? })
}

pub fn state(id: &str) -> Result<MicState, String> {
    let read = || -> Result<MicState, WasapiError> {
        let device = find(id, Direction::Capture)?;
        let volume = volume_of(&device)?;
        // SAFETY: plain COM calls.
        let (level, muted) = unsafe { (volume.GetMasterVolumeLevelScalar()?, volume.GetMute()?.as_bool()) };
        Ok(MicState {
            id: device.get_id()?,
            name: device.get_friendlyname()?,
            volume: (level * 100.0).round() as u8,
            muted,
            peak: device.get_audiometerinformation()?.get_peak_value()?,
        })
    };
    read().map_err(plain)
}

pub fn set_volume(id: &str, volume: u8) -> Result<(), String> {
    let level = f32::from(volume.min(100)) / 100.0;
    let write = || -> Result<(), WasapiError> {
        // SAFETY: a plain COM call.
        Ok(unsafe { volume_of(&find(id, Direction::Capture)?)?.SetMasterVolumeLevelScalar(level, std::ptr::null())? })
    };
    write().map_err(plain)
}

pub fn set_muted(id: &str, muted: bool) -> Result<(), String> {
    let write = || -> Result<(), WasapiError> {
        // SAFETY: a plain COM call.
        Ok(unsafe { volume_of(&find(id, Direction::Capture)?)?.SetMute(muted, std::ptr::null())? })
    };
    write().map_err(plain)
}

/// Says in plain words what Windows said in numbers.
fn plain(error: WasapiError) -> String {
    let code = match &error {
        WasapiError::Windows(error) => error.code().0 as u32,
        _ => return format!("The mic did not work ({error})."),
    };
    match code {
        0x8007_0005 => "Windows is blocking the mic. Open Settings > Privacy & security > Microphone and allow desktop apps.".into(),
        0x8007_0490 | 0x8889_0004 | 0x8007_0057 => "That mic or speaker is not plugged in. Pick another one.".into(),
        0x8889_000A => "Another app is using this mic or speaker all by itself. Close that app first.".into(),
        _ => format!("The mic did not work (Windows error {code:08X})."),
    }
}

/// Sends the mic to your headphones until it is dropped.
pub struct Monitor {
    stop: Arc<AtomicBool>,
    loudness: Arc<AtomicU8>,
    problem: Arc<Mutex<Option<String>>>,
    thread: Option<JoinHandle<()>>,
}

impl Monitor {
    pub fn start(settings: &MicSettings) -> Monitor {
        let stop = Arc::new(AtomicBool::new(false));
        let loudness = Arc::new(AtomicU8::new(settings.loudness));
        let problem = Arc::new(Mutex::new(None));
        let (mic, output) = (settings.mic.clone(), settings.output.clone());
        let (stopping, loud, result) = (stop.clone(), loudness.clone(), problem.clone());
        let thread = std::thread::spawn(move || {
            if let Err(error) = play_through(&mic, &output, &loud, &stopping) {
                *lock(&result) = Some(plain(error));
            }
        });
        Monitor { stop, loudness, problem, thread: Some(thread) }
    }

    pub fn set_loudness(&self, loudness: u8) {
        self.loudness.store(loudness, Ordering::Relaxed);
    }

    /// Why it stopped by itself, for example because the headphones were unplugged.
    pub fn problem(&self) -> Option<String> {
        lock(&self.problem).clone()
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

const RATE: usize = 48_000;
const FRAME: usize = 8; // two channels of 32-bit float
/// This much sound waits in the speaker, so a short hiccup is not heard.
const CUSHION: usize = RATE * 25 / 1000;
/// More than this is an echo you would notice, so the oldest sound is skipped.
const TOO_LATE: usize = RATE * 70 / 1000;

/// Copies sound from the mic to a speaker until `stop`. Windows changes both to our format.
fn play_through(mic: &str, output: &str, loudness: &AtomicU8, stop: &AtomicBool) -> Result<(), WasapiError> {
    let format = WaveFormat::new(32, 32, SampleType::Float, RATE, 2, None);
    let mut input = find(mic, Direction::Capture)?.get_iaudioclient()?;
    let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 };
    input.initialize_client(&format, Direction::Capture, mode, None)?;
    let sound_came = input.set_get_eventhandle()?;
    let reader = input.get_audiocaptureclient()?;

    let mut speaker = find(output, Direction::Render)?.get_iaudioclient()?;
    let mode = StreamMode::PollingShared { autoconvert: true, buffer_duration_hns: 2_000_000 };
    speaker.initialize_client(&format, Direction::Render, mode, None)?;
    let writer = speaker.get_audiorenderclient()?;

    // SAFETY: only changes this thread. A busy game must not make the sound crackle.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    let silence = vec![0; CUSHION * FRAME];
    let mut sound = VecDeque::new();
    writer.write_to_device(&silence, None)?;
    speaker.start_stream()?;
    input.start_stream()?;
    while !stop.load(Ordering::SeqCst) {
        let _ = sound_came.wait_for_event(100);
        while reader.get_next_packet_size()?.unwrap_or(0) > 0 {
            reader.read_from_device_to_deque(&mut sound)?;
        }
        let waiting = speaker.get_current_padding()? as usize;
        if waiting == 0 {
            writer.write_to_device(&silence, None)?;
        }
        let too_much = (waiting + sound.len() / FRAME).saturating_sub(TOO_LATE);
        sound.drain(..(too_much * FRAME).min(sound.len()));
        change_loudness(&mut sound, loudness.load(Ordering::Relaxed));
        let frames = (sound.len() / FRAME).min(speaker.get_available_space_in_frames()? as usize);
        writer.write_to_device_from_deque(frames, &mut sound, None)?;
        sound.clear();
    }
    let _ = input.stop_stream();
    let _ = speaker.stop_stream();
    Ok(())
}

fn change_loudness(sound: &mut VecDeque<u8>, loudness: u8) {
    // Ears hear loudness as a curve, so half way on the slider is a quarter of the strength.
    let factor = (f32::from(loudness.min(100)) / 100.0).powi(2);
    for sample in sound.make_contiguous().chunks_exact_mut(4) {
        let value = f32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]);
        sample.copy_from_slice(&(value * factor).clamp(-1.0, 1.0).to_le_bytes());
    }
}

pub enum Tone {
    Muted,
    Unmuted,
    Problem,
}

/// A short sound for the hotkey, so you know what it did without looking.
pub fn play(tone: Tone) {
    static TONES: OnceLock<[Vec<u8>; 3]> = OnceLock::new();
    let tones = TONES.get_or_init(|| [make_wav(&[620, 440]), make_wav(&[620, 830]), make_wav(&[220, 220, 220])]);
    let wav = &tones[tone as usize];
    // SAFETY: with SND_MEMORY the pointer is a whole WAV file. It stays alive until the app ends.
    let _ = unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

/// A small WAV file with one soft beep for each pitch.
fn make_wav(pitches: &[u32]) -> Vec<u8> {
    const LENGTH: usize = RATE * 80 / 1000;
    let mut samples = Vec::new();
    for pitch in pitches {
        for index in 0..LENGTH {
            let wave = (index as f32 * *pitch as f32 * std::f32::consts::TAU / RATE as f32).sin();
            let fade = (index as f32 / LENGTH as f32 * std::f32::consts::PI).sin(); // no clicks
            samples.extend(((wave * fade * 0.25 * f32::from(i16::MAX)) as i16).to_le_bytes());
        }
    }
    let mut wav = Vec::with_capacity(44 + samples.len());
    wav.extend(b"RIFF");
    wav.extend((36 + samples.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // plain samples
    wav.extend(1u16.to_le_bytes()); // one channel
    wav.extend((RATE as u32).to_le_bytes());
    wav.extend((RATE as u32 * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((samples.len() as u32).to_le_bytes());
    wav.extend(samples);
    wav
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn loudness_changes_the_sound() {
        let mut sound: VecDeque<u8> = [0.8f32, -0.4].iter().flat_map(|value| value.to_le_bytes()).collect();
        change_loudness(&mut sound, 50);
        let bytes: Vec<u8> = sound.iter().copied().collect();
        assert_eq!(f32::from_le_bytes(bytes[..4].try_into().unwrap()), 0.2);
        change_loudness(&mut sound, 0);
        assert!(sound.iter().all(|byte| *byte & 0x7f == 0)); // 0 and -0
    }

    #[test]
    fn unknown_devices_get_plain_words() {
        assert!(state("nonsense").unwrap_err().contains("not plugged in"), "{:?}", state("nonsense"));
    }

    /// Needs a real mic and speaker: `cargo test --lib -- --ignored real_mic`.
    /// Puts the volume and mute back the way they were. Plays you at 1% loudness.
    #[test]
    #[ignore]
    fn real_mic() {
        let before = state("").unwrap();
        let list = devices().unwrap();
        assert!(list.mics.iter().any(|mic| mic.id == before.id) && !list.outputs.is_empty());
        let check = std::panic::catch_unwind(|| {
            set_muted("", !before.muted).unwrap();
            assert_eq!(state("").unwrap().muted, !before.muted);
            set_volume(&before.id, 37).unwrap();
            assert_eq!(state("").unwrap().volume, 37);

            let monitor = Monitor::start(&MicSettings { loudness: 1, ..Default::default() });
            std::thread::sleep(Duration::from_millis(1500));
            assert_eq!(monitor.problem(), None);
            drop(monitor);
            let nowhere = Monitor::start(&MicSettings { output: "nonsense".into(), ..Default::default() });
            std::thread::sleep(Duration::from_millis(500));
            assert!(nowhere.problem().unwrap().contains("not plugged in"));
        });
        set_volume(&before.id, before.volume).unwrap();
        set_muted(&before.id, before.muted).unwrap();
        check.unwrap();
    }
}
