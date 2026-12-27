use gpui::{Bounds, PathBuilder, Pixels, Window, point, px, rgba};

pub fn norm_pt(b: Bounds<Pixels>, x: f32, y: f32) -> gpui::Point<Pixels> {
    point(
        b.origin.x + b.size.width * x,
        b.origin.y + b.size.height * y,
    )
}

pub fn paint_polyline(
    w: &mut Window,
    b: Bounds<Pixels>,
    pts: &[(f32, f32)],
    stroke_px: f32,
    color_rgba: u32,
) {
    if pts.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::stroke(px(stroke_px));
    for (i, &(x, y)) in pts.iter().enumerate() {
        let p = norm_pt(b, x, y);
        if i == 0 {
            pb.move_to(p);
        } else {
            pb.line_to(p);
        }
    }
    if let Ok(path) = pb.build() {
        w.paint_path(path, rgba(color_rgba));
    }
}

pub fn paint_dashed_line(
    w: &mut Window,
    b: Bounds<Pixels>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    stroke_px: f32,
    color_rgba: u32,
    dashes: usize,
) {
    let n = dashes.max(2);
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let t1 = ((i as f32 + 0.55) / n as f32).min(1.0);
        paint_polyline(
            w,
            b,
            &[
                (x0 + (x1 - x0) * t0, y0 + (y1 - y0) * t0),
                (x0 + (x1 - x0) * t1, y0 + (y1 - y0) * t1),
            ],
            stroke_px,
            color_rgba,
        );
    }
}

pub fn paint_filled_area(w: &mut Window, b: Bounds<Pixels>, pts: &[(f32, f32)], color_rgba: u32) {
    if pts.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::fill();
    pb.move_to(norm_pt(b, pts[0].0, 1.0));
    for &(x, y) in pts {
        pb.line_to(norm_pt(b, x, y));
    }
    pb.line_to(norm_pt(b, pts[pts.len() - 1].0, 1.0));
    pb.close();
    if let Ok(path) = pb.build() {
        w.paint_path(path, rgba(color_rgba));
    }
}

pub fn paint_arc(
    w: &mut Window,
    b: Bounds<Pixels>,
    fraction: f32,
    stroke_px: f32,
    radius_frac: f32,
    color_rgba: u32,
) {
    let f = fraction.clamp(0.0, 1.0);
    if f <= 0.001 {
        return;
    }
    let samples = ((48.0 * f).ceil() as usize).max(4);
    let mut pb = PathBuilder::stroke(px(stroke_px));
    for i in 0..=samples {
        let angle =
            -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * f * (i as f32 / samples as f32);
        let p = norm_pt(
            b,
            0.5 + radius_frac * angle.cos(),
            0.5 + radius_frac * angle.sin(),
        );
        if i == 0 {
            pb.move_to(p);
        } else {
            pb.line_to(p);
        }
    }
    if let Ok(path) = pb.build() {
        w.paint_path(path, rgba(color_rgba));
    }
}

pub fn paint_ring_gauge(
    w: &mut Window,
    b: Bounds<Pixels>,
    fraction: f32,
    stroke_px: f32,
    track_rgba: u32,
    fill_rgba: u32,
) {
    paint_arc(w, b, 1.0, stroke_px, 0.40, track_rgba);
    paint_arc(w, b, fraction, stroke_px, 0.40, fill_rgba);
}

pub fn rgba_from_rgb(rgb24: u32, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    (rgb24 << 8) | a
}

/// Draws a crisp concave inverted fillet triangle with circular cutout for notch blending.
pub fn paint_concave_fillet(w: &mut Window, b: Bounds<Pixels>, corner: FilletCorner, rgb24: u32) {
    let steps = 12usize;
    let mut pb = PathBuilder::fill();
    match corner {
        FilletCorner::TopLeft => {
            pb.move_to(norm_pt(b, 0.0, 0.0));
            pb.line_to(norm_pt(b, 1.0, 0.0));
            for i in 0..=steps {
                let a = std::f32::consts::FRAC_PI_2 * (i as f32 / steps as f32);
                pb.line_to(norm_pt(b, 1.0 - a.sin(), 1.0 - a.cos()));
            }
        }
        FilletCorner::TopRight => {
            pb.move_to(norm_pt(b, 1.0, 0.0));
            pb.line_to(norm_pt(b, 1.0, 1.0));
            for i in 0..=steps {
                let a = std::f32::consts::FRAC_PI_2 * (i as f32 / steps as f32);
                pb.line_to(norm_pt(b, a.cos(), 1.0 - a.sin()));
            }
        }
        FilletCorner::BottomLeft => {
            pb.move_to(norm_pt(b, 0.0, 1.0));
            pb.line_to(norm_pt(b, 0.0, 0.0));
            for i in 0..=steps {
                let a = std::f32::consts::FRAC_PI_2 * (i as f32 / steps as f32);
                pb.line_to(norm_pt(b, 1.0 - a.cos(), a.sin()));
            }
        }
        FilletCorner::BottomRight => {
            pb.move_to(norm_pt(b, 1.0, 1.0));
            pb.line_to(norm_pt(b, 0.0, 1.0));
            for i in 0..=steps {
                let a = std::f32::consts::FRAC_PI_2 * (i as f32 / steps as f32);
                pb.line_to(norm_pt(b, a.sin(), a.cos()));
            }
        }
    }
    pb.close();
    if let Ok(path) = pb.build() {
        w.paint_path(path, rgba(rgba_from_rgb(rgb24, 1.0)));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilletCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}
