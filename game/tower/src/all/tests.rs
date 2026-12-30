use super::*;
use math::wrap_half;
use pilot::Order;
use shift::{moorfeld, SECOND};

const SIZE: (u32, u32) = (1920, 1080);

fn tower() -> Tower {
    Tower::new(&moorfeld().unwrap())
}

fn all_meshes(count: usize) -> Vec<Option<Mesh>> {
    (0..count).map(|i| Some(Mesh(i as i32))).collect()
}

/// By the matrix that the graphics card gets.
fn projected(lens: &Lens, away: Vec3) -> ([f64; 2], f64) {
    let m = lens.matrix().map(|part| part as f64);
    let row = |i: usize| m[i] * away.x + m[4 + i] * away.y + m[8 + i] * away.z + m[12 + i];
    ([(row(0) / row(3) + 1.0) * 960.0, (row(1) / row(3) + 1.0) * 540.0], row(2) / row(3))
}

#[test]
fn every_shape_is_whole() {
    let shapes = shapes(&moorfeld().unwrap());
    assert!(shapes.len() == ON_AIRCRAFT + KINDS_OF_LAMPS * KINDS.len());
    for (i, shape) in shapes.iter().enumerate() {
        // Only the propellers of jets are missing.
        assert!(shape.indices.is_empty() == (i >= AIRCRAFT + PARTS && i < NAMES && (i - AIRCRAFT) % PARTS == 3));
        assert!(shape.indices.len() % 3 == 0 && shape.indices.iter().all(|index| (*index as usize) < shape.vertices.len()));
        assert!(shape.vertices.iter().all(|vertex| vertex.position.iter().chain(&vertex.colour).all(|part| part.is_finite())));
    }
}

/// How far a shape's triangles wind against their normals at most, as the cosine between the two.
fn worst(shape: &Shape) -> f64 {
    let mut worst: f64 = 1.0;
    for triangle in shape.indices.chunks(3) {
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|i| {
            let vertex = &shape.vertices[i as usize];
            (vec3(vertex.position[0] as f64, vertex.position[1] as f64, vertex.position[2] as f64), vertex.normal())
        });
        let across = (b.0 - a.0).cross(c.0 - a.0);
        if across.length() > 1e-6 {
            worst = worst.min(across.normalized_or(math::UP).dot((a.1 + b.1 + c.1).normalized_or(math::UP)));
        }
    }
    worst
}

#[test]
fn wings_and_hulls_look_outwards_and_stand_on_their_wheels() {
    for kind in KINDS {
        let parts = aircraft::parts(kind);
        for shape in [&parts.painted, &parts.hull, &parts.gear, &parts.propeller, &parts.flaps, &parts.spoilers].into_iter().chain(&parts.names) {
            assert!(worst(shape) > -1e-3);
        }
        // A wheel has corners, so its lowest ones needn't touch the ground.
        let lowest = parts.gear.vertices.iter().fold(9.0, |least: f32, vertex| least.min(vertex.position[2]));
        assert!(lowest > -0.001 && lowest < 0.05);
    }
}

#[test]
fn a_pixel_is_where_the_card_draws_it() {
    let tower = tower();
    for (x, y, z) in [(0.0, 0.0, 0.0), (1500.0, 0.0, 0.0), (1400.0, -372.0, 10.0), (-5000.0, 0.0, 300.0)] {
        let away = tower.place(x, y, z) - tower.eye();
        let lens = Lens::new(&Look { field: 0.3, ..Look::towards(tower.eye(), tower.place(700.0, 100.0, 0.0)) }, SIZE, 1500.0);
        if let Some((pixel, _)) = lens.pixel(away) {
            let (other, depth) = projected(&lens, away);
            assert!((pixel[0] - other[0]).abs() < 0.01 && (pixel[1] - other[1]).abs() < 0.01 && depth > 0.0 && depth <= 1.0);
        }
        // What one looks at is in the middle of the free part.
        let lens = Lens::new(&Look::towards(tower.eye(), tower.place(x, y, z)), SIZE, 1500.0);
        let (pixel, _) = lens.pixel(away).unwrap();
        assert!((pixel[0] - 750.0).abs() < 1e-6 && (pixel[1] - 540.0).abs() < 1e-6);
    }
}

