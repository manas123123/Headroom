use crate::domain::HotPosition;
use gpui::{AnyElement, Image, ImageFormat, ObjectFit, div, img, prelude::*, px};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
enum FilletKind {
    TopLeftAttach = 0,
    TopRightAttach = 1,
    BotLeftAttach = 2,
    BotRightAttach = 3,
    LeftTopAttach = 4,
    LeftBotAttach = 5,
    RightTopAttach = 6,
    RightBotAttach = 7,
}

impl FilletKind {
    fn spec(self) -> (f32, f32, u32, u32, &'static str) {
        match self {
            // (display_w, display_h, raster_w, raster_h, svg_path) — includes 2px overlap lip tucked into card edge
            Self::TopLeftAttach => (
                20.,
                18.,
                80,
                72,
                "M 0 0 L 20 0 L 20 18 L 18 18 A 18 18 0 0 0 0 0 Z",
            ),
            Self::TopRightAttach => (20., 18., 80, 72, "M 0 0 L 20 0 A 18 18 0 0 0 2 18 L 0 18 Z"),
            Self::BotLeftAttach => (
                20.,
                18.,
                80,
                72,
                "M 18 0 L 20 0 L 20 18 L 0 18 A 18 18 0 0 0 18 0 Z",
            ),
            Self::BotRightAttach => (20., 18., 80, 72, "M 0 0 L 2 0 A 18 18 0 0 0 20 18 L 0 18 Z"),
            Self::LeftTopAttach => (
                18.,
                20.,
                72,
                80,
                "M 0 0 A 18 18 0 0 0 18 18 L 18 20 L 0 20 Z",
            ),
            Self::LeftBotAttach => (18., 20., 72, 80, "M 0 0 L 18 0 L 18 2 A 18 18 0 0 0 0 20 Z"),
            Self::RightTopAttach => (
                18.,
                20.,
                72,
                80,
                "M 18 0 L 18 20 L 0 20 L 0 18 A 18 18 0 0 0 18 0 Z",
            ),
            Self::RightBotAttach => (18., 20., 72, 80, "M 0 0 L 18 0 L 18 20 A 18 18 0 0 0 0 2 Z"),
        }
    }
}

fn fillet_el(kind: FilletKind, bg_rgb: u32) -> AnyElement {
    thread_local! {
        static FILLET_CACHE: RefCell<HashMap<(u8, u32), Arc<Image>>> = RefCell::new(HashMap::new());
    }
    let (dw, dh, rw, rh, path) = kind.spec();
    let image = FILLET_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        let key = (kind as u8, bg_rgb);
        if let Some(existing) = map.get(&key) {
            return existing.clone();
        }
        if map.len() > 128 {
            map.clear();
        }
        let svg = format!(
            r#"<svg width="{rw}" height="{rh}" viewBox="0 0 {dw:.0} {dh:.0}" xmlns="http://www.w3.org/2000/svg"><path d="{path}" fill="{fill}"/></svg>"#,
            fill = format_args!("#{bg_rgb:06x}"),
        );
        let built = Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()));
        map.insert(key, built.clone());
        built
    });
    img(image)
        .w(px(dw))
        .h(px(dh))
        .object_fit(ObjectFit::Fill)
        .flex_none()
        .into_any_element()
}

pub fn notch_fillets(pos: HotPosition, bg_rgb: u32) -> Vec<AnyElement> {
    let mut out = Vec::with_capacity(2);
    match pos {
        HotPosition::TopCenter => {
            out.push(
                div()
                    .absolute()
                    .top_0()
                    .left(px(-18.))
                    .child(fillet_el(FilletKind::TopLeftAttach, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .top_0()
                    .right(px(-18.))
                    .child(fillet_el(FilletKind::TopRightAttach, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::BottomCenter => {
            out.push(
                div()
                    .absolute()
                    .bottom(px(-1.))
                    .left(px(-18.))
                    .child(fillet_el(FilletKind::BotLeftAttach, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .bottom(px(-1.))
                    .right(px(-18.))
                    .child(fillet_el(FilletKind::BotRightAttach, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::MiddleLeft => {
            out.push(
                div()
                    .absolute()
                    .left_0()
                    .top(px(-18.))
                    .child(fillet_el(FilletKind::LeftTopAttach, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .left_0()
                    .bottom(px(-18.))
                    .child(fillet_el(FilletKind::LeftBotAttach, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::MiddleRight => {
            out.push(
                div()
                    .absolute()
                    .right_0()
                    .top(px(-18.))
                    .child(fillet_el(FilletKind::RightTopAttach, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .right_0()
                    .bottom(px(-18.))
                    .child(fillet_el(FilletKind::RightBotAttach, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::TopLeft => {
            out.push(
                div()
                    .absolute()
                    .top_0()
                    .right(px(-18.))
                    .child(fillet_el(FilletKind::TopRightAttach, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .left_0()
                    .bottom(px(-18.))
                    .child(fillet_el(FilletKind::LeftBotAttach, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::TopRight => {
            out.push(
                div()
                    .absolute()
                    .top_0()
                    .left(px(-18.))
                    .child(fillet_el(FilletKind::TopLeftAttach, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .right_0()
                    .bottom(px(-18.))
                    .child(fillet_el(FilletKind::RightBotAttach, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::BottomLeft => {
            out.push(
                div()
                    .absolute()
                    .bottom(px(-1.))
                    .right(px(-18.))
                    .child(fillet_el(FilletKind::BotRightAttach, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .left_0()
                    .top(px(-18.))
                    .child(fillet_el(FilletKind::LeftTopAttach, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::BottomRight => {
            out.push(
                div()
                    .absolute()
                    .bottom(px(-1.))
                    .left(px(-18.))
                    .child(fillet_el(FilletKind::BotLeftAttach, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .right_0()
                    .top(px(-18.))
                    .child(fillet_el(FilletKind::RightTopAttach, bg_rgb))
                    .into_any_element(),
            );
        }
    }
    out
}
