use crate::{
    domain::HotPosition,
    ui::components::{FilletCorner, paint_concave_fillet},
};
use gpui::{AnyElement, canvas, div, prelude::*, px};

fn fillet_el(corner: FilletCorner, bg_rgb: u32) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |b, _, w, _| paint_concave_fillet(w, b, corner, bg_rgb),
    )
    .size(px(18.))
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
                    .child(fillet_el(FilletCorner::TopRight, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .top_0()
                    .right(px(-18.))
                    .child(fillet_el(FilletCorner::TopLeft, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::BottomCenter => {
            out.push(
                div()
                    .absolute()
                    .bottom_0()
                    .left(px(-18.))
                    .child(fillet_el(FilletCorner::BottomRight, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .bottom_0()
                    .right(px(-18.))
                    .child(fillet_el(FilletCorner::BottomLeft, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::MiddleLeft => {
            out.push(
                div()
                    .absolute()
                    .left_0()
                    .top(px(-18.))
                    .child(fillet_el(FilletCorner::BottomLeft, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .left_0()
                    .bottom(px(-18.))
                    .child(fillet_el(FilletCorner::TopLeft, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::MiddleRight => {
            out.push(
                div()
                    .absolute()
                    .right_0()
                    .top(px(-18.))
                    .child(fillet_el(FilletCorner::BottomRight, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .right_0()
                    .bottom(px(-18.))
                    .child(fillet_el(FilletCorner::TopRight, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::TopLeft => {
            out.push(
                div()
                    .absolute()
                    .top_0()
                    .right(px(-18.))
                    .child(fillet_el(FilletCorner::TopLeft, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .left_0()
                    .bottom(px(-18.))
                    .child(fillet_el(FilletCorner::TopLeft, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::TopRight => {
            out.push(
                div()
                    .absolute()
                    .top_0()
                    .left(px(-18.))
                    .child(fillet_el(FilletCorner::TopRight, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .right_0()
                    .bottom(px(-18.))
                    .child(fillet_el(FilletCorner::TopRight, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::BottomLeft => {
            out.push(
                div()
                    .absolute()
                    .bottom_0()
                    .right(px(-18.))
                    .child(fillet_el(FilletCorner::BottomLeft, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .left_0()
                    .top(px(-18.))
                    .child(fillet_el(FilletCorner::BottomLeft, bg_rgb))
                    .into_any_element(),
            );
        }
        HotPosition::BottomRight => {
            out.push(
                div()
                    .absolute()
                    .bottom_0()
                    .left(px(-18.))
                    .child(fillet_el(FilletCorner::BottomRight, bg_rgb))
                    .into_any_element(),
            );
            out.push(
                div()
                    .absolute()
                    .right_0()
                    .top(px(-18.))
                    .child(fillet_el(FilletCorner::BottomRight, bg_rgb))
                    .into_any_element(),
            );
        }
    }
    out
}
