//! The sound devices of Windows: finding them, listening to a mic and playing sound.
//! Sound is always 48000 frames a second, and a frame is two numbers: left and right.

use std::collections::VecDeque;

use serde::Serialize;
use wasapi::{AudioCaptureClient, AudioClient, AudioRenderClient, Device, DeviceEnumerator, Direction, Handle, SampleType, StreamMode, WasapiError, WaveFormat};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};

pub const RATE: usize = 48_000;
const FRAME: usize = 8; // two channels of 32-bit float
/// This much sound waits in the speaker, so a short hiccup is not heard.
const CUSHION: usize = RATE * 25 / 1000;
/// More than this is an echo you would notice, so the oldest sound is skipped.
const TOO_LATE: usize = RATE * 70 / 1000;

#[derive(Serialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// Windows wants this once on every thread that touches sound.
fn use_sound() {
    thread_local!(static READY: bool = wasapi::initialize_mta().is_ok());
    READY.with(|_| {});
}

fn all(direction: Direction) -> Result<Vec<Device>, WasapiError> {
    use_sound();
    // A device can disappear while the list is read. Then it is simply not in the list.
    Ok(DeviceEnumerator::new()?.get_device_collection(direction)?.into_iter().flatten().collect())
}

/// VB-CABLE is a pretend speaker and a pretend mic: what plays in the one comes out of the other.
/// Tests can name another device, so they work without it.
fn is_cable(device: &Device) -> bool {
    let cable = std::env::var("ARMORI_HUB_CABLE").unwrap_or("VB-Audio Virtual Cable".into());
    device.get_friendlyname().is_ok_and(|name| name.contains(&cable))
}

/// An empty id means the Windows default. When that is the cable, it means the first real device:
/// the cable is never the mic you talk into or the speaker you listen to.
pub fn find(id: &str, direction: Direction) -> Result<Device, WasapiError> {
    use_sound();
    let devices = DeviceEnumerator::new()?;
    if !id.is_empty() {
        return devices.get_device(id);
    }
    let default = devices.get_default_device(direction)?;
    if is_cable(&default) {
        return Ok(all(direction)?.into_iter().find(|device| !is_cable(device)).unwrap_or(default));
    }
    Ok(default)
}

/// Everything the user can pick, so without the cable.
pub fn list(direction: Direction) -> Result<Vec<Named>, WasapiError> {
    let named = |device: Device| Some(Named { id: device.get_id().ok()?, name: device.get_friendlyname().ok()? });
    Ok(all(direction)?.into_iter().filter(|device| !is_cable(device)).filter_map(named).collect())
}

#[derive(Serialize)]
pub struct Cable {
    /// The pretend speaker.
    #[serde(skip)]
    pub id: String,
    /// The pretend mic, that other apps must listen to.
    pub mic: String,
    /// Windows plays everything into the cable, so the user hears nothing.
    pub silences: bool,
}

/// Nothing when VB-CABLE is not installed.
pub fn cable() -> Option<Cable> {
    // Newer versions also have one with 16 channels. The plain one is the one to use.
    let plain_one = |direction| {
        let mut found: Vec<Device> = all(direction).ok()?.into_iter().filter(is_cable).collect();
        found.sort_by_key(|device| device.get_friendlyname().is_ok_and(|name| name.contains("16")));
        found.into_iter().next()
    };
    let id = plain_one(Direction::Render)?.get_id().ok()?;
    let mic = plain_one(Direction::Capture).and_then(|device| device.get_friendlyname().ok());
    let default = DeviceEnumerator::new().and_then(|devices| devices.get_default_device(Direction::Render));
    let silences = default.is_ok_and(|device| is_cable(&device));
    Some(Cable { id, mic: mic.unwrap_or("CABLE Output".into()), silences })
}

