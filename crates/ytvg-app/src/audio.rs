//! WASAPI shared-mode render loopback. All COM objects stay on the capture thread.

use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, multipart};
use std::{
    collections::VecDeque,
    ffi::c_void,
    ptr,
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Media::{
            Audio::*,
            KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE},
            Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT},
        },
        System::Com::{
            CLSCTX, CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize,
        },
    },
    core::{GUID, HRESULT, IUnknown_Vtbl, Interface},
};

const POLL: Duration = Duration::from_millis(10);
const HANGOVER_MS: usize = 480;

/// Run on a dedicated thread. The callback should enqueue each WAV and return promptly.
/// Stopping discards any unfinished utterance.
pub fn listen(stop: Arc<AtomicBool>, turbo: bool, on_chunk: impl Fn(Vec<u8>)) -> Result<()> {
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let _apartment = Apartment;

    // Endpoint removal can precede availability of the replacement by a few seconds.
    let mut failures = 0;
    while !stop.load(Ordering::Acquire) {
        let started = Instant::now();
        if let Err(error) = capture(&stop, turbo, &on_chunk) {
            if started.elapsed() >= Duration::from_secs(5) {
                failures = 0;
            }
            failures += 1;
            if failures > 5 || error.downcast_ref::<windows::core::Error>().is_none() {
                return Err(error.context("WASAPI loopback capture failed"));
            }
            for _ in 0..50 {
                if stop.load(Ordering::Acquire) {
                    return Ok(());
                }
                thread::sleep(POLL);
            }
        }
    }
    Ok(())
}

fn endpoint(devices: &IMMDeviceEnumerator) -> Result<(IMMDevice, Vec<u16>)> {
    unsafe {
        let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let id = device.GetId()?;
        let name = id.as_wide().to_vec();
        CoTaskMemFree(Some(id.0.cast()));
        Ok((device, name))
    }
}

fn activate(device: &IMMDevice) -> Result<IAudioClient> {
    // windows 0.62 gates IMMDevice::Activate behind StructuredStorage and Variant.
    // Bind just the documented vtable prefix. IAudioClient requires a null PROPVARIANT.
    #[repr(C)]
    struct DevicePrefix {
        unknown: IUnknown_Vtbl,
        activate: unsafe extern "system" fn(
            *mut c_void,
            *const GUID,
            CLSCTX,
            *const c_void,
            *mut *mut c_void,
        ) -> HRESULT,
    }
    unsafe {
        let table = &*ptr::from_ref(device.vtable()).cast::<DevicePrefix>();
        let mut client = ptr::null_mut();
        (table.activate)(
            device.as_raw(),
            &IAudioClient::IID,
            CLSCTX_ALL,
            ptr::null(),
            &mut client,
        )
        .ok()?;
        ensure!(!client.is_null(), "Missing WASAPI audio client");
        Ok(IAudioClient::from_raw(client))
    }
}

struct Stream(IAudioClient);

impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Stop();
        }
    }
}

