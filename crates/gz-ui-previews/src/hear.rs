//! A sound as the mix of the game makes it: the volume of its bus and what is left of its highs.
//! The Mixer plays such a copy of a sound (docs/UI_DESIGN.md, section 6, "Mixer"); it is made on the
//! pools, a frame only hands it to the player.

use gz_fmt_sound::Pcm;

/// The tone, in Hz, above which `highs` of a state takes from a sound.
pub const SHELF_HZ: f64 = 5000.0;
/// The least the shelf leaves: a gain of nothing has no filter.
const LEAST: f64 = 0.001;

/// What a sound goes through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    /// A gain: 1 leaves the sound as it is.
    pub volume: f64,
    /// What is left of the tones above [`SHELF_HZ`], a share.
    pub highs: f64,
}

/// A second order filter, its first coefficient divided out.
#[derive(Clone, Copy, Debug)]
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
}

impl Filter {
    /// A high shelf of slope 1: `gain` far above [`SHELF_HZ`], 1 far below it.
    fn high_shelf(rate: u32, gain: f64) -> Self {
        let rate = f64::from(rate.max(1));
        // a sound of a low rate has no such tones: the shelf stands at the end of those it has
        let w = std::f64::consts::TAU * SHELF_HZ.min(rate * 0.49) / rate;
        let (sin, cos) = w.sin_cos();
        let a = gain.max(LEAST).sqrt();
        let slope = 2.0 * a.sqrt() * (sin * std::f64::consts::FRAC_1_SQRT_2);
        let (up, down) = (a + 1.0, a - 1.0);
        let a0 = up - down * cos + slope;
        Self {
            b: [
                a * (up + down * cos + slope) / a0,
                -2.0 * a * (down + up * cos) / a0,
                a * (up + down * cos - slope) / a0,
            ],
            a: [2.0 * (down - up * cos) / a0, (up - down * cos - slope) / a0],
        }
    }
}

/// The two samples a channel of a filter remembers.
#[derive(Clone, Copy, Debug, Default)]
struct Memory([f64; 2]);

impl Memory {
    fn next(&mut self, f: &Filter, x: f64) -> f64 {
        let y = f.b[0] * x + self.0[0];
        self.0 = [f.b[1] * x - f.a[0] * y + self.0[1], f.b[2] * x - f.a[1] * y];
        y
    }
}

/// A sound through `levels`, and whether it was turned down as a whole because it would have
/// clipped. Long work for a long sound: run it on the pools.
#[must_use]
pub fn through(pcm: &Pcm, levels: Levels) -> (Pcm, bool) {
    let channels = usize::from(pcm.channels.max(1));
    let volume = levels.volume.max(0.0);
    let shelf = (levels.highs < 1.0).then(|| Filter::high_shelf(pcm.rate, levels.highs));
    let mut memory = vec![Memory::default(); channels];
    let mut out: Vec<f32> = Vec::with_capacity(pcm.samples.len());
    let mut peak = 0.0f64;
    for frame in pcm.samples.chunks(channels) {
        for (sample, m) in frame.iter().zip(&mut memory) {
            let x = f64::from(*sample) * volume;
            let y = shelf.as_ref().map_or(x, |f| m.next(f, x));
            peak = peak.max(y.abs());
            out.push(y as f32);
        }
    }
    let most = f64::from(i16::MAX);
    let limited = peak > most;
    let down = if limited { most / peak } else { 1.0 };
    let samples = out.into_iter().map(|y| (f64::from(y) * down).round() as i16).collect();
    (Pcm { channels: pcm.channels, rate: pcm.rate, samples }, limited)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 44100;

    /// Half a second of a tone.
    fn tone(hz: f64, loud: f64) -> Pcm {
        let step = std::f64::consts::TAU * hz / f64::from(RATE);
        let samples = (0..RATE / 2).map(|i| ((f64::from(i) * step).sin() * loud) as i16).collect();
        Pcm { channels: 1, rate: RATE, samples }
    }

    /// The loudest sample once the filter has settled.
    fn peak(pcm: &Pcm) -> f64 {
        pcm.samples.iter().skip(2000).map(|s| f64::from(*s).abs()).fold(0.0, f64::max)
    }

    #[test]
    fn the_shelf_takes_the_highs_and_leaves_the_lows() {
        let half = |hz: f64, highs: f64| {
            let sound = tone(hz, 10000.0);
            peak(&through(&sound, Levels { volume: 1.0, highs }).0) / peak(&sound)
        };
        assert!((half(100.0, 0.2) - 1.0).abs() < 0.02, "{}", half(100.0, 0.2));
        assert!((half(18000.0, 0.2) - 0.2).abs() < 0.03, "{}", half(18000.0, 0.2));
        // in the middle of the shelf half of its decibels are gone
        assert!((half(5000.0, 0.25) - 0.5).abs() < 0.03, "{}", half(5000.0, 0.25));
        assert!(half(18000.0, 0.0) < 0.03);
        assert!((half(18000.0, 1.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_volume_is_a_gain_and_a_loud_sound_is_turned_down_whole() {
        let sound = tone(440.0, 10000.0);
        let (quiet, limited) = through(&sound, Levels { volume: 0.5, highs: 1.0 });
        assert!(!limited && (peak(&quiet) / peak(&sound) - 0.5).abs() < 0.001);
        let (loud, limited) = through(&sound, Levels { volume: 4.0, highs: 1.0 });
        assert!(limited && (peak(&loud) - f64::from(i16::MAX)).abs() < 40.0);
        // turned down, not cut: the wave keeps its form
        let at = |pcm: &Pcm, i: usize| f64::from(pcm.samples[i]) / peak(pcm);
        assert!((2000..2100).all(|i| (at(&loud, i) - at(&sound, i)).abs() < 0.001));
        assert_eq!((loud.channels, loud.rate, loud.samples.len()), (1, RATE, sound.samples.len()));
    }

    #[test]
    fn channels_are_filtered_apart_and_a_low_rate_is_no_trouble() {
        let left = tone(100.0, 8000.0);
        let samples = left.samples.iter().flat_map(|s| [*s, 0]).collect();
        let stereo = Pcm { channels: 2, rate: RATE, samples };
        let (out, _) = through(&stereo, Levels { volume: 1.0, highs: 0.1 });
        assert!(out.samples.iter().skip(1).step_by(2).all(|s| *s == 0));
        let low = Pcm { channels: 1, rate: 8000, samples: vec![1000; 800] };
        let (out, _) = through(&low, Levels { volume: 1.0, highs: 0.1 });
        assert!((f64::from(out.samples[799]) - 1000.0).abs() < 2.0);
    }
}
