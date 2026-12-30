use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};

const WIDTH: f32 = 6.0;
const HEAD_HALF_WIDTH: f32 = 8.0;
const HEAD_LENGTH: f32 = 8.0;

// A way values travel, along the points and with an arrow head on the last. The buses and the
// control unit draw theirs alike, so that one runs into the other. Each run is a rectangle some
// whole pixels wide, which egui sets on the pixels; a line would blur.
pub fn draw(painter: &Painter, points: &[Pos2], color: Color32, head: bool) {
    let pixels = painter.pixels_per_point();
    let half_width = (WIDTH * pixels).round() / pixels / 2.0;

    for (index, run) in points.windows(2).enumerate() {
        let along = (run[1] - run[0]).normalized();
        // Every run after the first covers the corner it starts in.
        let from = if index > 0 { run[0] - along * half_width } else { run[0] };
        let to = if head && index + 2 == points.len() {
            let shoulder = run[1] - along * HEAD_LENGTH;
            let side = along.rot90() * HEAD_HALF_WIDTH;

            painter.add(Shape::convex_polygon(
                vec![shoulder + side, shoulder - side, run[1]],
                color,
                Stroke::NONE,
            ));
            shoulder
        } else {
            run[1]
        };
        let across = vec2(along.y.abs(), along.x.abs()) * half_width;

        painter.rect_filled(Rect::from_two_pos(from, to).expand2(across), 0.0, color);
    }
}
