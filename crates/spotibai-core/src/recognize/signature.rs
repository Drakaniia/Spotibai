// Ported from OpenTune (GPL-3.0): core/src/main/java/com/opentune/data/recognize/Signature.kt. Modified for Spotibai, 2026-12-05.
//
// An audio fingerprint in the form Shazam's lookup reads: the strongest peaks of a short
// recording's spectrum, in four frequency bands, packed into its binary signature format.
//
// This follows SongRec (https://github.com/marin-m/SongRec, GPL-3.0), which worked out the
// format: 16 kHz mono audio, a 2048-point FFT every 128 samples, the peaks spread across
// neighbouring bins and frames, then kept only where a bin stands above everything around it
// in both frequency and time.

use std::f64::consts::PI;

/// Sample rate every signature is built from.
pub const SAMPLE_RATE: u32 = 16_000;

const WINDOW: usize = 2048;
const BINS: usize = 1025;
const STEP: usize = 128;
const RING: usize = 256;
const FORMER: [isize; 3] = [-1, -3, -6];
const NEIGHBOURS: [isize; 8] = [-10, -7, -4, -3, 1, 2, 5, 8];
const OTHER_FRAMES: [isize; 14] = [
    -53, -45, 165, 172, 179, 186, 193, 200, 214, 221, 228, 235, 242, 249,
];

#[derive(Debug, Clone, Copy)]
struct Peak {
    pass: i32,
    magnitude: i32,
    bin: i32,
}

pub struct Signature {
    samples: Vec<i16>,
    samples_at: usize,
    /// `RING` rows of `BINS` magnitudes, flat.
    ffts: Vec<f32>,
    fft_at: usize,
    spread: Vec<f32>,
    spread_at: usize,
    spread_written: i32,
    sample_count: u64,
    /// Peaks per band (0..4), in the order they were found.
    peaks: [Vec<Peak>; 4],
    hann: Vec<f64>,
    re: Vec<f64>,
    im: Vec<f64>,
    pending: [i16; STEP],
    pending_count: usize,
}

impl Default for Signature {
    fn default() -> Self {
        Self::new()
    }
}

impl Signature {
    pub fn new() -> Self {
        // numpy's hanning(2050) without its two zero ends.
        let hann = (0..WINDOW)
            .map(|k| 0.5 - 0.5 * (2.0 * PI * (k as f64 + 1.0) / 2049.0).cos())
            .collect();
        Self {
            samples: vec![0; WINDOW],
            samples_at: 0,
            ffts: vec![0.0; RING * BINS],
            fft_at: 0,
            spread: vec![0.0; RING * BINS],
            spread_at: 0,
            spread_written: 0,
            sample_count: 0,
            peaks: Default::default(),
            hann,
            re: vec![0.0; WINDOW],
            im: vec![0.0; WINDOW],
            pending: [0; STEP],
            pending_count: 0,
        }
    }

    /// Adds 16 kHz mono samples. Any that don't make up a whole 128 wait for the next call.
    pub fn add(&mut self, pcm: &[i16]) {
        for &sample in pcm {
            self.pending[self.pending_count] = sample;
            self.pending_count += 1;
            if self.pending_count == STEP {
                for k in 0..STEP {
                    self.samples[(self.samples_at + k) % WINDOW] = self.pending[k];
                }
                self.samples_at = (self.samples_at + STEP) % WINDOW;
                self.sample_count += STEP as u64;
                self.pending_count = 0;
                self.fft();
                self.spread_peaks();
                if self.spread_written >= 46 {
                    self.find_peaks();
                }
            }
        }
    }

    /// How many samples have gone in (whole steps only).
    pub fn sample_count(&self) -> u64 {
        self.sample_count
    }

    /// How long the recording is, in milliseconds.
    pub fn duration_ms(&self) -> u64 {
        self.sample_count * 1000 / u64::from(SAMPLE_RATE)
    }

    /// How many peaks have been found so far; a few dozen is enough to look up.
    pub fn peak_count(&self) -> usize {
        self.peaks.iter().map(Vec::len).sum()
    }

    fn row(at: isize) -> usize {
        at.rem_euclid(RING as isize) as usize * BINS
    }

    fn fft(&mut self) {
        // The last 2048 samples, oldest first, through a Hann window.
        for k in 0..WINDOW {
            self.re[k] = f64::from(self.samples[(self.samples_at + k) % WINDOW]) * self.hann[k];
            self.im[k] = 0.0;
        }
        transform(&mut self.re, &mut self.im);
        let base = self.fft_at * BINS;
        let out = &mut self.ffts[base..base + BINS];
        for (k, slot) in out.iter_mut().enumerate() {
            let power = (self.re[k] * self.re[k] + self.im[k] * self.im[k]) / f64::from(1 << 17);
            *slot = (power as f32).max(1e-10);
        }
        self.fft_at = (self.fft_at + 1) % RING;
    }