#[test]
fn right_is_right_and_dragging_holds_what_is_below_the_pointer() {
    // Looking north, the east is at the right, and up is up.
    let north = Look { heading: 0.0, up: 0.0, field: 0.5 };
    let lens = Lens::new(&north, SIZE, 1920.0);
    let (pixel, _) = lens.pixel(vec3(10.0, 100.0, 5.0)).unwrap();
    assert!(pixel[0] > 960.0 && pixel[1] < 540.0 && lens.pixel(vec3(0.0, -5.0, 0.0)).is_none());
    let mut look = north;
    look.drag(100.0, 50.0, 1080.0);
    let (moved, _) = Lens::new(&look, SIZE, 1920.0).pixel(vec3(0.0, 1000.0, 0.0)).unwrap();
    assert!((moved[0] - 1060.0).abs() < 3.0 && (moved[1] - 590.0).abs() < 3.0);
}

#[test]
fn any_numbers_leave_a_look_that_can_be_drawn() {
    let mut look = tower().look;
    for value in [f64::NAN, f64::INFINITY, -1e300, 1e300, 0.0, 55.0, -3.0] {
        look.drag(value, value, value);
        look.zoom(value);
        look.follow(vec3(value, 1.0, value), value);
        look.follow(math::ZERO, 0.1);
        if !look.heading.is_finite() || !look.up.is_finite() {
            panic!("it is lost");
        }
        assert!(Lens::new(&look, (0, 0), value.min(1.0)).matrix().len() == 16 && look.field > 0.0);
    }
}

/// Nobody jumps, neither in the queue nor on the way from the runway to a stand, in a whole shift.
#[test]
fn everybody_moves_smoothly_through_a_whole_shift() {
    for number in [1, 3] {
        move_smoothly(Shift::load(number, 7).unwrap());
    }
}

fn move_smoothly(mut shift: Shift) {
    let mut tower = Tower::new(&shift.airport);
    let mut controller = controller::Controller::new();
    let mut landed = 0;
    while !shift.is_over() {
        for (id, order) in controller.think(&shift) {
            shift.instruct(id, order);
        }
        let before = shift.landed;
        shift.step();
        tower.watch(&shift);
        landed += (shift.landed - before) as usize;
        for (was, is) in tower.shown(0.0).iter().zip(tower.shown(1.0)) {
            let moved = (is.pose.place - was.pose.place).length();
            // 175 m/s and the wind, and on the ground no faster than one rolls.
            assert!(moved < 11.0 && was.pose.place.is_finite());
            assert!(wrap_half(is.pose.heading - was.pose.heading).abs() < 0.1 && (is.pose.pitch - was.pose.pitch).abs() < 0.01);
            assert!(is.pose.place.z >= shift.airport.runway.threshold.z - 0.01);
        }
        // Two on the ground are never within each other.
        if shift.tick % (5 * SECOND) == 0 && !shift.has_tower {
            let still: Vec<Shown> = tower.shown(1.0).into_iter().filter(|shown| shown.id.is_none()).collect();
            assert!(still.len() == 5 + landed.min(8));
        }
    }
    assert!(landed > 5);
}

