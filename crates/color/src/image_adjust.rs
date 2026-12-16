//! Non-destructive adjustments to a placed image: the settings a graphic keeps beside its original
//! pixels, and the pixel operation that applies them for the canvas and for PDF export alike (one
//! function, so the preview and the output cannot disagree).
//!
//! The pipeline runs on 8-bit sRGB samples, in this order: exposure, brightness and contrast,
//! levels, the tone curve (these four as one lookup table shared by the three channels), colour
//! balance, hue and saturation, and last the grayscale conversion. An adjustment that is at its
//! neutral value costs nothing, and `enabled: false` leaves the settings in place but the image as
//! it is, so an adjustment can be switched off and on without losing its values.

use craft_color_transform::curve::MonotoneCurve;
use serde::{Deserialize, Serialize};

/// Input and output levels with a midtone gamma, as fractions of the range (0 black, 1 white).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Levels {
    pub in_black: f64,
    pub in_white: f64,
    /// Midtone gamma: above 1 lightens the midtones, below 1 darkens them.
    pub gamma: f64,
    pub out_black: f64,
    pub out_white: f64,
}

impl Default for Levels {
    fn default() -> Self {
        Levels { in_black: 0.0, in_white: 1.0, gamma: 1.0, out_black: 0.0, out_white: 1.0 }
    }
}

impl Levels {
    pub fn is_neutral(&self) -> bool {
        *self == Levels::default()
    }
}

/// Colour shifts for the shadows, midtones and highlights, each as red, green, blue in -100..100.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ColorBalance {
    pub shadows: [f64; 3],
    pub midtones: [f64; 3],
    pub highlights: [f64; 3],
}

impl ColorBalance {
    pub fn is_neutral(&self) -> bool {
        [self.shadows, self.midtones, self.highlights].iter().all(|t| t.iter().all(|v| *v == 0.0))
    }
}

/// The adjustments a graphic carries.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageAdjust {
    /// Off keeps the settings but shows the image as it is.
    pub enabled: bool,
    /// Exposure in stops (-5..5), applied in linear light.
    pub exposure: f64,
    /// -100..100.
    pub brightness: f64,
    /// -100..100.
    pub contrast: f64,
    pub levels: Levels,
    /// The composite tone curve through (input, output) points in 0..1; empty is a straight line.
    pub curve: Vec<(f64, f64)>,
    pub color_balance: ColorBalance,
    /// Degrees, -180..180.
    pub hue: f64,
    /// -100 (grey) .. 100 (twice as saturated).
    pub saturation: f64,
    /// Convert to grayscale (applied last).
    pub grayscale: bool,
}

impl Default for ImageAdjust {
    fn default() -> Self {
        ImageAdjust {
            enabled: true,
            exposure: 0.0,
            brightness: 0.0,
            contrast: 0.0,
            levels: Levels::default(),
            curve: Vec::new(),
            color_balance: ColorBalance::default(),
            hue: 0.0,
            saturation: 0.0,
            grayscale: false,
        }
    }
}