    fn spread_peaks(&mut self) {
        let origin = Self::row(self.fft_at as isize - 1);
        let s = self.spread_at * BINS;
        self.spread[s..s + BINS].copy_from_slice(&self.ffts[origin..origin + BINS]);
        for p in 0..BINS {
            if p < BINS - 2 {
                let v = self.spread[s + p]
                    .max(self.spread[s + p + 1].max(self.spread[s + p + 2]));
                self.spread[s + p] = v;
            }
            let mut top = self.spread[s + p];
            for back in FORMER {
                let former = Self::row(self.spread_at as isize + back);
                top = self.spread[former + p].max(top);
                self.spread[former + p] = top;
            }
        }
        self.spread_at = (self.spread_at + 1) % RING;
        self.spread_written += 1;
    }

    fn find_peaks(&mut self) {
        let f46 = Self::row(self.fft_at as isize - 46);
        let s49 = Self::row(self.spread_at as isize - 49);
        let floor = 1.0_f32 / 64.0;
        let level = |v: f32| v.max(floor).ln() * 1477.3 + 6144.0;
        for bin in 10..1015 {
            let v = self.ffts[f46 + bin];
            if v < floor || v < self.spread[s49 + bin - 1] {
                continue;
            }
            let mut near = 0.0_f32;
            for o in NEIGHBOURS {
                near = self.spread[(s49 as isize + bin as isize + o) as usize].max(near);
            }
            if v <= near {
                continue;
            }
            let mut around = near;
            for o in OTHER_FRAMES {
                let row = Self::row(self.spread_at as isize + o);
                around = self.spread[row + bin - 1].max(around);
            }
            if v <= around {
                continue;
            }

            let pass = self.spread_written - 46;
            let magnitude = level(v);
            let before = level(self.ffts[f46 + bin - 1]);
            let after = level(self.ffts[f46 + bin + 1]);
            let variation1 = magnitude * 2.0 - before - after;
            if variation1 <= 0.0 {
                continue;
            }
            let variation2 = (after - before) * 32.0 / variation1;
            let corrected = bin as f32 * 64.0 + variation2;
            let hz = corrected * (16000.0_f32 / 2.0 / 1024.0 / 64.0);
            let band = if hz > 250.0 && hz < 520.0 {
                0
            } else if hz > 520.0 && hz < 1450.0 {
                1
            } else if hz > 1450.0 && hz < 3500.0 {
                2
            } else if hz > 3500.0 && hz <= 5500.0 {
                3
            } else {
                continue;
            };
            self.peaks[band].push(Peak {
                pass,
                magnitude: magnitude as i32,
                bin: corrected as i32,
            });
        }
    }

    /// The signature, in Shazam's binary format.
    pub fn encode(&self) -> Vec<u8> {
        let mut contents = Vec::new();
        for (band, list) in self.peaks.iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            let mut body = Vec::with_capacity(list.len() * 5);
            let mut pass = 0;
            for p in list {
                if p.pass - pass >= 255 {
                    body.push(0xFF);
                    le32(&mut body, p.pass as u32);
                    pass = p.pass;
                }
                body.push((p.pass - pass) as u8);
                le16(&mut body, p.magnitude as u16);
                le16(&mut body, p.bin as u16);
                pass = p.pass;
            }
            le32(&mut contents, 0x6003_0040 + band as u32);
            le32(&mut contents, body.len() as u32);
            let padding = (4 - body.len() % 4) % 4;
            contents.extend_from_slice(&body);
            contents.resize(contents.len() + padding, 0);
        }
        let size = contents.len() as u32 + 8;
        let mut out = Vec::with_capacity(48 + contents.len());
        // The 48-byte header; the checksum goes in once the rest is known.
        le32(&mut out, 0xCAFE_2580);
        le32(&mut out, 0);
        le32(&mut out, size);
        le32(&mut out, 0x9411_9C00);
        for _ in 0..3 {
            le32(&mut out, 0);
        }
        le32(&mut out, 3 << 27); // 16 kHz
        for _ in 0..2 {
            le32(&mut out, 0);
        }
        le32(&mut out, (self.sample_count as f64 + 16000.0 * 0.24) as u32);
        le32(&mut out, (15 << 19) + 0x40000);
        le32(&mut out, 0x4000_0000);
        le32(&mut out, size);
        out.extend_from_slice(&contents);
        let crc = crc32fast::hash(&out[8..]);
        out[4..8].copy_from_slice(&crc.to_le_bytes());
        out
    }
}

