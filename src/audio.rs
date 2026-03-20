use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use std::f32::consts::PI;
use std::sync::{Arc, Mutex};

/// Number of samples over which a released note fades to zero (avoids clicks).
const FADE_OUT_SAMPLES: u32 = 512;

/// A single sustained note in the audio engine.
pub struct ActiveNote {
    pub id: u64,
    pub frequency: f32,
    /// Current oscillator phase in radians (0..2π).
    pub phase: f32,
    /// Whether the key is still held. When set to false the note fades out.
    pub held: bool,
    /// Samples remaining in the fade-out envelope (only meaningful when held=false).
    pub fade_samples: u32,
}

type SharedNotes = Arc<Mutex<Vec<ActiveNote>>>;

/// Holds the live cpal output stream and the shared note queue.
/// Must be kept alive for the duration of the application.
pub struct AudioEngine {
    shared_notes: SharedNotes,
    _stream: Stream,
}

impl AudioEngine {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or("No default audio output device found")?;

        let supported_config = device.default_output_config()?;
        let sample_rate = supported_config.sample_rate().0 as f32;
        let channels = supported_config.channels() as usize;
        let sample_format = supported_config.sample_format();
        let stream_config: cpal::StreamConfig = supported_config.into();

        let shared_notes: SharedNotes = Arc::new(Mutex::new(Vec::new()));

        let stream = match sample_format {
            SampleFormat::F32 => build_stream_f32(
                &device,
                &stream_config,
                Arc::clone(&shared_notes),
                sample_rate,
                channels,
            )?,
            SampleFormat::I16 => build_stream_i16(
                &device,
                &stream_config,
                Arc::clone(&shared_notes),
                sample_rate,
                channels,
            )?,
            SampleFormat::U16 => build_stream_u16(
                &device,
                &stream_config,
                Arc::clone(&shared_notes),
                sample_rate,
                channels,
            )?,
            _ => return Err("Unsupported sample format".into()),
        };

        stream.play()?;
        Ok(AudioEngine {
            shared_notes,
            _stream: stream,
        })
    }

    /// Begin playing a sustained sine tone identified by `id`.
    /// If a note with the same id is already playing it is ignored.
    pub fn start_note(&self, id: u64, frequency: f32) {
        let mut notes = self.shared_notes.lock().unwrap();
        if notes.iter().any(|n| n.id == id && n.held) {
            return;
        }
        notes.push(ActiveNote {
            id,
            frequency,
            phase: 0.0,
            held: true,
            fade_samples: 0,
        });
    }

    /// Release a sustained note by id, triggering a short fade-out.
    pub fn stop_note(&self, id: u64) {
        let mut notes = self.shared_notes.lock().unwrap();
        for note in notes.iter_mut() {
            if note.id == id && note.held {
                note.held = false;
                note.fade_samples = FADE_OUT_SAMPLES;
            }
        }
    }
}

/// Mix one frame of audio from all active notes, advancing their oscillators.
fn next_sample(notes: &mut Vec<ActiveNote>, sample_rate: f32) -> f32 {
    let voice_count = notes.len().max(1);
    let mut mix = 0.0f32;

    for note in notes.iter_mut() {
        let amplitude = if note.held {
            1.0
        } else if note.fade_samples > 0 {
            note.fade_samples as f32 / FADE_OUT_SAMPLES as f32
        } else {
            0.0
        };

        mix += note.phase.sin() * amplitude;
        note.phase += 2.0 * PI * note.frequency / sample_rate;
        if note.phase > 2.0 * PI {
            note.phase -= 2.0 * PI;
        }
        if !note.held && note.fade_samples > 0 {
            note.fade_samples -= 1;
        }
    }

    // Remove fully silent notes.
    notes.retain(|n| n.held || n.fade_samples > 0);

    (mix / voice_count as f32) * 0.5
}

fn build_stream_f32(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared_notes: SharedNotes,
    sample_rate: f32,
    channels: usize,
) -> Result<Stream, cpal::BuildStreamError> {
    device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let mut notes = shared_notes.lock().unwrap();
            let frames = data.len() / channels;
            for frame in 0..frames {
                let s = next_sample(&mut notes, sample_rate);
                for ch in 0..channels {
                    data[frame * channels + ch] = s;
                }
            }
        },
        |err| eprintln!("Audio stream error: {err}"),
        None,
    )
}

fn build_stream_i16(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared_notes: SharedNotes,
    sample_rate: f32,
    channels: usize,
) -> Result<Stream, cpal::BuildStreamError> {
    device.build_output_stream(
        config,
        move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
            let mut notes = shared_notes.lock().unwrap();
            let frames = data.len() / channels;
            for frame in 0..frames {
                let s = next_sample(&mut notes, sample_rate);
                let s_i16 = (s * i16::MAX as f32) as i16;
                for ch in 0..channels {
                    data[frame * channels + ch] = s_i16;
                }
            }
        },
        |err| eprintln!("Audio stream error: {err}"),
        None,
    )
}

fn build_stream_u16(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared_notes: SharedNotes,
    sample_rate: f32,
    channels: usize,
) -> Result<Stream, cpal::BuildStreamError> {
    device.build_output_stream(
        config,
        move |data: &mut [u16], _: &cpal::OutputCallbackInfo| {
            let mut notes = shared_notes.lock().unwrap();
            let frames = data.len() / channels;
            for frame in 0..frames {
                let s = next_sample(&mut notes, sample_rate);
                let s_u16 = ((s + 1.0) * 0.5 * u16::MAX as f32) as u16;
                for ch in 0..channels {
                    data[frame * channels + ch] = s_u16;
                }
            }
        },
        |err| eprintln!("Audio stream error: {err}"),
        None,
    )
}
