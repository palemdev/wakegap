use super::{Look, Pen, Rings, Runway, Scope, Spot, Target, View, GROUND, MILE};
use canvas::{Align, Sheet};
use tb_types::{Quad, Stroke, Texture, WHITE};

const SIZE: (u32, u32) = (1920, 1080);
fn plain() -> Pen {
    Pen::new(2.0, [1.0; 4])
}

/// 100 m for each pixel, and the origin in the middle.
const VIEW: ([f64; 2], f64) = ([0.0, 0.0], 100.0);

fn drawn(draw: impl Fn(&mut Scope)) -> (Vec<Stroke>, Vec<Quad>) {
    let sheet = Sheet::new();
    let mut scope = Scope::new(View::new(VIEW.0, VIEW.1, SIZE), &sheet, Texture(1));
    draw(&mut scope);
    let (strokes, quads) = scope.into_parts();
    for stroke in &strokes {
        let Stroke { x0, y0, x1, y1, width, colour } = *stroke;
        assert!([x0, y0, x1, y1, width].iter().chain(&colour).all(|part| part.is_finite()) && width > 0.0);
        let margin = 0.5 * width + 2.1;
        assert!([x0, x1].iter().all(|x| *x >= -margin && *x <= 1920.0 + margin));
        assert!([y0, y1].iter().all(|y| *y >= -margin && *y <= 1080.0 + margin));
    }
    for quad in &quads {
        assert!(quad.x >= 0.0 && quad.y >= 0.0 && quad.x + quad.w <= 1920.0 && quad.y + quad.h <= 1080.0);
        assert!([quad.u0, quad.v0, quad.u1, quad.v1].iter().all(|part| part.is_finite()));
    }
    (strokes, quads)
}

fn target(x: f64, y: f64) -> Target<'static> {
    Target { place: [x, y], velocity: [100.0, 0.0], trail: &[], look: Look::Plain, name: "FLK214", info: "048↑250" }
}

fn is_near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.02
}

#[test]
fn north_is_up_and_the_mouse_finds_the_same_place() {
    let view = View::new([1000.0, 2000.0], 50.0, SIZE);
    assert!(view.pixel([1000.0, 2000.0]) == [960.0, 540.0]);
    assert!(view.pixel([1500.0, 2000.0]) == [970.0, 540.0]);
    assert!(view.pixel([1000.0, 2500.0]) == [960.0, 530.0]);
    let back = view.place(view.pixel([-345.0, 678.0]));
    assert!((back[0] + 345.0).abs() < 1e-6 && (back[1] - 678.0).abs() < 1e-6);
}

#[test]
fn a_line_ends_at_its_places_and_is_cut_at_the_window() {
    let (strokes, _) = drawn(|scope| {
        scope.line([0.0, 0.0], [1000.0, 1000.0], plain());
        scope.line([-1e9, 0.0], [1e9, 0.0], plain());
        scope.line([0.0, 1e6], [1e6, 1e6], plain());
    });
    assert!(strokes.len() == 2);
    assert!(strokes[0] == Stroke::new([960.0, 540.0], [970.0, 530.0], 2.0, [1.0; 4]));
    assert!(is_near(strokes[1].x0, -3.0) && is_near(strokes[1].x1, 1923.0) && is_near(strokes[1].y0, 540.0));
}

#[test]
fn polylines_have_a_stroke_for_each_piece() {
    let places = [[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0], [0.0, 0.0]];
    assert!(drawn(|scope| scope.polyline(&places, plain())).0.len() == 3);
    assert!(drawn(|scope| scope.polyline(&places[..1], plain())).0.is_empty());
    assert!(drawn(|scope| scope.polyline(&[], plain())).0.is_empty());
}

#[test]
fn circles_are_round_and_closed() {
    let (strokes, _) = drawn(|scope| scope.circle([0.0, 0.0], 30_000.0, plain()));
    assert!(strokes.len() > 40 && strokes.len() < 200);
    let away = |x: f32, y: f32| (x - 960.0).hypot(y - 540.0);
    for i in 0..strokes.len() {
        let (one, next) = (strokes[i], strokes[(i + 1) % strokes.len()]);
        assert!(is_near(away(one.x0, one.y0), 300.0));
        assert!((away(0.5 * (one.x0 + one.x1), 0.5 * (one.y0 + one.y1)) - 300.0).abs() < 0.12);
        assert!(is_near(one.x1, next.x0) && is_near(one.y1, next.y0));
    }
    // A quarter to the left, from the east to the north.
    let quarter = std::f64::consts::FRAC_PI_2;
    let (strokes, _) = drawn(|scope| scope.arc([0.0, 0.0], 30_000.0, 0.0, quarter, plain()));
    let (first, last) = (strokes[0], strokes[strokes.len() - 1]);
    assert!(is_near(first.x0, 1260.0) && is_near(first.y0, 540.0) && is_near(last.x1, 960.0) && is_near(last.y1, 240.0));
}

