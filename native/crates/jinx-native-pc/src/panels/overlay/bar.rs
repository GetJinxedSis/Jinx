//! Tier 2 horizontal Carbon telemetry bar (`~34 px` top-center strip):
//! `FPS | FG | ms | 1% low | VRAM MiB | VRS <mode>`.

use super::super::page::Colour;
use super::super::theme as carbon;
use super::draw::{Face, Ground, Sheet, layout_scale, s, text_px};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Bar {
    segments: Vec<Vec<(String, Tone)>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tone {
    Accent,
    Ok,
    Value,
    Label,
    Warn,
}

impl Bar {
    pub(super) fn build(
        frame_ms: Option<f32>,
        low_1pct_ms: Option<f32>,
        fg_fps: Option<u32>,
        vram_used_mib: Option<u64>,
        vram_budget_mib: Option<u64>,
        vrs_label: &'static str,
    ) -> Bar {
        let rate = |ms: f32| format!("{:.0}", 1000.0 / ms.max(0.001));
        let mut segments = Vec::new();
        segments.push(vec![
            (frame_ms.map_or("-".into(), rate), Tone::Accent),
            ("FPS".into(), Tone::Label),
        ]);
        if let Some(fg) = fg_fps {
            segments.push(vec![("FG".into(), Tone::Label), (fg.to_string(), Tone::Ok)]);
        }
        if let Some(ms) = frame_ms {
            segments.push(vec![(format!("{ms:.1}"), Tone::Value), ("ms".into(), Tone::Label)]);
        }
        if let Some(low) = low_1pct_ms {
            segments.push(vec![("1%".into(), Tone::Label), (rate(low), Tone::Value)]);
        }
        if let Some(used) = vram_used_mib {
            let over = vram_budget_mib.is_some_and(|b| b > 0 && used * 100 >= b * 95);
            let txt = match vram_budget_mib {
                Some(b) if b > 0 => format!("{used}/{b} MB"),
                _ => format!("{used} MB"),
            };
            segments.push(vec![
                ("VRAM".into(), Tone::Label),
                (txt, if over { Tone::Warn } else { Tone::Value }),
            ]);
        }
        segments.push(vec![("VRS".into(), Tone::Label), (vrs_label.into(), Tone::Accent)]);
        Bar { segments }
    }

    pub(super) fn paint(&self, pct: u32, ground: &Ground) -> Result<([u32; 2], Vec<u32>), String> {
        let pal = carbon::current();
        let of = |base| s(base, layout_scale(pct));
        let look = |tone: Tone| -> (Face, Colour) {
            match tone {
                Tone::Accent => (Face(text_px(17, pct), true), pal.accent_hi),
                Tone::Ok => (Face(text_px(16, pct), true), pal.ok),
                Tone::Value => (Face(text_px(15, pct), true), pal.text),
                Tone::Label => (Face(text_px(12, pct), false), pal.text_sec),
                Tone::Warn => (Face(text_px(15, pct), true), pal.warn),
            }
        };
        let (pad, gap, apart, high) = (of(12), of(5), of(10), of(34));
        let mut measure = Sheet::new([1, 1], ground, pct)?;
        let widths: Vec<Vec<u32>> = self
            .segments
            .iter()
            .map(|seg| seg.iter().map(|(t, k)| measure.width(t, look(*k).0).max(0) as u32).collect())
            .collect();
        let inside: u32 = widths
            .iter()
            .map(|seg| seg.iter().sum::<u32>() + gap * seg.len().saturating_sub(1) as u32)
            .sum();
        let size = [inside + 2 * pad + 2 * apart * self.segments.len().saturating_sub(1) as u32, high];
        let mut c = Sheet::new(size, ground, pct)?;
        let (mut x, mid) = (pad, (high + of(2)) / 2);
        for (i, (seg, w)) in self.segments.iter().zip(&widths).enumerate() {
            if i > 0 {
                x += apart;
                c.fill([x, mid.saturating_sub(of(7))], [x + 1, mid + of(7)], pal.border);
                x += apart;
            }
            for (k, ((text, tone), tw)) in seg.iter().zip(w).enumerate() {
                if k > 0 {
                    x += gap;
                }
                let (face, colour) = look(*tone);
                c.text([x as i32, mid as i32], text, face, colour, false);
                x += *tw;
            }
        }
        Ok((c.size, c.texels()))
    }
}

#[cfg(test)]
mod tests {
    use super::super::look::Look;
    use super::*;

    #[test]
    fn bar_paints_compact_horizontal_strip() {
        let bar = Bar::build(Some(21.0), Some(30.0), Some(48), Some(4720), Some(5854), "Safe");
        let ([w, h], texels) = bar.paint(100, &Look::default().ground()).unwrap();
        assert!(w > 220 && h >= 30 && h <= 44, "unexpected bar size {w}x{h}");
        assert_eq!(texels.len(), (w * h) as usize);
    }
}
