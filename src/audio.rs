use anyhow::Result;
use std::{collections::VecDeque, io::Write};
use windows::Win32::{Media::Audio::*, System::Com::*};
struct Input {
    device: IAudioClient,
    reader: IAudioCaptureClient,
    gain: f32,
    queue: VecDeque<i16>,
}
impl Drop for Input {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.Stop();
        }
    }
}
impl Input {
    unsafe fn open(system: bool, gain: i32) -> Result<Self> {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoint =
            devices.GetDefaultAudioEndpoint(if system { eRender } else { eCapture }, eConsole)?;
        let device: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
        let format = WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: 2,
            nSamplesPerSec: 48000,
            nAvgBytesPerSec: 192000,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
            | if system {
                AUDCLNT_STREAMFLAGS_LOOPBACK
            } else {
                0
            };
        device.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 5_000_000, 0, &format, None)?;
        let reader = device.GetService()?;
        device.Start()?;
        Ok(Self {
            device,
            reader,
            gain: gain as f32 / 100.,
            queue: VecDeque::with_capacity(48000),
        })
    }
    unsafe fn drain(&mut self) -> Result<()> {
        while self.reader.GetNextPacketSize()? > 0 {
            let (mut ptr, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
            self.reader
                .GetBuffer(&mut ptr, &mut n, &mut flags, None, None)?;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || ptr.is_null() {
                self.queue.extend(std::iter::repeat_n(0, n as usize * 2));
            } else {
                self.queue.extend(std::slice::from_raw_parts(
                    ptr.cast::<i16>(),
                    n as usize * 2,
                ));
            }
            self.reader.ReleaseBuffer(n)?;
            if self.queue.len() > 96000 {
                self.queue.drain(..self.queue.len() - 96000);
            }
        }
        Ok(())
    }
}
pub struct Mixer {
    inputs: Vec<Input>,
    file: std::io::BufWriter<std::fs::File>,
    written: u64,
}
impl Mixer {
    pub fn open(path: &std::path::Path, vol: i32, mic: i32) -> Result<Self> {
        use anyhow::Context;
        let mut inputs = vec![];
        unsafe {
            if vol > 0 {
                inputs.push(Input::open(true, vol).context("Cannot open system audio")?);
            }
            if mic > 0 {
                inputs.push(Input::open(false, mic).context("Cannot open microphone")?);
            }
        }
        Ok(Self {
            inputs,
            file: std::io::BufWriter::new(std::fs::File::create_new(path)?),
            written: 0,
        })
    }
    pub fn update(&mut self, frames: u64, skip: bool) -> Result<()> {
        for input in &mut self.inputs {
            unsafe {
                input.drain()?;
            }
            if skip {
                input.queue.clear();
            }
        }
        while self.written < frames * 2 {
            let mut value = 0f32;
            for input in &mut self.inputs {
                value += input.queue.pop_front().unwrap_or(0) as f32 * input.gain;
            }
            self.file.write_all(&(value as i16).to_le_bytes())?;
            self.written += 1;
        }
        self.file.flush()?;
        Ok(())
    }
}