/// 100 pixels, of which 6 are drawn and 4 aren't, and the same if a corner without a turn is on the way.
#[test]
fn dashes_and_gaps_have_their_lengths() {
    let pen = plain().dashed(6.0, 4.0);
    let (strokes, _) = drawn(|scope| scope.line([0.0, 0.0], [10_000.0, 0.0], pen));
    assert!(strokes.len() == 10);
    for (i, stroke) in strokes.iter().enumerate() {
        // With the round ends, which are a pixel long each.
        let begin = 960.0 + 10.0 * i as f32;
        assert!(is_near(stroke.x0, begin + 1.0) && is_near(stroke.x1, begin + 5.0));
    }
    let (bent, _) = drawn(|scope| scope.polyline(&[[0.0, 0.0], [330.0, 0.0], [10_000.0, 0.0]], pen));
    assert!(bent.len() == 11);
    assert!(is_near(bent[0].x1, 963.3) && is_near(bent[1].x0, 963.3) && is_near(bent[1].x1, 965.0) && is_near(bent[2].x0, 971.0));
    // One that comes from far away has no more dashes than the window has room for.
    let (long, _) = drawn(|scope| scope.line([-1e10, 0.0], [1e10, 0.0], pen));
    assert!(long.len() > 190 && long.len() < 200);
}

#[test]
fn a_runway_has_a_tick_for_each_mile() {
    // One lands to the west, so the line goes to the east.
    let runway = Runway { threshold: [0.0, 0.0], end: [-3000.0, 0.0] };
    let (strokes, _) = drawn(|scope| scope.runway(&runway, 10));
    assert!(strokes.len() == 12);
    let mile = (MILE / 100.0) as f32;
    assert!(is_near(strokes[0].x1, 960.0 + 10.0 * mile));
    for i in 1..11 {
        let tick = strokes[i];
        assert!(is_near(tick.x0, 960.0 + i as f32 * mile) && is_near(tick.x0, tick.x1));
        assert!(is_near((tick.y1 - tick.y0).abs(), if i % 5 == 0 { 14.0 } else { 6.0 }));
    }
    assert!(is_near(strokes[11].x1, 930.0));
    let nowhere = Runway { threshold: [0.0, 0.0], end: [0.0, 0.0] };
    assert!(drawn(|scope| scope.runway(&nowhere, 10)).0.is_empty());
}

#[test]
fn rings_and_high_ground_say_what_they_are() {
    let rings = Rings { middle: [0.0, 0.0], step: 5.0 * MILE, count: 3 };
    // "5", "10" and "15".
    assert!(drawn(|scope| scope.rings(&rings)).1.len() == 5);
    let (strokes, quads) = drawn(|scope| scope.high_ground(&[[0.0, 0.0], [9e3, 0.0], [9e3, 9e3]], "6,500 ft"));
    assert!(strokes.len() == 3 && quads.len() == 7);
    assert!(drawn(|scope| scope.high_ground(&[], "6,500 ft")).0.is_empty());
}

#[test]
fn a_target_has_its_trail_its_minute_and_its_label() {
    let trail = [[-1000.0, 0.0], [-2000.0, 0.0], [-3000.0, 0.0]];
    let one = Target { trail: &trail, ..target(0.0, 0.0) };
    let (strokes, quads) = drawn(|scope| scope.targets(&[one], &[]));
    // Three dots, the way ahead, the line to the label, and the square with its four sides.
    assert!(strokes.len() == 10);
    assert!(is_near(strokes[0].x0, 950.0) && strokes[0].x0 == strokes[0].x1);
    // 100 m/s for a minute are 60 pixels.
    assert!(is_near(strokes[3].x1, 1020.0) && is_near(strokes[3].y1, 540.0));
    // The plate, twelve letters and one arrow, whose rows are one pixel high.
    assert!(quads[0].texture == WHITE && quads[0].colour[..3] == GROUND[..3]);
    assert!(quads.iter().filter(|quad| quad.texture == Texture(1)).count() == 12);
    assert!(quads.iter().filter(|quad| quad.texture == WHITE && quad.h == 1.0).count() == 10);
    // All of it is on its plate.
    let plate = quads[0];
    assert!(quads.iter().all(|quad| quad.x >= plate.x && quad.x + quad.w <= plate.x + plate.w));
    assert!(quads.iter().all(|quad| quad.y >= plate.y && quad.y + quad.h <= plate.y + plate.h));
    // Nobody sees one that is outside, nor its label.
    let (strokes, quads) = drawn(|scope| scope.targets(&[target(1e6, 0.0)], &[]));
    assert!(strokes.is_empty() && quads.is_empty());
}

