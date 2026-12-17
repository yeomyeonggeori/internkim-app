use base64::{engine::general_purpose::STANDARD, Engine};
use objc2::{rc::Retained, runtime::AnyObject, AnyThread};
use objc2_avf_audio::{
    AVAudioRecorder, AVFormatIDKey, AVLinearPCMBitDepthKey, AVLinearPCMIsBigEndianKey,
    AVLinearPCMIsFloatKey, AVNumberOfChannelsKey, AVSampleRateKey,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};
use std::path::PathBuf;

pub const CONTENT_TYPE: &str = "audio/wav";
const LINEAR_PCM: u32 = u32::from_be_bytes(*b"lpcm");
const SAMPLE_RATE: f64 = 16_000.0;
const CHANNELS: u32 = 1;
const BIT_DEPTH: u32 = 16;

pub struct Recorder {
    recorder: Retained<AVAudioRecorder>,
    path: PathBuf,
}

impl Recorder {
    pub fn start() -> Result<Self, String> {
        let path = std::env::temp_dir().join(format!("internkim-voice-{}.wav", std::process::id()));
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let settings = recording_settings().ok_or("this macOS names no audio settings keys")?;
        let recorder = unsafe {
            AVAudioRecorder::initWithURL_settings_error(AVAudioRecorder::alloc(), &url, &settings)
        }
        .map_err(|error| error.localizedDescription().to_string())?;
        unsafe { recorder.setMeteringEnabled(true) };
        if !unsafe { recorder.record() } {
            return Err("the microphone did not start; macOS may have refused it".into());
        }
        Ok(Self { recorder, path })
    }

    pub fn decibels(&self) -> f64 {
        unsafe {
            self.recorder.updateMeters();
            f64::from(self.recorder.averagePowerForChannel(0))
        }
    }

    pub fn finish(self) -> Result<String, String> {
        unsafe { self.recorder.stop() };
        let bytes = std::fs::read(&self.path).map_err(|error| error.to_string())?;
        let _ = std::fs::remove_file(&self.path);
        Ok(STANDARD.encode(bytes))
    }
}

fn recording_settings() -> Option<Retained<NSDictionary<NSString, AnyObject>>> {
    let keys = unsafe {
        [
            AVFormatIDKey?,
            AVSampleRateKey?,
            AVNumberOfChannelsKey?,
            AVLinearPCMBitDepthKey?,
            AVLinearPCMIsFloatKey?,
            AVLinearPCMIsBigEndianKey?,
        ]
    };
    let numbers = [
        NSNumber::new_u32(LINEAR_PCM),
        NSNumber::new_f64(SAMPLE_RATE),
        NSNumber::new_u32(CHANNELS),
        NSNumber::new_u32(BIT_DEPTH),
        NSNumber::new_bool(false),
        NSNumber::new_bool(false),
    ];
    let values: Vec<&AnyObject> = numbers.iter().map(|number| number.as_ref()).collect();
    Some(NSDictionary::from_slices(&keys, &values))
}
