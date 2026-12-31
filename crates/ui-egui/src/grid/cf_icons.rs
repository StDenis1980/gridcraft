//! The pictures of conditional-format icon sets: the arrows, flags, traffic lights, signs,
//! symbols, stars, triangles, boxes, quarters and ratings the file formats name. One function
//! turns a set name and an icon's place in it into shapes, so the choice of picture is testable
//! without a window.

use egui::{Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};

const RED: Color32 = Color32::from_rgb(0xD1, 0x3B, 0x2F);
const ORANGE: Color32 = Color32::from_rgb(0xF0, 0x8A, 0x2C);
const YELLOW: Color32 = Color32::from_rgb(0xF2, 0xB8, 0x2E);
const LIME: Color32 = Color32::from_rgb(0x9C, 0xB8, 0x2F);
const GREEN: Color32 = Color32::from_rgb(0x2E, 0x9E, 0x4F);
const GRAY: Color32 = Color32::from_rgb(0x80, 0x80, 0x80);
const BLUE: Color32 = Color32::from_rgb(0x2B, 0x7C, 0xD3);
const BLACK: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
const PINK: Color32 = Color32::from_rgb(0xE8, 0x8F, 0x8A);

/// Red to green over `n` icons, the colours Excel's coloured sets use.
fn ramp(n: usize, idx: usize) -> Color32 {
    let colours: &[Color32] = match n {
        3 => &[RED, YELLOW, GREEN],
        4 => &[RED, ORANGE, LIME, GREEN],
        _ => &[RED, ORANGE, YELLOW, LIME, GREEN],
    };
    colours.get(idx).copied().unwrap_or(GRAY)
}

fn rot(c: Pos2, p: Pos2, angle: f32) -> Pos2 {
    let (s, k) = angle.sin_cos();
    let d = p - c;
    pos2(c.x + d.x * k - d.y * s, c.y + d.x * s + d.y * k)
}

/// An arrow pointing `angle` radians counter-clockwise from "right" (screen y grows down, so
/// the angle is applied as drawn: positive turns towards up).
fn arrow(r: Rect, angle: f32, col: Color32) -> Vec<Shape> {
    let c = r.center();
    let s = r.width() / 2.0;
    let a = -angle;
    let pt = |x: f32, y: f32| rot(c, pos2(c.x + x * s, c.y + y * s), a);
    vec![
        Shape::convex_polygon(vec![pt(1.0, 0.0), pt(0.05, -0.85), pt(0.05, 0.85)], col, Stroke::NONE),
        Shape::convex_polygon(vec![pt(0.15, -0.3), pt(-0.95, -0.3), pt(-0.95, 0.3), pt(0.15, 0.3)], col, Stroke::NONE),
    ]
}

fn flag(r: Rect, col: Color32) -> Vec<Shape> {
    let (l, t, w, h) = (r.left() + r.width() * 0.2, r.top() + 1.0, r.width(), r.height() - 2.0);
    vec![
        Shape::line_segment([pos2(l, t), pos2(l, t + h)], Stroke::new(1.2, GRAY)),
        Shape::convex_polygon(vec![pos2(l, t), pos2(l + w * 0.75, t + h * 0.22), pos2(l, t + h * 0.55)], col, Stroke::NONE),
    ]
}

fn star_points(c: Pos2, outer: f32) -> Vec<Pos2> {
    (0..10)
        .map(|i| {
            let radius = if i % 2 == 0 { outer } else { outer * 0.42 };
            let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
            pos2(c.x + radius * a.cos(), c.y + radius * a.sin())
        })
        .collect()
}

/// A star as triangles from its centre; `half` keeps the left side only.
fn star(r: Rect, filled: f32, col: Color32) -> Vec<Shape> {
    let c = r.center();
    let pts = star_points(c, r.width() / 2.0);
    let mut out = vec![Shape::closed_line(pts.clone(), Stroke::new(1.0, col))];
    if filled > 0.0 {
        for i in 0..10 {
            let (a, b) = (pts[i], pts[(i + 1) % 10]);
            if filled >= 1.0 || (a.x <= c.x + 0.01 && b.x <= c.x + 0.01) {
                out.push(Shape::convex_polygon(vec![c, a, b], col, Stroke::NONE));
            }
        }
    }
    out
}