fn capture(stop: &AtomicBool, turbo: bool, on_chunk: &impl Fn(Vec<u8>)) -> Result<()> {
    let devices: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
    let (device, id) = endpoint(&devices)?;
    let client = activate(&device)?;
    let format = unsafe {
        let mix = client.GetMixFormat()?;
        ensure!(!mix.is_null(), "Missing WASAPI mix format");
        let result = Format::from_mix(mix).and_then(|format| {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                1_000_000, // 100 ms in 100 ns units
                0,
                mix,
                None,
            )?;
            Ok(format)
        });
        CoTaskMemFree(Some(mix.cast()));
        result?
    };
    let stream = Stream(client);
    let reader: IAudioCaptureClient = unsafe { stream.0.GetService()? };
    unsafe { stream.0.Start()? };
    let mut vad = Vad::new(format.rate, turbo);
    let mut samples = Vec::new();
    let mut last_packet = Instant::now();
    let mut last_check = Instant::now();
    while !stop.load(Ordering::Acquire) {
        if last_check.elapsed() >= Duration::from_secs(1) {
            if endpoint(&devices)?.1 != id {
                vad.finish(on_chunk);
                break; // Follow changes even if the old device is still connected.
            }
            last_check = Instant::now();
        }
        if unsafe { reader.GetNextPacketSize()? } == 0 {
            // WASAPI may deliver no packets at all when the last player stops.
            if last_packet.elapsed() >= Duration::from_millis(vad.tail as u64) {
                vad.finish(on_chunk);
            }
            thread::sleep(POLL);
            continue;
        }
        let mut data = ptr::null_mut();
        let mut frames = 0;
        let mut flags = 0;
        unsafe {
            reader.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            if frames == 0 {
                thread::sleep(POLL);
                continue;
            }
            samples.clear();
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                samples.resize(frames as usize, 0);
            } else {
                // GetBuffer owns exactly `frames` interleaved frames until ReleaseBuffer.
                let bytes = std::slice::from_raw_parts(data, frames as usize * format.stride);
                samples.extend(bytes.chunks_exact(format.stride).map(|f| format.mono(f)));
            }
            reader.ReleaseBuffer(frames)?;
        }
        last_packet = Instant::now();
        if flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0 as u32 != 0 {
            vad.finish(on_chunk);
        }
        vad.push(&samples, on_chunk);
    }
    Ok(())
}

struct Format {
    rate: u32,
    stride: usize,
    width: usize,
    float: bool,
}

impl Format {
    // `mix` must point to the entire format allocation, including cbSize extra bytes.
    unsafe fn from_mix(mix: *const WAVEFORMATEX) -> Result<Self> {
        let base = unsafe { *mix };
        let float = match u32::from(base.wFormatTag) {
            WAVE_FORMAT_PCM => false,
            WAVE_FORMAT_IEEE_FLOAT => true,
            WAVE_FORMAT_EXTENSIBLE => {
                ensure!(
                    size_of::<WAVEFORMATEX>() + base.cbSize as usize
                        >= size_of::<WAVEFORMATEXTENSIBLE>(),
                    "Truncated extensible audio format"
                );
                let subtype = unsafe { (*mix.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat };
                ensure!(
                    subtype == KSDATAFORMAT_SUBTYPE_PCM
                        || subtype == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
                    "Unsupported audio subtype"
                );
                subtype == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
            }
            tag => bail!("Unsupported audio format {tag}"),
        };
        let bits = base.wBitsPerSample;
        let width = usize::from(bits / 8);
        let stride = usize::from(base.nBlockAlign);
        let rate = base.nSamplesPerSec;
        ensure!(
            matches!((float, bits), (true, 32 | 64) | (false, 8 | 16 | 24 | 32))
                && base.nChannels > 0
                && stride == width * usize::from(base.nChannels)
                && (8_000..=384_000).contains(&rate),
            "Unsupported audio sample layout ({bits} bits at {rate} Hz)"
        );
        Ok(Self {
            rate,
            stride,
            width,
            float,
        })
    }

    fn mono(&self, frame: &[u8]) -> i16 {
        let channels = frame.chunks_exact(self.width);
        let count = channels.len() as f64;
        let sum: f64 = channels
            .map(|bytes| {
                // PCM valid bits are left-aligned even in a larger extensible container.
                let value = match (self.float, self.width) {
                    (true, 4) => f32::from_le_bytes(bytes.try_into().unwrap()) as f64,
                    (true, 8) => f64::from_le_bytes(bytes.try_into().unwrap()),
                    (false, 1) => (bytes[0] as f64 - 128.0) / 128.0,
                    _ => {
                        let mut aligned = [0; 4];
                        aligned[4 - self.width..].copy_from_slice(bytes);
                        i32::from_le_bytes(aligned) as f64 / 2_147_483_648.0
                    }
                };
                if value.is_finite() { value } else { 0.0 }
            })
            .sum();
        (sum * 32768.0 / count).round() as i16 // saturating conversion
    }
}

// Measure energy in fixed 20 ms windows, independent of WASAPI packet boundaries.
struct Vad {
    tail: usize,
    limit: usize,
    rate: u32,
    window: Vec<i16>,
    pre_roll: VecDeque<i16>,
    speech: Vec<i16>,
    voiced: usize,
    quiet: usize,
}

impl Vad {
    fn new(rate: u32, turbo: bool) -> Self {
        Self {
            tail: if turbo { 240 } else { HANGOVER_MS },
            limit: rate as usize * if turbo { 3 } else { 8 },
            rate,
            window: Vec::new(),
            pre_roll: VecDeque::new(),
            speech: Vec::new(),
            voiced: 0,
            quiet: 0,
        }
    }

