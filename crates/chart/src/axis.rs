//! Value-axis scaling ("nice numbers") and label formatting.

use gridcraft_core::{DateSystem, Value, number_to_text};
use gridcraft_numfmt::{NumberFormat, display_region, format_value_in, localize_general};

/// Largest magnitude we plot; bigger values are clamped so ranges stay finite.
pub(crate) const MAX_ABS: f64 = 1e300;

/// A linear axis scale: `min..=max` with gridlines every `step`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// Logarithmic base (positions follow `log(v)`; ticks are its powers inside `min..=max`).
    pub log: Option<f64>,
    /// Higher values toward the origin side (Excel's "Values in reverse order").
    pub reversed: bool,
}

impl Scale {
    /// A linear, forward axis with no extent: the base for struct-update syntax.
    pub const LINEAR: Scale = Scale { min: 0.0, max: 1.0, step: 1.0, log: None, reversed: false };

    /// Tick values from `min` to `max` (at most 51).
    pub fn ticks(&self) -> Vec<f64> {
        if let Some(b) = self.log {
            let (lo, hi) = (self.min.log(b).round(), self.max.log(b).round());
            if self.min > 0.0 && hi >= lo {
                let n = ((hi - lo) as i64).clamp(0, 50);
                return (0..=n).map(|i| b.powi((lo as i64 + i) as i32)).collect();
            }
            return vec![self.min];
        }
        let span = self.max - self.min;
        if !(span.is_finite() && self.step.is_finite() && self.step > 0.0 && span > 0.0) {
            return vec![self.min];
        }
        let n = ((span / self.step).round() as i64).clamp(1, 50);
        (0..=n)
            .map(|i| {
                let v = self.min + i as f64 * self.step;
                // Snap away accumulated float error, but only onto a multiple of the step that is
                // really that close: a `min` off the step grid must keep its own ticks.
                let snapped = (v / self.step).round() * self.step;
                let v = if (snapped - v).abs() < self.step * 1e-9 { snapped } else { v };
                if v.abs() < self.step * 1e-9 { 0.0 } else { v }
            })
            .collect()
    }
    /// Position of `v` along the axis, 0 at `min`, 1 at `max` (clamped to a sane band).
    pub fn frac(&self, v: f64) -> f32 {
        let f = self.frac_forward(v);
        if self.reversed { 1.0 - f } else { f }
    }

    fn frac_forward(&self, v: f64) -> f32 {
        if let Some(b) = self.log {
            let (lo, hi) = (self.min.log(b), self.max.log(b));
            let span = hi - lo;
            if !(span.is_finite() && span > 0.0 && v.is_finite() && v > 0.0) {
                return -0.5;
            }
            return (((v.log(b) - lo) / span).clamp(-0.5, 1.5)) as f32;
        }
        let span = self.max - self.min;
        if !(span.is_finite() && span > 0.0 && v.is_finite()) {
            return 0.0;
        }
        (((v - self.min) / span).clamp(-0.5, 1.5)) as f32
    }
}

/// A "nice" step (1, 2 or 5 × 10ⁿ) giving at most 8 intervals over `range`.
fn nice_step(range: f64) -> f64 {
    if !(range.is_finite() && range > 0.0) {
        return 1.0;
    }
    let e = (range / 8.0).log10().floor();
    for k in [e - 1.0, e, e + 1.0, e + 2.0] {
        for m in [1.0, 2.0, 5.0] {
            let s = m * 10f64.powf(k);
            if s.is_finite() && s > 0.0 && range / s <= 8.0 + 1e-9 {
                return s;
            }
        }
    }
    range
}

/// Applies an axis's fixed settings on top of the automatic `auto` scale for data spanning
/// `lo..=hi`; `min_positive` is the smallest value above 0 (the base of a logarithmic axis).
///
/// A fixed minimum or maximum replaces that end (the other keeps its automatic place unless it
/// would cross the fixed one), a fixed major unit replaces the step, a logarithmic axis runs from
/// the base power at or below the smallest positive value to the one at or above the largest.
pub fn apply_scaling(auto: Scale, sc: &gridcraft_model::AxisScaling, lo: f64, hi: f64, min_positive: Option<f64>) -> Scale {
    let fixed = |v: Option<f64>| v.filter(|v| v.is_finite()).map(clean);
    let (fmin, fmax) = (fixed(sc.min), fixed(sc.max));
    if let Some(b) = sc.log() {
        let top = fmax.filter(|m| *m > 0.0).unwrap_or_else(|| {
            let h = if hi > 0.0 { hi } else { 1.0 };
            b.powf((h.log(b) - 1e-9).ceil())
        });
        let bottom = fmin.filter(|m| *m > 0.0).unwrap_or_else(|| {
            let l = min_positive.filter(|v| *v > 0.0).unwrap_or(1.0);
            b.powf(l.log(b).floor())
        });
        let (bottom, top) = if top > bottom { (bottom, top) } else { (bottom, bottom * b) };
        return Scale { min: bottom, max: top, step: bottom, log: Some(b), reversed: sc.reversed };
    }
    let mut min = fmin.unwrap_or(auto.min);
    let mut max = fmax.unwrap_or(auto.max);
    if fmin.is_some() && fmax.is_none() && max <= min {
        max = nice_scale(min, lo.max(hi).max(min + 1.0), false).max.max(min + 1.0);
    } else if fmax.is_some() && fmin.is_none() && min >= max {
        min = nice_scale(lo.min(hi).min(max - 1.0), max, false).min.min(max - 1.0);
    } else if max <= min {
        max = min + 1.0;
    }
    let span = max - min;
    let unit = sc.major_unit.filter(|u| u.is_finite() && *u > 0.0);
    let step = match unit {
        // Bounded so a tiny unit can't ask for millions of gridlines (`ticks` draws at most 51).
        Some(u) => u.max(span / 50.0),
        None if fmin.is_some() || fmax.is_some() => nice_step(span),
        None => auto.step,
    };
    Scale { min, max, step, log: None, reversed: sc.reversed }
}

