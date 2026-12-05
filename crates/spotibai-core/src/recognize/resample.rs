// Brings microphone audio at whatever rate the device records (44.1/48 kHz on desktops) down to
// the 16 kHz mono a Shazam signature is built from. Windowed-sinc interpolation with the cutoff
// below the output's Nyquist, so treble above 8 kHz doesn't fold back into the bands the
// fingerprint reads.

use std::f64::consts::PI;

/// Taps on each side of the kernel at the output rate.
const HALF_TAPS: f64 = 16.0;

pub struct Resampler {
    /// Input samples per output sample.
    step: f64,
    /// Kernel half-width, in input samples.
    half: f64,
    /// Cutoff as a fraction of the input sample rate (cycles per input sample).
    cutoff: f64,
    history: Vec<f32>,
    /// Where the next output falls, in `history` coordinates.
    pos: f64,
    passthrough: bool,
}

impl Resampler {
    pub fn new(in_rate: u32, out_rate: u32) -> Self {
        let step = f64::from(in_rate) / f64::from(out_rate);
        let scale = (1.0 / step).min(1.0);
        Self {
            step,
            half: (HALF_TAPS / scale).ceil(),
            cutoff: 0.5 * 0.9 * scale,
            history: Vec::new(),
            pos: 0.0,
            passthrough: in_rate == out_rate,
        }
    }

    /// Resamples `input`, appending to `out`. Keeps the tail it still needs for the next call.
    pub fn process(&mut self, input: &[i16], out: &mut Vec<i16>) {
        if self.passthrough {
            out.extend_from_slice(input);
            return;
        }
        self.history.extend(input.iter().map(|&s| f32::from(s)));
        let len = self.history.len() as f64;
        while self.pos + self.half < len {
            let lo = (self.pos - self.half).ceil().max(0.0) as usize;
            let hi = (self.pos + self.half).floor() as usize;
            let mut acc = 0.0;
            for n in lo..=hi {
                acc += f64::from(self.history[n]) * self.kernel(self.pos - n as f64);
            }
            out.push(acc.round().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16);
            self.pos += self.step;
        }
        let drop = (self.pos - self.half).floor();
        if drop >= 1.0 {
            let drop = (drop as usize).min(self.history.len());
            self.history.drain(..drop);
            self.pos -= drop as f64;
        }
    }

    fn kernel(&self, d: f64) -> f64 {
        let x = 2.0 * self.cutoff * d;
        let sinc = if x.abs() < 1e-12 { 1.0 } else { (PI * x).sin() / (PI * x) };
        // Blackman window across [-half, half].
        let w = d / self.half;
        let window = 0.42 + 0.5 * (PI * w).cos() + 0.08 * (2.0 * PI * w).cos();
        2.0 * self.cutoff * sinc * window
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, hz: f64, seconds: f64, amp: f64) -> Vec<i16> {
        let n = (f64::from(rate) * seconds) as usize;
        (0..n)
            .map(|i| ((2.0 * PI * hz * i as f64 / f64::from(rate)).sin() * amp) as i16)
            .collect()
    }

    fn rms(x: &[i16]) -> f64 {
        (x.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
    }

    fn resample_in_chunks(rate: u32, input: &[i16]) -> Vec<i16> {
        let mut r = Resampler::new(rate, 16_000);
        let mut out = Vec::new();
        for chunk in input.chunks(441) {
            r.process(chunk, &mut out);
        }
        out
    }

    #[test]
    fn keeps_a_tone_in_the_passband() {
        let input = tone(48_000, 1000.0, 1.0, 10_000.0);
        let out = resample_in_chunks(48_000, &input);
        assert!((out.len() as i64 - 16_000).abs() <= 40, "len {}", out.len());
        // Same tone at 16 kHz: correlate against a 1 kHz reference.
        let body = &out[200..out.len() - 200];
        let crossings = body.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count();
        let seconds = body.len() as f64 / 16_000.0;
        let hz = crossings as f64 / 2.0 / seconds;
        assert!((hz - 1000.0).abs() < 10.0, "{hz} Hz");
        let gain = rms(body) / rms(&input);
        assert!((gain - 1.0).abs() < 0.05, "gain {gain}");
    }

    #[test]
    fn treble_does_not_fold_into_the_bands() {
        // 12 kHz would alias to 4 kHz (band 3) without the low-pass.
        let input = tone(44_100, 12_000.0, 1.0, 10_000.0);
        let out = resample_in_chunks(44_100, &input);
        let gain = rms(&out[200..out.len() - 200]) / rms(&input);
        assert!(gain < 0.01, "gain {gain}");
    }

    #[test]
    fn same_rate_passes_through() {
        let input = tone(16_000, 440.0, 0.1, 5000.0);
        let mut out = Vec::new();
        Resampler::new(16_000, 16_000).process(&input, &mut out);
        assert_eq!(out, input);
    }
}
