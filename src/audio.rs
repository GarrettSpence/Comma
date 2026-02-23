use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use std::f32::consts::PI;
use std::sync::{Arc, Mutex};

/// A single ringing note in the audio engine.
pub struct ActiveNote {
    pub frequency: f32,
    /// Current oscillator phase in radians (0..2π).
    pub phase: f32,
    /// Samples remaining before this note goes silent.
    pub samples_remaining: u32,
}

type SharedNotes = Arc<Mutex<Vec<ActiveNote>>>;

/// Holds the live cpal output stream and the shared note queue.
/// Must be kept alive for the duration of the application.
pub struct AudioEngine {
    shared_notes: SharedNotes,
    sample_rate: f32,
    /// Prefixed with _ to signal intentional "keep-alive only" ownership.
    _stream: Stream,
}

impl AudioEngine {
    /// Initialise cpal, build an output stream, and start it.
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
            SampleFormat::F32 => {
                build_stream_f32(&device, &stream_config, Arc::clone(&shared_notes), sample_rate, channels)?
            }
            SampleFormat::I16 => {
                build_stream_i16(&device, &stream_config, Arc::clone(&shared_notes), sample_rate, channels)?
            }
            SampleFormat::U16 => {
                build_stream_u16(&device, &stream_config, Arc::clone(&shared_notes), sample_rate, channels)?
            }
            _ => return Err("Unsupported sample format".into()),
        };

        stream.play()?;

        Ok(AudioEngine { shared_notes, sample_rate, _stream: stream })
    }

    /// Enqueue a new sine tone at `frequency` Hz lasting `duration_secs` seconds.
    pub fn play_note(&self, frequency: f32, duration_secs: f32) {
        let samples = (self.sample_rate * duration_secs) as u32;
        let mut notes = self.shared_notes.lock().unwrap();
        notes.push(ActiveNote { frequency, phase: 0.0, samples_remaining: samples });
    }
}

/// Compute the next mixed sample value (f32, -1..1) from the note list.
/// Advances each note's oscillator phase and decrements its remaining sample count.
fn next_sample(notes: &mut Vec<ActiveNote>, sample_rate: f32) -> f32 {
    let active_count = notes.iter().filter(|n| n.samples_remaining > 0).count();
    if active_count == 0 {
        return 0.0;
    }

    let mut mix = 0.0f32;
    for note in notes.iter_mut().filter(|n| n.samples_remaining > 0) {
        mix += note.phase.sin();
        note.phase += 2.0 * PI * note.frequency / sample_rate;
        // Wrap phase to prevent float precision drift over time.
        if note.phase > 2.0 * PI {
            note.phase -= 2.0 * PI;
        }
        note.samples_remaining -= 1;
    }

    // Normalise by active voice count to avoid clipping, then attenuate.
    (mix / active_count as f32) * 0.5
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
                let sample = next_sample(&mut notes, sample_rate);
                for ch in 0..channels {
                    data[frame * channels + ch] = sample;
                }
            }
            notes.retain(|n| n.samples_remaining > 0);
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
                let sample = next_sample(&mut notes, sample_rate);
                let s_i16 = (sample * i16::MAX as f32) as i16;
                for ch in 0..channels {
                    data[frame * channels + ch] = s_i16;
                }
            }
            notes.retain(|n| n.samples_remaining > 0);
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
                let sample = next_sample(&mut notes, sample_rate);
                // Convert -1..1 f32 to 0..u16::MAX u16.
                let s_u16 = ((sample + 1.0) * 0.5 * u16::MAX as f32) as u16;
                for ch in 0..channels {
                    data[frame * channels + ch] = s_u16;
                }
            }
            notes.retain(|n| n.samples_remaining > 0);
        },
        |err| eprintln!("Audio stream error: {err}"),
        None,
    )
}