#[test]
fn those_who_wait_stand_one_behind_the_other() {
    let mut shift = Shift::load(1, 7).unwrap();
    let mut tower = Tower::new(&shift.airport);
    while shift.craft.iter().filter(|craft| craft.is_waiting()).count() < 3 {
        shift.step();
        tower.watch(&shift);
    }
    let first = shift.craft.iter().find(|craft| craft.is_waiting()).unwrap().id;
    let places = |tower: &Tower, shift: &Shift| -> Vec<Vec3> {
        let is_waiting = |shown: &Shown| shown.id.and_then(|id| shift.find(id)).is_some_and(|craft| craft.is_waiting());
        tower.shown(1.0).iter().filter(|shown| is_waiting(shown)).map(|shown| shown.pose.place).collect()
    };
    let all = places(&tower, &shift);
    assert!((all[1] - all[0]).length() > 60.0 && (all[2] - all[1]).length() > 50.0);
    shift.instruct(first, Order::TakeOff);
    for _ in 0..60 * SECOND {
        shift.step();
        tower.watch(&shift);
    }
    // They have moved up.
    assert!((places(&tower, &shift)[0] - all[0]).length() < 1.0);
}

#[test]
fn the_binoculars_follow_until_it_is_gone() {
    let mut shift = Shift::first();
    let mut tower = Tower::new(&shift.airport);
    for _ in 0..200 {
        shift.step();
        tower.watch(&shift);
    }
    tower.followed = Some(0);
    for _ in 0..200 {
        tower.pass(0.05, 0.5);
    }
    let lens = Lens::new(&tower.look, SIZE, 1500.0);
    let sight = tower.sights(&lens, 0.5).into_iter().find(|sight| sight.id == 0).unwrap();
    assert!((sight.pixel[0] - 750.0).abs() < 1.0 && (sight.pixel[1] - 540.0).abs() < 1.0);
    let count = shapes(&shift.airport).len();
    let (camera, draws) = tower.world(&all_meshes(count), &lens, 0.5);
    assert!(draws.len() > AIRCRAFT && draws.iter().all(|draw| draw.transform.iter().all(|part| part.is_finite())));
    assert!(camera.view_projection.iter().chain(camera.light.maps.iter().flatten()).all(|part| part.is_finite()));
    shift.craft.clear();
    tower.watch(&shift);
    tower.pass(0.05, 0.5);
    assert!(tower.followed.is_none());
}

/// The sun is in the south-west in the afternoon.
#[test]
fn the_sun_is_where_it_belongs() {
    let sun = weather::FINE.day().sun;
    assert!(sun.x < -0.3 && sun.y < -0.1 && sun.z > 0.4);
}

#[test]
fn no_wing_reaches_the_vehicles_between_the_stands() {
    for kind in KINDS {
        let parts = aircraft::parts(kind);
        let widest = [&parts.painted, &parts.hull].into_iter().flat_map(|shape| &shape.vertices).fold(0.0, |most: f32, vertex| most.max(vertex.position[1].abs()));
        assert!((widest as f64) < apron::between(0) - plan::stand(0) - apron::HALF_STRIP - 0.9);
    }
}

/// A little above what they have now, which takes 15 % longer to draw on the apron than the first, plain models did.
#[test]
fn shapes_are_small_enough() {
    let shapes = shapes(&moorfeld().unwrap());
    let triangles = |shape: &Shape| shape.indices.len() / 3;
    for number in 0..KINDS.len() {
        let first = AIRCRAFT + PARTS * number;
        assert!(shapes[first..first + PARTS].iter().map(triangles).sum::<usize>() < 26_000);
    }
    assert!(shapes[NAMES..LAMPS].iter().all(|shape| !shape.indices.is_empty() && triangles(shape) < 1_500));
    assert!(triangles(&shapes[BUILDINGS]) < 110_000);
    assert!(shapes[LAMPS..ON_AIRCRAFT].iter().map(triangles).sum::<usize>() < 16_000);
}