/// Says in plain words what Windows said in numbers.
pub fn plain(error: WasapiError) -> String {
    let code = match &error {
        WasapiError::Windows(error) => error.code().0 as u32,
        _ => return format!("The sound did not work ({error})."),
    };
    match code {
        0x8007_0005 => "Windows is blocking the mic. Open Settings > Privacy & security > Microphone and allow desktop apps.".into(),
        0x8007_0490 | 0x8889_0004 | 0x8007_0057 => "That mic or speaker is not plugged in. Pick another one.".into(),
        0x8889_000A => "Another app is using this mic or speaker all by itself. Close that app first.".into(),
        _ => format!("The sound did not work (Windows error {code:08X})."),
    }
}

/// For a thread that moves sound: a busy game must not make it crackle.
pub fn hurry() {
    // SAFETY: only changes the thread that calls this.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
}

/// Windows changes the sound of every device to this.
fn format() -> WaveFormat {
    WaveFormat::new(32, 32, SampleType::Float, RATE, 2, None)
}

/// A mic that is listening. It stops when this is dropped.
pub struct Ear {
    client: AudioClient,
    sound_came: Handle,
    reader: AudioCaptureClient,
    bytes: VecDeque<u8>,
}

impl Ear {
    pub fn open(device: &Device) -> Result<Ear, WasapiError> {
        let mut client = device.get_iaudioclient()?;
        let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 };
        client.initialize_client(&format(), Direction::Capture, mode, None)?;
        let sound_came = client.set_get_eventhandle()?;
        let reader = client.get_audiocaptureclient()?;
        client.start_stream()?;
        Ok(Ear { client, sound_came, reader, bytes: VecDeque::new() })
    }

    /// Waits for the next bit of sound. Empty when nothing came for a moment.
    pub fn listen(&mut self) -> Result<Vec<f32>, WasapiError> {
        let _ = self.sound_came.wait_for_event(100);
        while self.reader.get_next_packet_size()?.unwrap_or(0) > 0 {
            self.reader.read_from_device_to_deque(&mut self.bytes)?;
        }
        let bytes = self.bytes.make_contiguous();
        let sound = bytes.chunks_exact(4).map(|sample| f32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]])).collect();
        self.bytes.clear();
        Ok(sound)
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        let _ = self.client.stop_stream();
    }
}

/// A speaker that is playing. It stops when this is dropped.
pub struct Speaker {
    client: AudioClient,
    writer: AudioRenderClient,
}

impl Speaker {
    pub fn open(device: &Device) -> Result<Speaker, WasapiError> {
        let mut client = device.get_iaudioclient()?;
        let mode = StreamMode::PollingShared { autoconvert: true, buffer_duration_hns: 2_000_000 };
        client.initialize_client(&format(), Direction::Render, mode, None)?;
        let writer = client.get_audiorenderclient()?;
        writer.write_to_device(&[0; CUSHION * FRAME], None)?;
        client.start_stream()?;
        Ok(Speaker { client, writer })
    }

    pub fn play(&mut self, sound: &[f32]) -> Result<(), WasapiError> {
        let waiting = self.client.get_current_padding()? as usize;
        if waiting == 0 {
            self.writer.write_to_device(&[0; CUSHION * FRAME], None)?;
        }
        let frames = sound.len() / 2;
        let too_much = (waiting + frames).saturating_sub(TOO_LATE).min(frames);
        let room = self.client.get_available_space_in_frames()? as usize;
        let now = &sound[too_much * 2..][..(frames - too_much).min(room) * 2];
        let bytes: Vec<u8> = now.iter().flat_map(|sample| sample.to_le_bytes()).collect();
        self.writer.write_to_device(&bytes, None)
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        let _ = self.client.stop_stream();
    }
}

/// Tests with real devices change them, so they take turns.
#[cfg(test)]
pub static REAL_DEVICES: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Turns a slider of 0 to 100 into a factor. Ears hear loudness as a curve, so half way is a quarter of the strength.
pub fn factor(loudness: u8) -> f32 {
    (f32::from(loudness.min(100)) / 100.0).powi(2)
}