use std::{cell::RefCell, collections::HashMap, sync::Arc};

use gpui::{AnyElement, Image, ImageFormat, img, prelude::*, px};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct RingKey {
    pct: u8,
    stroke_key: u16,
    size_key: u16,
    track_rgba: u32,
    fill_rgba: u32,
}

thread_local! {
    static RING_CACHE: RefCell<HashMap<RingKey, Arc<Image>>> = RefCell::new(HashMap::new());
    static SVG_CACHE: RefCell<HashMap<String, Arc<Image>>> = RefCell::new(HashMap::new());
    static SPARK_CACHE: RefCell<HashMap<u64, Arc<Image>>> = RefCell::new(HashMap::new());
}

pub fn clear_canvas_caches() {
    RING_CACHE.with(|c| {
        let mut m = c.borrow_mut();
        m.clear();
        m.shrink_to_fit();
    });
    SVG_CACHE.with(|c| {
        let mut m = c.borrow_mut();
        m.clear();
        m.shrink_to_fit();
    });
    SPARK_CACHE.with(|c| {
        let mut m = c.borrow_mut();
        m.clear();
        m.shrink_to_fit();
    });
}

/// Renders a crisp ring gauge as a cached SVG sprite (avoids 4x MSAA path passes).
pub fn ring_gauge_el(
    fraction: f32,
    size_px: f32,
    stroke_px: f32,
    track_rgba: u32,
    fill_rgba: u32,
) -> AnyElement {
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
        if map.len() > 96 {
            map.clear();
        }
        let r = 14.4_f32;
        let circ = std::f32::consts::TAU * r;
        let sw = (stroke_px / size_px.max(1.0) * 36.0).clamp(1.2, 6.0);
        let px_dim = if size_px <= 24.0 { 32 } else { 64 };
        let (trk_hex, trk_a) = svg_hex_alpha(track_rgba);
        let arc = if pct > 0 {
            let dash = circ * (f32::from(pct) / 100.0);
            let (fl_hex, fl_a) = svg_hex_alpha(fill_rgba);
            format!(
                r#"<circle cx="18" cy="18" r="{r:.1}" fill="none" stroke="{fl_hex}" stroke-opacity="{fl_a:.3}" stroke-width="{sw:.2}" stroke-linecap="round" stroke-dasharray="{dash:.2} {circ:.2}" transform="rotate(-90 18 18)"/>"#
            )
        } else {
            String::new()
        };
        let svg = format!(
            r#"<svg width="{px_dim}" height="{px_dim}" viewBox="0 0 36 36" xmlns="http://www.w3.org/2000/svg"><circle cx="18" cy="18" r="{r:.1}" fill="none" stroke="{trk_hex}" stroke-opacity="{trk_a:.3}" stroke-width="{sw:.2}"/>{arc}</svg>"#
        );
        let built = Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()));
        map.insert(key, built.clone());
        built
    });
    img(image).size(px(size_px)).flex_none().into_any_element()
}