/// All corners of a lamp's square are at the lamp, so it needs its place on the square.
#[test]
fn lamps_are_squares_around_a_point() {
    let shapes = shapes(&moorfeld().unwrap());
    let of_aircraft = (0..KINDS.len()).flat_map(|kind| (1..KINDS_OF_LAMPS).map(move |part| ON_AIRCRAFT + KINDS_OF_LAMPS * kind + part));
    for number in [LAMPS, TOWNS, FLASH].into_iter().chain(of_aircraft) {
        for corners in shapes[number].vertices.chunks(4) {
            assert!(corners.len() == 4 && corners.iter().all(|corner| corner.position == corners[0].position));
            assert!(corners[0].place[0] == -1.0 && corners[2].place == [1.0, 1.0]);
        }
    }
}

fn some_weather() -> Vec<Weather> {
    let mut all = Vec::new();
    for half_hour in 0..49 {
        for visibility in [50.0, 500.0, 5_000.0, shift::CLEAR] {
            for rain in [0.0, 0.5, 1.0] {
                all.push(Weather { hour: 0.5 * half_hour as f64, visibility, rain, wetness: rain, wind: vec3(8.0, -5.0, 0.0) });
            }
        }
    }
    all
}

#[test]
fn any_weather_has_light_that_can_be_drawn() {
    for weather in some_weather() {
        let day = weather.day();
        let colours = [day.sun_colour, day.horizon, day.middle, day.zenith, day.glow, day.from_above, day.from_below, day.trees, day.land, day.clouds];
        assert!(colours.iter().flatten().all(|part| part.is_finite() && *part >= 0.0));
        assert!([day.haze_density, day.veil, day.wetness, day.lamps, day.stars].iter().all(|part| part.is_finite() && *part >= 0.0));
        assert!((day.sun.length() - 1.0).abs() < 1e-3);
        assert!(weather.reach() >= weather.visibility);
    }
}

#[test]
fn fog_hides_the_sun_and_the_far_end() {
    let fog = Weather { visibility: 400.0, ..weather::FINE }.day();
    let fine = weather::FINE.day();
    assert!(fog.sun_colour[0] < 0.2 * fine.sun_colour[0] && fog.haze_density > 50.0 * fine.haze_density);
    let night = Weather { hour: 0.0, ..weather::FINE }.day();
    assert!(night.lamps > 0.9 && fine.lamps < 0.1 && night.stars > 0.0 && night.horizon[2] < 0.1 * fine.horizon[2]);
}

#[test]
fn rain_falls_before_the_window_only_when_it_rains() {
    let tower = tower();
    let lens = Lens::new(&tower.look, SIZE, SIZE.0 as f64);
    for weather in some_weather() {
        let drops = weather.drops(&lens, 1234.5);
        assert!(drops.is_empty() == (weather.rain == 0.0));
        assert!(drops.iter().all(|drop| [drop.x0, drop.y0, drop.x1, drop.y1, drop.width].iter().chain(&drop.colour).all(|part| part.is_finite())));
    }
}

#[test]
fn the_flash_runs_towards_the_threshold() {
    let mut last = f64::NEG_INFINITY;
    for i in 0..40 {
        let Some(x) = lamps::flash_at(0.01 * i as f64) else { continue };
        assert!(x >= last && (-900.0..0.0).contains(&x));
        last = x;
    }
    assert!(last == -30.0 && lamps::flash_at(0.45).is_none());
}

/// All sizes of the image have to be there, in blocks of 4 pixels by 4.
#[test]
fn the_light_on_the_ground_is_brightest_on_the_apron() {
    let airport = moorfeld().unwrap();
    let pools = pools(&airport);
    let side = pools.side as usize;
    assert!(pools.bytes.len() > side * side && pools.bytes[..side * side].iter().any(|part| *part > 100));
    let at = |x: f64, y: f64| {
        let place = plan::turn_of(&airport.runway).rotate(vec3(x, y, 0.0)) - lamps::pools_corner(&airport);
        let pixel = |part: f64| (part / lamps::WIDE * side as f64) as usize;
        pools.bytes[pixel(place.y) * side + pixel(place.x)]
    };
    assert!(at(plan::stand(4), plan::STAND) > 60 && at(1_400.0, 0.0) < 20);
}