fn srgb_to_linear(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(v: f64) -> f64 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

impl ImageAdjust {
    /// Every setting is at its neutral value (the image would come out as it went in).
    pub fn is_neutral(&self) -> bool {
        self.exposure == 0.0
            && self.brightness == 0.0
            && self.contrast == 0.0
            && self.levels.is_neutral()
            && self.curve_is_neutral()
            && self.color_balance.is_neutral()
            && self.hue == 0.0
            && self.saturation == 0.0
            && !self.grayscale
    }

    /// Whether applying these settings changes pixels.
    pub fn is_active(&self) -> bool {
        self.enabled && !self.is_neutral()
    }

    fn curve_is_neutral(&self) -> bool {
        self.curve.is_empty() || MonotoneCurve::new(&self.curve).is_identity()
    }

    /// Limits every setting to its range, so a command or a file with a wild value cannot make a
    /// lookup table of NaNs.
    pub fn clamped(&self) -> ImageAdjust {
        let f = |v: f64, lo: f64, hi: f64| if v.is_finite() { v.clamp(lo, hi) } else { 0.0 };
        let mut o = self.clone();
        o.exposure = f(o.exposure, -5.0, 5.0);
        o.brightness = f(o.brightness, -100.0, 100.0);
        o.contrast = f(o.contrast, -100.0, 100.0);
        o.hue = f(o.hue, -180.0, 180.0);
        o.saturation = f(o.saturation, -100.0, 100.0);
        let l = &mut o.levels;
        l.in_black = f(l.in_black, 0.0, 0.99);
        l.in_white = f(l.in_white, l.in_black + 0.01, 1.0);
        l.gamma = if l.gamma.is_finite() { l.gamma.clamp(0.1, 10.0) } else { 1.0 };
        l.out_black = f(l.out_black, 0.0, 1.0);
        l.out_white = f(l.out_white, 0.0, 1.0);
        for t in [&mut o.color_balance.shadows, &mut o.color_balance.midtones, &mut o.color_balance.highlights] {
            t.iter_mut().for_each(|v| *v = f(*v, -100.0, 100.0));
        }
        o.curve.retain(|(x, y)| x.is_finite() && y.is_finite());
        o.curve.iter_mut().for_each(|(x, y)| (*x, *y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
        o
    }

    /// The one lookup table the tone steps share, 256 entries of 8-bit output.
    fn tone_table(&self) -> [u8; 256] {
        let curve = (!self.curve_is_neutral()).then(|| MonotoneCurve::new(&self.curve));
        let gain = 2f64.powf(self.exposure);
        let contrast = self.contrast / 100.0 * 255.0;
        let factor = (259.0 * (contrast + 255.0)) / (255.0 * (259.0 - contrast));
        let l = &self.levels;
        let mut table = [0u8; 256];
        for (i, out) in table.iter_mut().enumerate() {
            let mut v = i as f64 / 255.0;
            if self.exposure != 0.0 {
                v = linear_to_srgb(srgb_to_linear(v) * gain);
            }
            v = (v + self.brightness / 200.0).clamp(0.0, 1.0);
            if self.contrast != 0.0 {
                v = (factor * (v - 0.5) + 0.5).clamp(0.0, 1.0);
            }
            if !l.is_neutral() {
                let x = ((v - l.in_black) / (l.in_white - l.in_black)).clamp(0.0, 1.0);
                v = l.out_black + x.powf(1.0 / l.gamma) * (l.out_white - l.out_black);
            }
            if let Some(c) = &curve {
                v = c.eval(v.clamp(0.0, 1.0));
            }
            *out = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        table
    }

    /// Apply to straight (not premultiplied) 8-bit RGBA samples in place; alpha is untouched.
    /// Nothing happens when the adjustments are neutral or switched off.
    pub fn apply_rgba8(&self, pixels: &mut [u8]) {
        if !self.is_active() {
            return;
        }
        let a = self.clamped();
        let table = a.tone_table();
        let tone = a.exposure != 0.0 || a.brightness != 0.0 || a.contrast != 0.0 || !a.levels.is_neutral() || !a.curve_is_neutral();
        let balance = (!a.color_balance.is_neutral()).then_some(a.color_balance);
        let colour = a.hue != 0.0 || a.saturation != 0.0;
        // Hue turns the chroma plane (YIQ) and saturation scales it; a grey has no chroma, so it
        // comes back exactly as it went in.
        let (sin, cos) = a.hue.to_radians().sin_cos();
        let sat = 1.0 + a.saturation / 100.0;
        for px in pixels.chunks_exact_mut(4) {
            let mut c = [px[0], px[1], px[2]];
            if tone {
                c = c.map(|v| table[v as usize]);
            }
            if balance.is_some() || colour || a.grayscale {
                let mut f = c.map(|v| f64::from(v) / 255.0);
                let luma = 0.2126 * f[0] + 0.7152 * f[1] + 0.0722 * f[2];
                if let Some(b) = balance {
                    let shadow = (1.0 - luma) * (1.0 - luma);
                    let high = luma * luma;
                    let mid = (1.0 - shadow - high).max(0.0);
                    for (i, v) in f.iter_mut().enumerate() {
                        *v += (b.shadows[i] * shadow + b.midtones[i] * mid + b.highlights[i] * high) / 100.0 * 0.25;
                    }
                }
                if colour {
                    let [r, g, b] = f.map(|v| v.clamp(0.0, 1.0));
                    let y = 0.299 * r + 0.587 * g + 0.114 * b;
                    let i = 0.595_716 * r - 0.274_453 * g - 0.321_263 * b;
                    let q = 0.211_456 * r - 0.522_591 * g + 0.311_135 * b;
                    let (i, q) = ((i * cos - q * sin) * sat, (i * sin + q * cos) * sat);
                    f = [y + 0.9563 * i + 0.6210 * q, y - 0.2721 * i - 0.6474 * q, y - 1.1070 * i + 1.7046 * q];
                }
                if a.grayscale {
                    let grey = 0.2126 * f[0] + 0.7152 * f[1] + 0.0722 * f[2];
                    f = [grey; 3];
                }
                c = f.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            px[..3].copy_from_slice(&c);
        }
    }

    /// A key that changes whenever the pixels this would produce could: for caches.
    pub fn cache_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let bits = |v: f64| v.to_bits();
        let a = self.clamped();
        (a.enabled, bits(a.exposure), bits(a.brightness), bits(a.contrast), bits(a.hue), bits(a.saturation), a.grayscale).hash(&mut h);
        for v in [a.levels.in_black, a.levels.in_white, a.levels.gamma, a.levels.out_black, a.levels.out_white] {
            bits(v).hash(&mut h);
        }
        for (x, y) in &a.curve {
            (bits(*x), bits(*y)).hash(&mut h);
        }
        for t in [a.color_balance.shadows, a.color_balance.midtones, a.color_balance.highlights] {
            t.iter().for_each(|v| bits(*v).hash(&mut h));
        }
        h.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(a: &ImageAdjust, rgba: [u8; 4]) -> [u8; 4] {
        let mut px = rgba;
        a.apply_rgba8(&mut px);
        px
    }

    #[test]
    fn neutral_and_disabled_adjustments_leave_every_pixel_alone() {
        let px = [12, 130, 250, 77];
        assert_eq!(run(&ImageAdjust::default(), px), px);
        let off = ImageAdjust { enabled: false, exposure: 2.0, saturation: -100.0, ..Default::default() };
        assert!(!off.is_active() && !off.is_neutral(), "the settings are kept");
        assert_eq!(run(&off, px), px, "but not applied");
    }

    #[test]
    fn exposure_brightness_and_contrast_move_tones_in_their_own_direction() {
        let mid = [128, 128, 128, 255];
        let lighter = run(&ImageAdjust { exposure: 1.0, ..Default::default() }, mid);
        let darker = run(&ImageAdjust { exposure: -1.0, ..Default::default() }, mid);
        assert!(darker[0] < mid[0] && mid[0] < lighter[0], "{darker:?} {mid:?} {lighter:?}");
        assert!(run(&ImageAdjust { brightness: 40.0, ..Default::default() }, mid)[0] > mid[0]);
        let dark = [60, 60, 60, 255];
        let light = [200, 200, 200, 255];
        let c = ImageAdjust { contrast: 50.0, ..Default::default() };
        assert!(run(&c, dark)[0] < dark[0] && run(&c, light)[0] > light[0], "contrast spreads the tones");
        assert_eq!(run(&c, mid)[3], 255, "alpha is never touched");
    }

    #[test]
    fn levels_curves_and_grayscale_do_what_their_settings_say() {
        let l = ImageAdjust { levels: Levels { in_black: 0.25, in_white: 0.75, ..Default::default() }, ..Default::default() };
        assert_eq!(run(&l, [64, 64, 64, 255])[0], 0, "at or below the input black");
        assert_eq!(run(&l, [192, 192, 192, 255])[0], 255, "at or above the input white");
        let inverted = ImageAdjust { curve: vec![(0.0, 1.0), (1.0, 0.0)], ..Default::default() };
        let out = run(&inverted, [0, 255, 100, 9]);
        assert!(out[0] >= 254 && out[1] <= 1 && (out[2] as i32 - 155).abs() <= 3 && out[3] == 9, "{out:?}");
        let grey = run(&ImageAdjust { grayscale: true, ..Default::default() }, [200, 30, 90, 255]);
        assert!(grey[0] == grey[1] && grey[1] == grey[2], "{grey:?}");
    }

    #[test]
    fn hue_saturation_and_colour_balance_change_colour_not_neutral_greys() {
        let grey = [120, 120, 120, 255];
        assert_eq!(run(&ImageAdjust { hue: 90.0, saturation: 50.0, ..Default::default() }, grey), grey, "a grey has no hue");
        let red = [200, 40, 40, 255];
        let turned = run(&ImageAdjust { hue: 180.0, ..Default::default() }, red);
        assert!(turned[0] < turned[2] && turned[0] < turned[1], "red turned half way round is blue-green: {turned:?}");
        let flat = run(&ImageAdjust { saturation: -100.0, ..Default::default() }, red);
        assert!(flat[0].abs_diff(flat[1]) <= 1 && flat[1].abs_diff(flat[2]) <= 1, "{flat:?}");
        let warm = ImageAdjust { color_balance: ColorBalance { midtones: [60.0, 0.0, -60.0], ..Default::default() }, ..Default::default() };
        let w = run(&warm, [128, 128, 128, 255]);
        assert!(w[0] > w[1] && w[1] > w[2], "{w:?}");
    }

    #[test]
    fn wild_settings_are_limited_and_the_key_follows_the_settings() {
        let wild = ImageAdjust { exposure: f64::NAN, contrast: 1e9, levels: Levels { gamma: -3.0, in_white: 0.0, ..Default::default() }, ..Default::default() };
        let out = run(&wild, [10, 100, 200, 255]);
        assert_eq!(out[3], 255);
        let (a, b) = (ImageAdjust::default(), ImageAdjust { saturation: 1.0, ..Default::default() });
        assert_ne!(a.cache_key(), b.cache_key());
        assert_eq!(b.cache_key(), b.clone().cache_key());
        let json = serde_json::to_value(&b).unwrap();
        assert_eq!(serde_json::from_value::<ImageAdjust>(json).unwrap(), b);
        assert_eq!(serde_json::from_str::<ImageAdjust>("{}").unwrap(), a, "a file may name only what it changes");
    }
}