/// An arrow up is the mirror image of one down.
#[test]
fn arrows_point_up_and_down() {
    let widths = |info: &'static str| {
        let (_, quads) = drawn(|scope| scope.targets(&[Target { info, ..target(0.0, 0.0) }], &[]));
        let mut rows: Vec<Quad> = quads.into_iter().filter(|quad| quad.texture == WHITE && quad.h == 1.0).collect();
        rows.sort_by(|a, b| a.y.total_cmp(&b.y));
        rows.iter().map(|quad| quad.w).collect::<Vec<f32>>()
    };
    let (up, mut down) = (widths("↑"), widths("↓"));
    assert!(up[0] < up[3] && up[3] > up[5]);
    down.reverse();
    assert!(up == down);
}

#[test]
fn labels_make_room_for_each_other() {
    let sheet = Sheet::new();
    let scope = Scope::new(View::new(VIEW.0, VIEW.1, SIZE), &sheet, Texture(1));
    let mut targets = Vec::new();
    for i in 0..24 {
        targets.push(target(5500.0 * (i % 6) as f64, 4500.0 * (i / 6) as f64));
    }
    let overlaps = |spots: &[Spot]| {
        let plates: Vec<_> = targets.iter().zip(spots).map(|(one, spot)| scope.label_plate(one, scope.label_size(one), *spot)).collect();
        let mut count = 0;
        for i in 0..plates.len() {
            for j in 0..i {
                count += (plates[i].shared(&plates[j], 0.0) > 0.0) as u32;
            }
        }
        count
    };
    assert!(overlaps(&[Spot::default(); 24]) > 10);
    let spots = scope.spots(&targets, &[]);
    assert!(spots.len() == 24 && overlaps(&spots) == 0);
    // Nothing has moved, so the labels don't either.
    assert!(scope.spots(&targets, &spots) == spots);
    assert!(scope.spots(&[], &spots).is_empty());
    for number in 0..Spot::COUNT {
        let plate = scope.label_plate(&targets[0], scope.label_size(&targets[0]), Spot::new(number));
        assert!(!plate.has(scope.view().pixel(targets[0].place), 4.0));
    }
}

#[test]
fn labels_leave_notes_free() {
    let sheet = Sheet::new();
    let mut scope = Scope::new(View::new(VIEW.0, VIEW.1, SIZE), &sheet, Texture(1));
    let targets = [target(0.0, 0.0)];
    let before = scope.spots(&targets, &[]);
    let plate = scope.label_plate(&targets[0], scope.label_size(&targets[0]), before[0]);
    let middle = scope.view().place([plate.x + 0.5 * plate.w, plate.y + 0.5 * plate.h]);
    scope.note(middle, [0.0, 0.0], Align::Centre, 9.0, "15", [1.0; 4]);
    assert!(scope.spots(&targets, &[]) != before);
}

/// The backend refuses a whole picture for one number that isn't finite, so none may come out, whatever goes in.
#[test]
fn any_numbers_are_safe() {
    let odd = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e308, -1e308, 1e-308, 0.0, -1.0, 7e4];
    for &a in &odd {
        for &b in &odd {
            let (strokes, _) = drawn(|scope| {
                scope.line([a, b], [b, a], plain());
                scope.line([0.0, 0.0], [b, a], plain().dashed(a, b));
                scope.line([0.0, 0.0], [900.0, 0.0], Pen::new(a, [b as f32; 4]));
                scope.circle([a, 0.0], b, plain());
                scope.arc([0.0, 0.0], 1000.0, a, b, plain().dashed(3.0, a));
                scope.note([a, b], [b, a], Align::Centre, 10.0, "words", [1.0; 4]);
                scope.note([0.0, 0.0], [0.0, 0.0], Align::Centre, a, "words", [1.0; 4]);
                scope.rings(&Rings { middle: [a, b], step: b, count: 3 });
                scope.rings(&Rings { middle: [0.0, 0.0], step: a, count: u32::MAX });
                scope.runway(&Runway { threshold: [a, b], end: [0.0, a] }, 3);
                scope.runway(&Runway { threshold: [0.0, 0.0], end: [900.0, 0.0] }, u32::MAX);
                scope.high_ground(&[[a, b], [0.0, 0.0], [b, a]], "1");
                let trail = [[a, a], [b, b]];
                let targets = [target(a, b), Target { velocity: [a, b], trail: &trail, ..target(0.0, 0.0) }];
                let spots = scope.spots(&targets, &[Spot::new(usize::MAX)]);
                scope.targets(&targets, &spots);
            });
            assert!(strokes.len() < 60_000);
            let view = View::new([a, b], a, (0, u32::MAX));
            assert!(view.pixel([0.0, 0.0]).iter().all(|part| part.is_finite()) && view.metres_per_pixel() > 0.0);
        }
    }
}