/// A circle `filled` of the way round (a pie from twelve o'clock, clockwise) over a grey ring.
fn quarter(r: Rect, filled: usize, col: Color32) -> Vec<Shape> {
    let c = r.center();
    let rad = r.width() / 2.0 - 0.5;
    let mut out = vec![Shape::circle_stroke(c, rad, Stroke::new(1.0, GRAY))];
    if filled >= 4 {
        out.push(Shape::circle_filled(c, rad, col));
    } else {
        for q in 0..filled {
            let a0 = -std::f32::consts::FRAC_PI_2 + q as f32 * std::f32::consts::FRAC_PI_2;
            let pts: Vec<Pos2> = (0..=6)
                .map(|k| {
                    let a = a0 + k as f32 * std::f32::consts::FRAC_PI_2 / 6.0;
                    pos2(c.x + rad * a.cos(), c.y + rad * a.sin())
                })
                .collect();
            let mut poly = vec![c];
            poly.extend(pts);
            out.push(Shape::convex_polygon(poly, col, Stroke::NONE));
        }
    }
    out
}

fn bars(r: Rect, on: usize, col: Color32) -> Vec<Shape> {
    let w = r.width() / 4.0;
    (0..4)
        .map(|i| {
            let h = r.height() * (0.3 + 0.7 * (i as f32 + 1.0) / 4.0);
            let bar = Rect::from_min_size(pos2(r.left() + i as f32 * w + 0.5, r.bottom() - h), vec2(w - 1.5, h));
            if i < on { Shape::rect_filled(bar, 0.5, col) } else { Shape::rect_stroke(bar, 0.5, Stroke::new(1.0, GRAY), egui::StrokeKind::Inside) }
        })
        .collect()
}

fn boxes(r: Rect, filled: usize) -> Vec<Shape> {
    let b = r.shrink(1.5);
    let mut out = vec![Shape::rect_stroke(b, 1.0, Stroke::new(1.0, GRAY), egui::StrokeKind::Inside)];
    if filled > 0 {
        let h = b.height() * filled as f32 / 4.0;
        out.push(Shape::rect_filled(Rect::from_min_max(pos2(b.left(), b.bottom() - h), b.right_bottom()), 0.0, BLUE));
    }
    out
}