fn le32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn le16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// In-place radix-2 FFT.
fn transform(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * PI / len as f64;
        let (wi, wr) = angle.sin_cos();
        let half = len / 2;
        let mut i = 0;
        while i < n {
            let mut cr = 1.0;
            let mut ci = 0.0;
            for k in 0..half {
                let (a, b) = (i + k, i + k + half);
                let ar = re[b] * cr - im[b] * ci;
                let ai = re[b] * ci + im[b] * cr;
                re[b] = re[a] - ar;
                im[b] = im[a] - ai;
                re[a] += ar;
                im[a] += ai;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            i += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Short notes, one every 120 ms, spread over all four bands: each one a clear peak.
    fn melody(seconds: usize) -> Vec<i16> {
        let notes = [
            330.0, 880.0, 2200.0, 4400.0, 440.0, 1200.0, 3000.0, 5000.0, 400.0, 700.0, 1800.0,
            3900.0,
        ];
        (0..16000 * seconds)
            .map(|i| {
                let slot = i / 1920;
                let in_slot = i % 1920;
                if in_slot > 960 {
                    0
                } else {
                    let f = notes[(slot * 5) % notes.len()];
                    ((2.0 * PI * f * i as f64 / 16000.0).sin() * 12000.0) as i16
                }
            })
            .collect()
    }

    fn i32_at(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn signature_has_shazams_layout() {
        let mut sig = Signature::new();
        let pcm = melody(6);
        // Fed in uneven pieces, as a microphone delivers it.
        let mut i = 0;
        let mut n = 1000;
        while i < pcm.len() {
            let end = pcm.len().min(i + n);
            sig.add(&pcm[i..end]);
            i = end;
            n = if n == 1000 { 777 } else { 1000 };
        }
        assert_eq!(sig.duration_ms(), 6000);
        assert!(sig.peak_count() > 20, "found {} peaks", sig.peak_count());
        let bytes = sig.encode();
        assert_eq!(i32_at(&bytes, 0), 0xCAFE_2580);
        assert_eq!(i32_at(&bytes, 12), 0x9411_9C00);
        assert_eq!(i32_at(&bytes, 28), 3 << 27);
        assert_eq!(i32_at(&bytes, 40), (96000.0 + 16000.0 * 0.24) as u32);
        assert_eq!(i32_at(&bytes, 8) as usize, bytes.len() - 48);
        assert_eq!(i32_at(&bytes, 48), 0x4000_0000);
        assert_eq!(i32_at(&bytes, 4), crc32fast::hash(&bytes[8..]));
        // Each band: its marker, its length, then the peaks padded to four bytes.
        let mut at = 56;
        let mut bands = Vec::new();
        while at < bytes.len() {
            let marker = i32_at(&bytes, at);
            assert_eq!(marker & 0xFFFF_FFF0, 0x6003_0040);
            bands.push(marker - 0x6003_0040);
            let length = i32_at(&bytes, at + 4) as usize;
            at += 8 + length + (4 - length % 4) % 4;
        }
        assert_eq!(at, bytes.len());
        assert_eq!(bands, vec![0, 1, 2, 3]);
    }

    #[test]
    fn silence_has_no_peaks() {
        let mut sig = Signature::new();
        sig.add(&vec![0; 16000 * 3]);
        assert_eq!(sig.peak_count(), 0);
        // An empty signature is still a well-formed 48-byte header with its checksum.
        let bytes = sig.encode();
        assert_eq!(bytes.len(), 48);
        assert_eq!(i32_at(&bytes, 8), 8);
        assert_eq!(i32_at(&bytes, 4), crc32fast::hash(&bytes[8..]));
    }

    #[test]
    fn peaks_land_in_the_band_of_their_tone() {
        // A steady 1 kHz tone only ever peaks in band 1 (520–1450 Hz), near bin 1000/7.8125.
        let pcm: Vec<i16> = (0..16000 * 3)
            .map(|i| ((2.0 * PI * 1000.0 * i as f64 / 16000.0).sin() * 10000.0) as i16)
            .collect();
        let mut sig = Signature::new();
        sig.add(&pcm);
        assert!(sig.peaks[0].is_empty() && sig.peaks[2].is_empty() && sig.peaks[3].is_empty());
        for p in &sig.peaks[1] {
            let hz = p.bin as f32 * (16000.0 / 2.0 / 1024.0 / 64.0);
            assert!((hz - 1000.0).abs() < 10.0, "peak at {hz} Hz");
        }
    }

    #[test]
    fn long_gaps_between_peaks_use_the_escape() {
        let mut sig = Signature::new();
        sig.peaks[2] = vec![
            Peak { pass: 3, magnitude: 0x1234, bin: 0x5678 },
            Peak { pass: 400, magnitude: 1, bin: 2 },
        ];
        let bytes = sig.encode();
        assert_eq!(i32_at(&bytes, 56), 0x6003_0042);
        assert_eq!(i32_at(&bytes, 60), 15);
        assert_eq!(
            &bytes[64..79],
            &[3, 0x34, 0x12, 0x78, 0x56, 0xFF, 0x90, 0x01, 0, 0, 0, 1, 0, 2, 0]
        );
        // Padded to four bytes.
        assert_eq!(bytes.len(), 64 + 16);
    }

    #[test]
    fn fft_matches_a_known_spectrum() {
        // A cosine at bin 2 of an 8-point transform puts n/2 in bin 2 and its mirror, bin 6.
        let mut re: Vec<f64> = (0..8).map(|k| (2.0 * PI * 2.0 * k as f64 / 8.0).cos()).collect();
        let mut im = vec![0.0; 8];
        transform(&mut re, &mut im);
        for (k, (r, i)) in re.iter().zip(&im).enumerate() {
            let mag = (r * r + i * i).sqrt();
            let want = if k == 2 || k == 6 { 4.0 } else { 0.0 };
            assert!((mag - want).abs() < 1e-9, "bin {k}: {mag}");
        }
    }
}