pub(crate) fn clean(v: f64) -> f64 {
    if v.is_finite() { v.clamp(-MAX_ABS, MAX_ABS) } else { 0.0 }
}

/// Picks a "nice" scale (steps of 1, 2 or 5 × 10ⁿ, 4–9 gridlines) covering `lo..=hi`.
///
/// `force_zero` always includes 0 (columns, bars, areas). Otherwise 0 is still included when the
/// data sits reasonably close to it (min below 5/6 of max), like common spreadsheet behaviour.
/// A little headroom is added past the data so the extreme value doesn't touch the frame.
pub fn nice_scale(lo: f64, hi: f64, force_zero: bool) -> Scale {
    let (mut lo, mut hi) = (clean(lo), clean(hi));
    if lo > hi {
        std::mem::swap(&mut lo, &mut hi);
    }
    if force_zero || (lo > 0.0 && lo < hi * 5.0 / 6.0) || lo == hi {
        lo = lo.min(0.0);
    }
    if force_zero || (hi < 0.0 && hi > lo * 5.0 / 6.0) || lo == hi {
        hi = hi.max(0.0);
    }
    if lo == hi {
        // Both zero.
        return Scale { min: 0.0, max: 1.0, step: 0.2, ..Scale::LINEAR };
    }
    let range = hi - lo;
    if hi > 0.0 {
        hi += range * 0.05;
    }
    if lo < 0.0 {
        lo -= range * 0.05;
    }
    let range = hi - lo;
    if !range.is_finite() || range <= 0.0 {
        return Scale { min: 0.0, max: 1.0, step: 0.2, ..Scale::LINEAR };
    }
    let e = (range / 8.0).log10().floor();
    let mut chosen = None;
    'outer: for k in [e - 1.0, e, e + 1.0, e + 2.0] {
        let p = 10f64.powf(k);
        for m in [1.0, 2.0, 5.0] {
            let s = m * p;
            if !(s.is_finite() && s > 0.0) {
                continue;
            }
            let intervals = (hi / s - 1e-9).ceil() - (lo / s + 1e-9).floor();
            if intervals <= 8.0 {
                chosen = Some(s);
                break 'outer;
            }
        }
    }
    let step = chosen.unwrap_or(range);
    let mut min = (lo / step + 1e-9).floor() * step;
    let mut max = (hi / step - 1e-9).ceil() * step;
    if min.abs() < step * 1e-9 {
        min = 0.0;
    }
    if max.abs() < step * 1e-9 {
        max = 0.0;
    }
    if !(min.is_finite() && max.is_finite()) || max <= min {
        return Scale { min: lo, max: hi, step: range, ..Scale::LINEAR };
    }
    Scale { min, max, step, ..Scale::LINEAR }
}

/// A number format prepared once and reused for many labels.
pub(crate) struct Fmt {
    general: bool,
    fmt: NumberFormat,
}

impl Fmt {
    pub fn new(code: &str) -> Fmt {
        let t = code.trim();
        let general = t.is_empty() || t.eq_ignore_ascii_case("general");
        Fmt { general, fmt: NumberFormat::parse_cached(if general { "General" } else { t }) }
    }
    /// Formats `v`; `step` (axis labels) fixes the decimals for General.
    pub fn format(&self, v: f64, step: Option<f64>) -> String {
        let mut v = clean(v);
        if let Some(s) = step
            && s > 0.0
            && (v / s).abs() < 1e-9
        {
            v = 0.0;
        }
        // Labels follow the display region (`1.234,5 €`, `31/12/2026`), like the cells.
        if self.general {
            return localize_general(general_text(v, step), display_region());
        }
        let mut t = format_value_in(&Value::Number(v), &self.fmt, DateSystem::D1900, display_region()).text;
        if t.chars().count() > 40 {
            t = t.chars().take(40).collect();
        }
        t
    }
}

fn general_text(v: f64, step: Option<f64>) -> String {
    if v == 0.0 {
        return "0".into();
    }
    match step {
        Some(s) if s.is_finite() && s > 0.0 && v.abs() < 1e11 && v.abs() >= 1e-9 => {
            let d = (-s.log10().floor()).clamp(0.0, 10.0) as usize;
            let t = format!("{:.*}", d, v);
            if t.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') { "0".into() } else { t }
        }
        _ => number_to_text(v),
    }
}

/// Formats a number with a format code (General shows up to the precision implied by `step`).
pub fn format_number(v: f64, code: &str, step: Option<f64>) -> String {
    Fmt::new(code).format(v, step)
}