    fn push(&mut self, mut input: &[i16], emit: &impl Fn(Vec<u8>)) {
        let size = self.rate as usize / 50;
        while !input.is_empty() {
            let n = input.len().min(size - self.window.len());
            self.window.extend_from_slice(&input[..n]);
            input = &input[n..];
            if self.window.len() < size {
                return;
            }

            let energy: i64 = self.window.iter().map(|&s| i64::from(s).pow(2)).sum();
            // Hysteresis keeps low-energy syllables after the louder onset.
            let threshold: i64 = if self.voiced == 0 { 300 } else { 180 };
            if energy >= threshold.pow(2) * size as i64 {
                self.voiced += 1;
                self.quiet = 0;
            } else if self.voiced == 0 {
                if self.pre_roll.len() >= size * 10 {
                    self.pre_roll.drain(..size);
                }
                self.pre_roll.extend(self.window.drain(..));
                continue;
            } else {
                self.quiet += 1;
            }
            self.speech.extend(self.pre_roll.drain(..));
            self.speech.append(&mut self.window);
            if self.quiet * 20 >= self.tail || self.speech.len() >= self.limit {
                self.finish(emit);
            }
        }
    }

    fn finish(&mut self, emit: &impl Fn(Vec<u8>)) {
        // Suppress clicks and very short bursts (under 160 ms of activity).
        if self.voiced >= 8 {
            self.speech.append(&mut self.window);
            emit(wav(self.rate, &self.speech));
        }
        self.window.clear();
        self.pre_roll.clear();
        self.speech.clear();
        self.voiced = 0;
        self.quiet = 0;
    }
}

// Preserve the endpoint rate. Groq accepts PCM WAV and resamples for Whisper.
fn wav(rate: u32, samples: &[i16]) -> Vec<u8> {
    let len = size_of_val(samples) as u32;
    let mut out = Vec::with_capacity(44 + len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&len.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

pub async fn transcribe(key: &str, wav: Vec<u8>, turbo: bool) -> Result<String> {
    let key = key.trim();
    ensure!(!key.is_empty(), "Missing Groq API key");
    ensure!(wav.len() > 44, "Empty WAV audio");
    static CLIENT: LazyLock<reqwest::Result<Client>> = LazyLock::new(|| {
        Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()
    });
    let file = multipart::Part::bytes(wav)
        .file_name("speech.wav")
        .mime_str("audio/wav")?;
    let form = multipart::Form::new()
        .text(
            "model",
            if turbo {
                "whisper-large-v3-turbo"
            } else {
                "whisper-large-v3"
            },
        )
        .text("response_format", "json")
        .part("file", file);
    let response = CLIENT
        .as_ref()
        .context("Initializing Groq client")?
        .post("https://api.groq.com/openai/v1/audio/transcriptions")
        .bearer_auth(key)
        .multipart(form)
        .send()
        .await
        .context("Groq transcription request failed")?;
    // Provider error bodies can contain identifying information. Return only status.
    ensure!(
        response.status().is_success(),
        "Groq transcription failed ({})",
        response.status()
    );
    let json = response
        .json::<serde_json::Value>()
        .await
        .context("Invalid Groq transcription response")?;
    transcript(&json)
}

fn transcript(json: &serde_json::Value) -> Result<String> {
    Ok(json["text"]
        .as_str()
        .context("Missing Groq transcription text")?
        .trim()
        .to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn extensible_float_stereo_downmix_and_clipping() {
        let mut mix = WAVEFORMATEXTENSIBLE {
            Format: WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
                cbSize: 22,
                nSamplesPerSec: 48_000,
                nChannels: 2,
                nBlockAlign: 8,
                wBitsPerSample: 32,
                ..Default::default()
            },
            SubFormat: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
            ..Default::default()
        };
        let format = unsafe { Format::from_mix(ptr::from_ref(&mix).cast()).unwrap() };
        let stereo = |a: f32, b: f32| format.mono(&[a.to_le_bytes(), b.to_le_bytes()].concat());
        assert_eq!(stereo(-0.5, 1.0), 8192);
        assert_eq!(stereo(1.5, 1.5), i16::MAX);
        assert_eq!(stereo(f32::NAN, -0.5), -8192);
        mix.Format.cbSize = 0;
        assert!(unsafe { Format::from_mix(ptr::from_ref(&mix).cast()) }.is_err());
    }

    #[test]
    fn signed_pcm_and_invalid_stride() {
        let mut mix = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nSamplesPerSec: 44_100,
            nChannels: 1,
            nBlockAlign: 3,
            wBitsPerSample: 24,
            ..Default::default()
        };
        let format = unsafe { Format::from_mix(&mix).unwrap() };
        assert_eq!(format.mono(&[0, 0, 0xc0]), -16384);
        assert_eq!(format.mono(&[255, 255, 127]), i16::MAX);
        mix.nBlockAlign = 2;
        assert!(unsafe { Format::from_mix(&mix) }.is_err());
    }

    #[test]
    fn packet_boundaries_preserve_pre_roll_and_pcm_wav() {
        let chunks = RefCell::new(Vec::new());
        let emit = |chunk| chunks.borrow_mut().push(chunk);
        let mut vad = Vad::new(16_000, false);
        let mut signal = vec![0; 16_000];
        signal.extend([-1234; 3200]);
        signal.extend([0; 7680]);
        for packet in signal.chunks(137) {
            vad.push(packet, &emit);
        }
        let chunks = chunks.into_inner();
        assert_eq!(chunks.len(), 1);
        let wave = &chunks[0];
        let u32_at = |i: usize| u32::from_le_bytes(wave[i..i + 4].try_into().unwrap());
        assert_eq!(&wave[..4], b"RIFF");
        assert_eq!(u32_at(4) as usize, wave.len() - 8);
        assert_eq!(&wave[8..16], b"WAVEfmt ");
        assert_eq!(&wave[20..24], &[1, 0, 1, 0]);
        assert_eq!(u32_at(24), 16_000);
        assert_eq!(u32_at(28), 32_000);
        assert_eq!(&wave[32..40], b"\x02\0\x10\0data");
        assert_eq!(u32_at(40), 2 * (3200 + 3200 + 7680));
        assert_eq!(&wave[6444..6446], &(-1234i16).to_le_bytes());
    }

    #[test]
    fn rejects_clicks_flushes_idle_once_and_bounds_continuous_sound() {
        let chunks = RefCell::new(Vec::new());
        let emit = |chunk: Vec<u8>| chunks.borrow_mut().push(chunk.len());
        let mut vad = Vad::new(8_000, false);
        vad.push(&[2000; 160], &emit);
        vad.push(&[0; 3840], &emit); // Exactly 480 ms, no pre-roll for the next burst.
        assert!(chunks.borrow().is_empty());
        vad.push(&vec![2000; 64_000 + 2001], &emit);
        vad.finish(&emit);
        vad.finish(&emit);
        assert_eq!(chunks.into_inner(), [44 + 128_000, 44 + 4002]);
    }

    #[test]
    fn turbo_splits_at_three_seconds_or_quarter_second_pause() {
        let mut vad = Vad::new(8_000, true);
        let chunks = RefCell::new(Vec::new());
        let emit = |chunk: Vec<u8>| chunks.borrow_mut().push(chunk.len());
        vad.push(&vec![1500; 25600], &emit);
        vad.push(&[0; 1920], &emit);
        assert_eq!(chunks.into_inner(), [48044, 7084]);
    }

    #[test]
    fn trims_transcript_and_rejects_missing_text() {
        assert_eq!(
            transcript(&serde_json::json!({"text": " test \n"})).unwrap(),
            "test"
        );
        assert!(transcript(&serde_json::json!({"error": "failure"})).is_err());
    }
}
