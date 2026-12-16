//! A placed image's non-destructive adjustments (`Graphic.adjust`) applied to the pixels the canvas
//! draws. The pixel operation is `designcraft_color::image_adjust::ImageAdjust::apply_rgba8`, the
//! same one PDF export uses, so the preview and the output agree. The original decode is never
//! touched: the adjusted copy is a separate pixmap, remembered while its settings stay the same.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use designcraft_color::image_adjust::ImageAdjust;
use vello_cpu::Pixmap;
use vello_cpu::color::PremulRgba8;

/// Memory the adjusted copies may use; all are forgotten beyond it.
const BUDGET: usize = 96 << 20;

type Entry = (Arc<Pixmap>, Arc<Pixmap>);
/// (source pixmap address, settings key) → (the source, kept alive so its address stays a key; the adjusted copy).
static CACHE: Mutex<Option<(HashMap<(usize, u64), Entry>, usize)>> = Mutex::new(None);

/// `pm` with `adjust` applied. Returns `pm` itself when the adjustments change nothing.
pub(crate) fn adjusted(pm: &Arc<Pixmap>, adjust: &ImageAdjust) -> Arc<Pixmap> {
    if !adjust.is_active() {
        return pm.clone();
    }
    let key = (Arc::as_ptr(pm) as usize, adjust.cache_key());
    if let Some((_, done)) = CACHE.lock().unwrap_or_else(PoisonError::into_inner).as_ref().and_then(|(map, _)| map.get(&key)) {
        return done.clone();
    }
    let out = Arc::new(apply(pm, adjust));
    let bytes = (pm.width() as usize).saturating_mul(pm.height() as usize).saturating_mul(8);
    if bytes <= BUDGET {
        let mut guard = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
        let (map, used) = guard.get_or_insert_with(|| (HashMap::new(), 0));
        if used.saturating_add(bytes) > BUDGET {
            map.clear();
            *used = 0;
        }
        *used += bytes;
        map.insert(key, (pm.clone(), out.clone()));
    }
    out
}

/// The pixmap's premultiplied pixels run through the adjustment as straight colour, then premultiplied again.
fn apply(pm: &Pixmap, adjust: &ImageAdjust) -> Pixmap {
    let mut straight: Vec<u8> = Vec::with_capacity(pm.data().len() * 4);
    for p in pm.data() {
        if p.a == 0 {
            straight.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let un = |v: u8| ((u16::from(v) * 255 + u16::from(p.a) / 2) / u16::from(p.a)).min(255) as u8;
            straight.extend_from_slice(&[un(p.r), un(p.g), un(p.b), p.a]);
        }
    }
    adjust.apply_rgba8(&mut straight);
    let data: Vec<PremulRgba8> = straight
        .chunks_exact(4)
        .map(|c| {
            let m = |v: u8| ((u16::from(v) * u16::from(c[3]) + 127) / 255) as u8;
            PremulRgba8 { r: m(c[0]), g: m(c[1]), b: m(c[2]), a: c[3] }
        })
        .collect();
    Pixmap::from_parts(data, pm.width(), pm.height())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixmap(rgba: [u8; 4]) -> Arc<Pixmap> {
        Arc::new(Pixmap::from_parts(vec![PremulRgba8 { r: rgba[0], g: rgba[1], b: rgba[2], a: rgba[3] }; 4], 2, 2))
    }

    #[test]
    fn adjusting_leaves_the_original_and_follows_the_settings() {
        let src = pixmap([100, 100, 100, 255]);
        let neutral = adjusted(&src, &ImageAdjust::default());
        assert!(Arc::ptr_eq(&neutral, &src), "no adjustment, no copy");
        let lighter = adjusted(&src, &ImageAdjust { brightness: 40.0, ..Default::default() });
        assert!(lighter.data()[0].r > 100 && src.data()[0].r == 100, "a copy is lighter, the original is as it was");
        let again = adjusted(&src, &ImageAdjust { brightness: 40.0, ..Default::default() });
        assert!(Arc::ptr_eq(&lighter, &again), "the same settings reuse the copy");
        let darker = adjusted(&src, &ImageAdjust { brightness: -40.0, ..Default::default() });
        assert!(darker.data()[0].r < 100, "other settings give other pixels");
    }

    #[test]
    fn transparency_survives_premultiplication() {
        let half = pixmap([200, 100, 50, 128]);
        let out = adjusted(&half, &ImageAdjust { hue: 120.0, ..Default::default() });
        assert!(out.data().iter().all(|p| p.a == 128 && p.r <= p.a && p.g <= p.a && p.b <= p.a));
    }
}