/// The shapes of icon `idx` of `set` (0 is the lowest value) inside `r`.
pub(super) fn icon_shapes(set: &str, idx: usize, r: Rect) -> Vec<Shape> {
    let n = gridcraft_engine::cf::icon_count(set);
    let idx = idx.min(n - 1);
    let lower = set.to_ascii_lowercase();
    let c = r.center();
    let rad = r.width() / 2.0 - 0.5;
    let circle = |col| vec![Shape::circle_filled(c, rad, col)];
    let gray = lower.contains("gray");
    if lower.contains("arrow") {
        // From pointing down to pointing up, turning through the sideways steps.
        let angles: &[f32] = match n {
            3 => &[-90.0, 0.0, 90.0],
            4 => &[-90.0, -30.0, 30.0, 90.0],
            _ => &[-90.0, -45.0, 0.0, 45.0, 90.0],
        };
        let col = if gray { GRAY } else { ramp(n, idx) };
        return arrow(r, angles[idx].to_radians(), col);
    }
    if lower.contains("flag") {
        return flag(r, ramp(n, idx));
    }
    if lower.contains("redtoblack") {
        return circle([BLACK, GRAY, PINK, RED][idx]);
    }
    if lower.contains("trafficlights2") {
        let mut v = vec![Shape::rect_filled(r.shrink(0.5), 3.0, BLACK)];
        v.push(Shape::circle_filled(c, rad - 2.0, ramp(n, idx)));
        return v;
    }
    if lower.contains("trafficlights") {
        // Four lights add a black one below the red.
        let col = if n == 4 { [BLACK, RED, YELLOW, GREEN][idx] } else { ramp(n, idx) };
        return circle(col);
    }
    if lower.contains("sign") {
        return match idx {
            0 => vec![Shape::convex_polygon(
                vec![pos2(c.x, r.top()), pos2(r.right(), c.y), pos2(c.x, r.bottom()), pos2(r.left(), c.y)],
                RED,
                Stroke::NONE,
            )],
            1 => vec![Shape::convex_polygon(vec![pos2(c.x, r.top()), pos2(r.right(), r.bottom()), pos2(r.left(), r.bottom())], YELLOW, Stroke::NONE)],
            _ => circle(GREEN),
        };
    }
    if lower.contains("symbol") {
        let col = ramp(3, idx);
        let ring = !lower.ends_with('2');
        let ink = if ring { Color32::WHITE } else { col };
        let mut v = if ring { circle(col) } else { vec![] };
        let s = Stroke::new(if ring { 1.6 } else { 2.0 }, ink);
        let k = rad * 0.5;
        match idx {
            0 => {
                v.push(Shape::line_segment([pos2(c.x - k, c.y - k), pos2(c.x + k, c.y + k)], s));
                v.push(Shape::line_segment([pos2(c.x + k, c.y - k), pos2(c.x - k, c.y + k)], s));
            }
            1 => {
                v.push(Shape::line_segment([pos2(c.x, c.y - k), pos2(c.x, c.y + k * 0.35)], s));
                v.push(Shape::circle_filled(pos2(c.x, c.y + k), s.width * 0.6, ink));
            }
            _ => v.push(Shape::line(vec![pos2(c.x - k, c.y), pos2(c.x - k * 0.25, c.y + k * 0.8), pos2(c.x + k, c.y - k * 0.7)], s)),
        }
        return v;
    }
    if lower.contains("star") {
        return star(r, [0.0, 0.5, 1.0][idx.min(2)], YELLOW);
    }
    if lower.contains("triangle") {
        return match idx {
            0 => vec![Shape::convex_polygon(
                vec![pos2(r.left(), r.top() + 2.0), pos2(r.right(), r.top() + 2.0), pos2(c.x, r.bottom() - 1.0)],
                RED,
                Stroke::NONE,
            )],
            1 => vec![Shape::convex_polygon(
                vec![pos2(r.left(), c.y - 1.5), pos2(r.right(), c.y - 1.5), pos2(r.right(), c.y + 1.5), pos2(r.left(), c.y + 1.5)],
                YELLOW,
                Stroke::NONE,
            )],
            _ => vec![Shape::convex_polygon(
                vec![pos2(c.x, r.top() + 1.0), pos2(r.right(), r.bottom() - 2.0), pos2(r.left(), r.bottom() - 2.0)],
                GREEN,
                Stroke::NONE,
            )],
        };
    }
    if lower.contains("box") {
        return boxes(r, idx);
    }
    if lower.contains("quarter") {
        return quarter(r, idx, BLACK);
    }
    if lower.contains("rating") {
        // Five ratings run from no bar to all four; four ratings from one bar to all four.
        return bars(r, if n >= 5 { idx } else { idx + 1 }, BLUE);
    }
    circle(ramp(n, idx))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(12.0, 12.0))
    }

    const SETS: [&str; 20] = [
        "3Arrows",
        "3ArrowsGray",
        "4Arrows",
        "4ArrowsGray",
        "5Arrows",
        "5ArrowsGray",
        "3Flags",
        "3TrafficLights1",
        "3TrafficLights2",
        "3Signs",
        "4TrafficLights",
        "4RedToBlack",
        "3Symbols",
        "3Symbols2",
        "3Stars",
        "3Triangles",
        "5Boxes",
        "5Quarters",
        "4Rating",
        "5Rating",
    ];

    #[test]
    fn every_icon_of_a_set_looks_different_from_the_others() {
        for set in SETS {
            let n = gridcraft_engine::cf::icon_count(set);
            let looks: Vec<String> = (0..n).map(|i| format!("{:?}", icon_shapes(set, i, r()))).collect();
            for i in 0..n {
                assert!(!icon_shapes(set, i, r()).is_empty(), "{set} icon {i} draws something");
                for j in (i + 1)..n {
                    assert_ne!(looks[i], looks[j], "{set}: icons {i} and {j} must differ");
                }
            }
        }
    }

    #[test]
    fn named_sets_are_not_drawn_as_plain_circles() {
        let plain = format!("{:?}", icon_shapes("3TrafficLights1", 0, r()));
        for set in ["3Flags", "3Signs", "3Symbols", "3Stars", "3Triangles", "5Boxes", "4Rating"] {
            let low = format!("{:?}", icon_shapes(set, 0, r()));
            assert_ne!(low, plain, "{set} has its own picture");
        }
    }
}
