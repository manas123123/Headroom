use std::{cell::RefCell, collections::HashMap, sync::Arc};

use gpui::{
    AnyElement, Bounds, Image, ImageFormat, PathBuilder, Pixels, Window, fill, img, point,
    prelude::*, px, rgba, size,
};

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
    let col = rgba(color_rgba);
    // Use fast quads for axis-aligned dashed lines (avoids 4x MSAA path passes).
    if (y1 - y0).abs() < 1e-4 {
        let y = f32::from(b.origin.y) + f32::from(b.size.height) * y0 - stroke_px * 0.5;
        let ox = f32::from(b.origin.x);
        let bw = f32::from(b.size.width);
        for i in 0..n {
            let t0 = i as f32 / n as f32;
            let t1 = ((i as f32 + 0.55) / n as f32).min(1.0);
            let xa = x0 + (x1 - x0) * t0;
            let xb = x0 + (x1 - x0) * t1;
            let left = xa.min(xb);
            let width = (xb - xa).abs() * bw;
            if width > 0.25 {
                w.paint_quad(fill(
                    Bounds::new(
                        point(px(ox + left * bw), px(y)),
                        size(px(width), px(stroke_px)),
                    ),
                    col,
                ));
            }
        }
        return;
    }
    if (x1 - x0).abs() < 1e-4 {
        let x = f32::from(b.origin.x) + f32::from(b.size.width) * x0 - stroke_px * 0.5;
        let oy = f32::from(b.origin.y);
        let bh = f32::from(b.size.height);
        for i in 0..n {
            let t0 = i as f32 / n as f32;
            let t1 = ((i as f32 + 0.55) / n as f32).min(1.0);
            let ya = y0 + (y1 - y0) * t0;
            let yb = y0 + (y1 - y0) * t1;
            let top = ya.min(yb);
            let height = (yb - ya).abs() * bh;
            if height > 0.25 {
                w.paint_quad(fill(
                    Bounds::new(
                        point(px(x), px(oy + top * bh)),
                        size(px(stroke_px), px(height)),
                    ),
                    col,
                ));
            }
        }
        return;
    }
    // Batch all diagonal dash segments into one path draw instead of N separate MSAA passes.
    let mut pb = PathBuilder::stroke(px(stroke_px));
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let t1 = ((i as f32 + 0.55) / n as f32).min(1.0);
        pb.move_to(norm_pt(b, x0 + (x1 - x0) * t0, y0 + (y1 - y0) * t0));
        pb.line_to(norm_pt(b, x0 + (x1 - x0) * t1, y0 + (y1 - y0) * t1));
    }
    if let Ok(path) = pb.build() {
        w.paint_path(path, col);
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

#[allow(dead_code)]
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

#[allow(dead_code)]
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

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct RingKey {
    pct: u8,
    stroke_key: u16,
    size_key: u16,
    track_rgba: u32,
    fill_rgba: u32,
}

fn css_rgba(c: u32) -> String {
    let r = (c >> 24) & 0xff;
    let g = (c >> 16) & 0xff;
    let b = (c >> 8) & 0xff;
    let a = (c & 0xff) as f32 / 255.0;
    format!("rgba({r},{g},{b},{a:.3})")
}

/// Renders a crisp ring gauge as a cached SVG sprite (avoids 4x MSAA path passes).
pub fn ring_gauge_el(
    fraction: f32,
    size_px: f32,
    stroke_px: f32,
    track_rgba: u32,
    fill_rgba: u32,
) -> AnyElement {
    thread_local! {
        static RING_CACHE: RefCell<HashMap<RingKey, Arc<Image>>> = RefCell::new(HashMap::new());
    }
    let pct = (fraction.clamp(0.0, 1.0) * 100.0).round() as u8;
    let key = RingKey {
        pct,
        stroke_key: (stroke_px * 10.0).round() as u16,
        size_key: (size_px * 2.0).round() as u16,
        track_rgba,
        fill_rgba,
    };
    let image = RING_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if let Some(existing) = map.get(&key) {
            return existing.clone();
        }
        if map.len() > 256 {
            map.clear();
        }
        let r = 14.4_f32;
        let circ = std::f32::consts::TAU * r;
        let sw = (stroke_px / size_px.max(1.0) * 36.0).clamp(1.2, 6.0);
        let trk = css_rgba(track_rgba);
        let arc = if pct > 0 {
            let dash = circ * (f32::from(pct) / 100.0);
            let fl = css_rgba(fill_rgba);
            format!(
                r#"<circle cx="18" cy="18" r="{r:.1}" fill="none" stroke="{fl}" stroke-width="{sw:.2}" stroke-linecap="round" stroke-dasharray="{dash:.2} {circ:.2}" transform="rotate(-90 18 18)"/>"#
            )
        } else {
            String::new()
        };
        let svg = format!(
            r#"<svg width="64" height="64" viewBox="0 0 36 36" xmlns="http://www.w3.org/2000/svg"><circle cx="18" cy="18" r="{r:.1}" fill="none" stroke="{trk}" stroke-width="{sw:.2}"/>{arc}</svg>"#
        );
        let built = Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()));
        map.insert(key, built.clone());
        built
    });
    img(image).size(px(size_px)).flex_none().into_any_element()
}

/// Crisp cached diagonal external-link arrow SVG (avoids missing `↗` glyph fallback circles).
pub fn external_arrow_icon(color_rgba: u32, size_px: f32) -> AnyElement {
    thread_local! {
        static ARROW_CACHE: RefCell<HashMap<u32, Arc<Image>>> = RefCell::new(HashMap::new());
    }
    let image = ARROW_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if let Some(existing) = map.get(&color_rgba) {
            return existing.clone();
        }
        let col = css_rgba(color_rgba);
        let svg = format!(
            r#"<svg width="48" height="48" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg"><path d="M4.5 11.5L11.5 4.5M6.25 4.5H11.5V9.75" fill="none" stroke="{col}" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
        );
        let built = Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()));
        map.insert(color_rgba, built.clone());
        built
    });
    img(image).size(px(size_px)).flex_none().into_any_element()
}

pub fn rgba_from_rgb(rgb24: u32, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    (rgb24 << 8) | a
}

/// Draws a crisp concave inverted fillet triangle with circular cutout for notch blending.
#[allow(dead_code)]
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

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilletCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}
