use bevy::prelude::*;

use super::{
    BOTTOM_BAR_HEIGHT, NAME_INDICATOR_GAP_PX, NAME_INDICATOR_HEIGHT_PX, NAME_INDICATOR_SAFE_EDGE_PX,
};

pub(super) fn label_width(name_length: usize) -> f32 {
    (name_length as f32 * 7.0 + 34.0).clamp(92.0, 330.0)
}

#[derive(Clone, Copy)]
pub(super) struct LabelRect {
    min: Vec2,
    max: Vec2,
}

impl LabelRect {
    fn overlaps(self, other: Self) -> bool {
        self.min.x < other.max.x
            && self.max.x > other.min.x
            && self.min.y < other.max.y
            && self.max.y > other.min.y
    }
}

pub(super) fn place_label(
    anchor: Vec2,
    width: f32,
    viewport_size: Vec2,
    accepted: &[LabelRect],
) -> Option<(Vec2, LabelRect)> {
    let max_x = viewport_size.x - width - NAME_INDICATOR_SAFE_EDGE_PX;
    let max_y = viewport_size.y
        - BOTTOM_BAR_HEIGHT
        - NAME_INDICATOR_HEIGHT_PX
        - NAME_INDICATOR_SAFE_EDGE_PX;
    if max_x < NAME_INDICATOR_SAFE_EDGE_PX || max_y < NAME_INDICATOR_SAFE_EDGE_PX {
        return None;
    }
    let raw_positions = [
        Vec2::new(
            anchor.x - width * 0.5,
            anchor.y - NAME_INDICATOR_HEIGHT_PX - NAME_INDICATOR_GAP_PX,
        ),
        Vec2::new(
            anchor.x + NAME_INDICATOR_GAP_PX,
            anchor.y - NAME_INDICATOR_HEIGHT_PX * 0.5,
        ),
        Vec2::new(
            anchor.x - width - NAME_INDICATOR_GAP_PX,
            anchor.y - NAME_INDICATOR_HEIGHT_PX * 0.5,
        ),
        Vec2::new(anchor.x - width * 0.5, anchor.y + NAME_INDICATOR_GAP_PX),
    ];
    for raw in raw_positions {
        let position = Vec2::new(
            raw.x.clamp(NAME_INDICATOR_SAFE_EDGE_PX, max_x),
            raw.y.clamp(NAME_INDICATOR_SAFE_EDGE_PX, max_y),
        );
        let rect = LabelRect {
            min: position - Vec2::splat(2.0),
            max: position + Vec2::new(width, NAME_INDICATOR_HEIGHT_PX) + Vec2::splat(2.0),
        };
        if !accepted.iter().any(|other| rect.overlaps(*other)) {
            return Some((position, rect));
        }
    }
    None
}