/// Crisp cached diagonal external-link arrow SVG (avoids missing `↗` glyph fallback circles).
pub fn external_arrow_icon(color_rgba: u32, size_px: f32) -> AnyElement {
    let (hex, alpha) = svg_hex_alpha(color_rgba);
    let svg = format!(
        r#"<svg width="32" height="32" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg"><path d="M4.5 11.5L11.5 4.5M6.25 4.5H11.5V9.75" fill="none" stroke="{hex}" stroke-opacity="{alpha:.3}" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    );
    svg_icon(svg, size_px, size_px)
}

/// Swaps `#RRGGBB` to `#BBGGRR` to compensate for GPUI 0.2.2 Windows SVG R/B channel swap.
pub fn swap_svg_rb(svg: &str) -> String {
    let bytes = svg.as_bytes();
    let mut out = String::with_capacity(svg.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#'
            && i + 7 <= bytes.len()
            && bytes[i + 1..i + 7].iter().all(|b| b.is_ascii_hexdigit())
        {
            out.push('#');
            out.push(bytes[i + 5] as char);
            out.push(bytes[i + 6] as char);
            out.push(bytes[i + 3] as char);
            out.push(bytes[i + 4] as char);
            out.push(bytes[i + 1] as char);
            out.push(bytes[i + 2] as char);
            i += 7;
        } else {
            let ch = svg[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Renders and caches an inline SVG string at the given logical size (`resvg`-safe: no `rgba()`).
pub fn svg_icon(svg: String, width_px: f32, height_px: f32) -> AnyElement {
    let image = SVG_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if let Some(existing) = map.get(&svg) {
            return existing.clone();
        }
        let fixed = swap_svg_rb(&svg);
        let built = Arc::new(Image::from_bytes(ImageFormat::Svg, fixed.into_bytes()));
        if map.len() > 128 {
            map.clear();
        }
        map.insert(svg, built.clone());
        built
    });
    img(image)
        .w(px(width_px))
        .h(px(height_px))
        .flex_none()
        .into_any_element()
}

/// Splits a packed `0xRRGGBBAA` color into `("#rrggbb", alpha)` for resvg-safe SVG attributes.
pub fn svg_hex_alpha(rgba_u32: u32) -> (String, f32) {
    let r = (rgba_u32 >> 24) & 0xff;
    let g = (rgba_u32 >> 16) & 0xff;
    let b = (rgba_u32 >> 8) & 0xff;
    let a = (rgba_u32 & 0xff) as f32 / 255.0;
    (format!("#{r:02x}{g:02x}{b:02x}"), a)
}

fn fnv1a_step(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn hash_f32_q(hash: &mut u64, v: f32) {
    let q = (v * 1000.0).round() as i32;
    fnv1a_step(hash, &q.to_le_bytes());
}

/// Builds a resvg-safe SVG for the Overview history line chart (5 grid lines + provider series).
#[cfg(test)]
pub fn history_chart_svg(
    series: &[(u32, Vec<(f32, f32)>)],
    grid_col: u32,
    width_px: f32,
    height_px: f32,
    dpr: f32,
) -> String {
    use std::fmt::Write as _;
    let w = width_px.clamp(120.0, 3200.0).round();
    let h = height_px.clamp(40.0, 800.0).round();
    let scale = dpr.clamp(1.0, 3.0);
    let pw = (w * scale).round() as u32;
    let ph = (h * scale).round() as u32;
    let (grid_hex, grid_a) = svg_hex_alpha(grid_col);
    let mut svg = String::with_capacity(512 + series.len() * 160);
    let _ = write!(
        svg,
        r#"<svg width="{pw}" height="{ph}" viewBox="0 0 {w:.0} {h:.0}" xmlns="http://www.w3.org/2000/svg">"#
    );
    for step in 0..=4 {
        let y = ((step as f32 / 4.0) * h).clamp(0.5, (h - 0.5).max(0.5));
        let _ = write!(
            svg,
            r#"<line x1="0" y1="{y:.2}" x2="{w:.0}" y2="{y:.2}" stroke="{grid_hex}" stroke-opacity="{grid_a:.3}" stroke-width="1"/>"#
        );
    }
    for (col_rgba, pts) in series {
        if pts.len() < 2 {
            continue;
        }
        let (hex, alpha) = svg_hex_alpha(*col_rgba);
        let _ = write!(
            svg,
            r#"<polyline fill="none" stroke="{hex}" stroke-opacity="{alpha:.3}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" points=""#
        );
        for (i, &(x, y)) in pts.iter().enumerate() {
            if i > 0 {
                svg.push(' ');
            }
            let px_x = (x.clamp(0.0, 1.0) * w).clamp(1.0, (w - 1.0).max(1.0));
            let px_y = (y.clamp(0.0, 1.0) * h).clamp(1.5, (h - 1.5).max(1.5));
            let _ = write!(svg, "{px_x:.2},{px_y:.2}");
        }
        svg.push_str(r#""/>"#);
    }
    svg.push_str("</svg>");
    svg
}

#[cfg(test)]
pub struct BurnDownSeriesSvg {
    pub color_rgba: u32,
    pub points: Vec<(f32, f32)>,
    pub forecast_end: Option<(f32, f32)>,
}

/// Builds a resvg-safe SVG for the Insights Burn-Down Forecast chart.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn burndown_chart_svg(
    tracks: &[BurnDownSeriesSvg],
    alert_y: f32,
    now_ratio: f32,
    grid_col: u32,
    err_band: u32,
    err_col: u32,
    ideal_col: u32,
    now_col: u32,
    dot_ring_col: u32,
    width_px: f32,
    height_px: f32,
    dpr: f32,
) -> String {
    use std::fmt::Write as _;
    let w = width_px.clamp(120.0, 3200.0).round();
    let h = height_px.clamp(60.0, 800.0).round();
    let scale = dpr.clamp(1.0, 3.0);
    let pw = (w * scale).round() as u32;
    let ph = (h * scale).round() as u32;
    let (grid_hex, grid_a) = svg_hex_alpha(grid_col);
    let (band_hex, band_a) = svg_hex_alpha(err_band);
    let (err_hex, err_a) = svg_hex_alpha(err_col);
    let (ideal_hex, ideal_a) = svg_hex_alpha(ideal_col);
    let (now_hex, now_a) = svg_hex_alpha(now_col);
    let (ring_hex, ring_a) = svg_hex_alpha(dot_ring_col);

    let mut svg = String::with_capacity(1024 + tracks.len() * 280);
    let _ = write!(
        svg,
        r#"<svg width="{pw}" height="{ph}" viewBox="0 0 {w:.0} {h:.0}" xmlns="http://www.w3.org/2000/svg">"#
    );
    for s in 0..=4 {
        let y = ((s as f32 / 4.0) * h).clamp(0.5, (h - 0.5).max(0.5));
        let _ = write!(
            svg,
            r#"<line x1="0" y1="{y:.2}" x2="{w:.0}" y2="{y:.2}" stroke="{grid_hex}" stroke-opacity="{grid_a:.3}" stroke-width="1"/>"#
        );
    }
    let ay = alert_y.clamp(0.0, 1.0) * h;
    let ah = (h - ay).max(0.0);
    let _ = write!(
        svg,
        r#"<rect x="0" y="{ay:.2}" width="{w:.0}" height="{ah:.2}" fill="{band_hex}" fill-opacity="{band_a:.3}"/>"#
    );
    let _ = write!(
        svg,
        r#"<line x1="0" y1="{ay:.2}" x2="{w:.0}" y2="{ay:.2}" stroke="{err_hex}" stroke-opacity="{err_a:.3}" stroke-width="1.2" stroke-dasharray="8 6"/>"#
    );
    let _ = write!(
        svg,
        r#"<line x1="0" y1="0" x2="{w:.0}" y2="{h:.0}" stroke="{ideal_hex}" stroke-opacity="{ideal_a:.3}" stroke-width="1.2" stroke-dasharray="8 6"/>"#
    );
    let nx = now_ratio.clamp(0.0, 1.0) * w;
    let _ = write!(
        svg,
        r#"<line x1="{nx:.2}" y1="0" x2="{nx:.2}" y2="{h:.0}" stroke="{now_hex}" stroke-opacity="{now_a:.3}" stroke-width="1.2"/>"#
    );
    let max_x = (w - 4.0).max(4.0);
    let max_y = (h - 4.0).max(4.0);
    for tr in tracks {
        if tr.points.len() < 2 {
            continue;
        }
        let (hex, alpha) = svg_hex_alpha(tr.color_rgba);
        let fill_a = (alpha * 0.14).clamp(0.0, 1.0);
        let _ = write!(
            svg,
            r#"<polygon fill="{hex}" fill-opacity="{fill_a:.3}" points="{:.2},{h:.2} "#,
            tr.points[0].0.clamp(0.0, 1.0) * w
        );
        for &(x, y) in &tr.points {
            let _ = write!(
                svg,
                "{:.2},{:.2} ",
                x.clamp(0.0, 1.0) * w,
                y.clamp(0.0, 1.0) * h
            );
        }
        let last = tr.points[tr.points.len() - 1];
        let lx = last.0.clamp(0.0, 1.0) * w;
        let ly = last.1.clamp(0.0, 1.0) * h;
        let _ = write!(svg, r#"{lx:.2},{h:.2}"/>"#);
        let _ = write!(
            svg,
            r#"<polyline fill="none" stroke="{hex}" stroke-opacity="{alpha:.3}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" points=""#
        );
        for (i, &(x, y)) in tr.points.iter().enumerate() {
            if i > 0 {
                svg.push(' ');
            }
            let _ = write!(
                svg,
                "{:.2},{:.2}",
                x.clamp(0.0, 1.0) * w,
                y.clamp(0.0, 1.0) * h
            );
        }
        svg.push_str(r#""/>"#);
        if let Some((fx, fy)) = tr.forecast_end {
            let fpx = (fx.clamp(0.0, 1.0) * w).clamp(4.0, max_x);
            let fpy = (fy.clamp(0.0, 1.0) * h).clamp(4.0, max_y);
            let proj_a = (alpha * 0.85).clamp(0.0, 1.0);
            let _ = write!(
                svg,
                r#"<line x1="{lx:.2}" y1="{ly:.2}" x2="{fpx:.2}" y2="{fpy:.2}" stroke="{hex}" stroke-opacity="{proj_a:.3}" stroke-width="1.8" stroke-dasharray="6 5" stroke-linecap="round"/>"#
            );
            let _ = write!(
                svg,
                r#"<circle cx="{fpx:.2}" cy="{fpy:.2}" r="3.2" fill="{hex}" fill-opacity="{:.3}"/>"#,
                (alpha * 0.90).clamp(0.0, 1.0)
            );
        }
        let npx = lx.clamp(4.0, max_x);
        let npy = ly.clamp(4.0, max_y);
        let _ = write!(
            svg,
            r#"<circle cx="{npx:.2}" cy="{npy:.2}" r="5.5" fill="{ring_hex}" fill-opacity="{ring_a:.3}"/>"#
        );
        let _ = write!(
            svg,
            r#"<circle cx="{npx:.2}" cy="{npy:.2}" r="4.0" fill="{hex}" fill-opacity="{alpha:.3}"/>"#
        );
    }
    svg.push_str("</svg>");
    svg
}

/// Builds a resvg-safe SVG for `SkinId::Lines` sparklines.
pub fn sparkline_svg(
    pts: &[(f32, f32)],
    stroke_rgba: u32,
    stroke_px: f32,
    width_px: f32,
    height_px: f32,
    dpr: f32,
) -> String {
    use std::fmt::Write as _;
    let w = width_px.clamp(40.0, 800.0).round();
    let h = height_px.clamp(12.0, 120.0).round();
    let scale = dpr.clamp(1.0, 3.0);
    let pw = (w * scale).round() as u32;
    let ph = (h * scale).round() as u32;
    let (hex, alpha) = svg_hex_alpha(stroke_rgba);
    let mut svg = String::with_capacity(256 + pts.len() * 14);
    let _ = write!(
        svg,
        r#"<svg width="{pw}" height="{ph}" viewBox="0 0 {w:.0} {h:.0}" xmlns="http://www.w3.org/2000/svg">"#
    );
    if pts.len() >= 2 {
        let _ = write!(
            svg,
            r#"<polyline fill="none" stroke="{hex}" stroke-opacity="{alpha:.3}" stroke-width="{stroke_px:.2}" stroke-linecap="round" stroke-linejoin="round" points=""#
        );
        for (i, &(x, y)) in pts.iter().enumerate() {
            if i > 0 {
                svg.push(' ');
            }
            let px_x = (x.clamp(0.0, 1.0) * w).clamp(1.0, (w - 1.0).max(1.0));
            let px_y = (y.clamp(0.0, 1.0) * h).clamp(1.5, (h - 1.5).max(1.5));
            let _ = write!(svg, "{px_x:.2},{px_y:.2}");
        }
        svg.push_str(r#""/>"#);
    }
    svg.push_str("</svg>");
    svg
}

/// Renders a `SkinId::Lines` sparkline as a cached HiDPI SVG sprite (zero 4x MSAA path passes).
pub fn sparkline_svg_el(
    pts: &[(f32, f32)],
    stroke_rgba: u32,
    stroke_px: f32,
    width_px: f32,
    height_px: f32,
    dpr: f32,
) -> AnyElement {
    let w = width_px.clamp(40.0, 800.0).round();
    let h = height_px.clamp(12.0, 120.0).round();
    let scale = dpr.clamp(1.0, 3.0);
    let pw = (w * scale).round() as u32;
    let ph = (h * scale).round() as u32;
    let mut key = 0xcbf29ce484222325_u64;
    fnv1a_step(&mut key, &pw.to_le_bytes());
    fnv1a_step(&mut key, &ph.to_le_bytes());
    fnv1a_step(&mut key, &stroke_rgba.to_le_bytes());
    hash_f32_q(&mut key, stroke_px);
    fnv1a_step(&mut key, &(pts.len() as u32).to_le_bytes());
    for &(x, y) in pts {
        hash_f32_q(&mut key, x);
        hash_f32_q(&mut key, y);
    }
    let image = SPARK_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if let Some(existing) = map.get(&key) {
            return existing.clone();
        }
        if map.len() >= 64 {
            map.clear();
        }
        let svg = sparkline_svg(pts, stroke_rgba, stroke_px, w, h, scale);
        let built = Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()));
        map.insert(key, built.clone());
        built
    });
    img(image)
        .w_full()
        .h_full()
        .object_fit(gpui::ObjectFit::Fill)
        .into_any_element()
}

pub fn rgba_from_rgb(rgb24: u32, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    (rgb24 << 8) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_resvg_safe(svg: &str) {
        assert!(svg.starts_with("<svg"), "must start with <svg: {svg}");
        assert!(svg.ends_with("</svg>"), "must end with </svg>: {svg}");
        assert!(
            !svg.contains("rgba("),
            "SVG must never contain resvg-unsafe rgba(): {svg}"
        );
    }

    #[test]
    fn svg_hex_alpha_formats_packed_rgba() {
        let (hex, a) = svg_hex_alpha(0x60cd_ff80);
        assert_eq!(hex, "#60cdff");
        assert!((a - (128.0 / 255.0)).abs() < 0.002);
        let (hex2, a2) = svg_hex_alpha(0x0000_00ff);
        assert_eq!(hex2, "#000000");
        assert!((a2 - 1.0).abs() < 0.001);
    }

    #[test]
    fn history_chart_svg_is_resvg_safe_for_0_1_and_4_providers() {
        let grid = rgba_from_rgb(0xffffff, 0.08);
        assert_resvg_safe(&history_chart_svg(&[], grid, 600.0, 138.0, 1.0));

        let one = vec![(
            rgba_from_rgb(0x60cdff, 1.0),
            vec![(0.0, 0.2), (0.5, 0.5), (1.0, 0.7)],
        )];
        let svg1 = history_chart_svg(&one, grid, 600.0, 138.0, 1.25);
        assert_resvg_safe(&svg1);
        assert!(svg1.contains("<polyline"));
        assert!(svg1.contains(r#"width="750" height="173" viewBox="0 0 600 138""#));

        let four: Vec<(u32, Vec<(f32, f32)>)> = (0..4)
            .map(|i| {
                (
                    rgba_from_rgb(0x336699 + i * 0x112200, 1.0),
                    vec![(0.0, 0.1 * i as f32), (0.5, 0.4), (1.0, 0.8)],
                )
            })
            .collect();
        let svg4 = history_chart_svg(&four, grid, 1850.0, 138.0, 1.25);
        assert_resvg_safe(&svg4);
        assert_eq!(svg4.matches("<polyline").count(), 4);
        assert!(svg4.contains(r#"width="2313" height="173" viewBox="0 0 1850 138""#));
    }

    #[test]
    fn burndown_chart_svg_is_resvg_safe_for_0_1_and_4_providers() {
        let make = |n: usize| -> Vec<BurnDownSeriesSvg> {
            (0..n)
                .map(|i| BurnDownSeriesSvg {
                    color_rgba: rgba_from_rgb(0x4ade80 + i as u32 * 0x101010, 1.0),
                    points: vec![(0.0, 0.1), (0.3, 0.35), (0.6, 0.55)],
                    forecast_end: Some((0.95, 0.9)),
                })
                .collect()
        };
        for count in [0, 1, 4] {
            let tracks = make(count);
            let svg = burndown_chart_svg(
                &tracks,
                0.8,
                0.6,
                rgba_from_rgb(0xffffff, 0.08),
                rgba_from_rgb(0xff8a96, 0.10),
                rgba_from_rgb(0xff8a96, 0.65),
                rgba_from_rgb(0xffffff, 0.20),
                rgba_from_rgb(0xffffff, 0.35),
                0x2226_2ee6,
                1850.0,
                176.0,
                1.25,
            );
            assert_resvg_safe(&svg);
            assert!(svg.contains(r#"width="2313" height="220" viewBox="0 0 1850 176""#));
            assert_eq!(svg.matches("<polygon").count(), count);
            assert_eq!(svg.matches("<polyline").count(), count);
        }
    }

    #[test]
    fn sparkline_svg_is_resvg_safe() {
        assert_resvg_safe(&sparkline_svg(
            &[],
            rgba_from_rgb(0x60cdff, 1.0),
            1.8,
            180.0,
            26.0,
            2.0,
        ));
        let pts = vec![(0.0, 0.8), (0.33, 0.5), (0.66, 0.6), (1.0, 0.2)];
        let svg = sparkline_svg(&pts, rgba_from_rgb(0x60cdff, 1.0), 1.8, 180.0, 26.0, 2.0);
        assert_resvg_safe(&svg);
        assert!(svg.contains(r#"width="360" height="52" viewBox="0 0 180 26""#));
        assert!(svg.contains("<polyline"));
    }
}
