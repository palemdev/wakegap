use super::*;
use canvas::Sheet;
use flight::Turn;
use pilot::Word;
use shift::{Said, Voice, SECOND};

const SIZE: (u32, u32) = (1920, 1080);

struct Player {
    desk: Desk,
    shift: Shift,
    sheet: Sheet,
}

impl Player {
    /// Some seconds after the first aircraft came, with a picture on the screen.
    fn new(size: (u32, u32)) -> Player {
        let mut player = Player { desk: Desk::new(Texture(1), size), shift: Shift::first(), sheet: Sheet::new() };
        for _ in 0..5 * SECOND {
            player.shift.step();
        }
        assert!(player.look().is_empty());
        player
    }

    fn pass(&mut self, seconds: f64) -> Vec<Wish> {
        let mut wishes = Vec::new();
        self.desk.pass(seconds, &self.shift, &mut wishes);
        wishes
    }

    fn look(&mut self) -> Vec<Wish> {
        let wishes = self.pass(0.0);
        self.desk.draw(&self.shift, &self.sheet);
        wishes
    }

    fn send(&mut self, event: Event) -> Vec<Wish> {
        let mut wishes = Vec::new();
        self.desk.handle(&event, &self.shift, &mut wishes);
        wishes
    }

    fn click(&mut self, at: [i32; 2], down: bool) -> Vec<Wish> {
        self.send(Event::MouseButton { button: LEFT, down, at })
    }

    fn move_to(&mut self, at: [i32; 2]) -> Vec<Wish> {
        self.send(Event::MouseMove { x: 0.0, y: 0.0, at })
    }

    /// The first aircraft's place in the picture.
    fn aircraft(&self) -> [i32; 2] {
        let (_, [x, y], _) = self.desk.targets[0];
        [x as i32, y as i32]
    }

    fn button(&self, press: Press) -> [i32; 2] {
        let (place, _) = self.desk.buttons.iter().find(|(_, other)| *other == press).unwrap();
        [(place.x + 0.5 * place.w) as i32, (place.y + 0.5 * place.h) as i32]
    }
}

fn heading(degrees: u32) -> Wish {
    Wish::Say(0, Order::Heading { degrees, turn: Turn::Shortest })
}

#[test]
fn a_new_aircraft_shows_at_once_and_the_others_wait_for_the_antenna() {
    let mut player = Player { desk: Desk::new(Texture(1), SIZE), shift: Shift::first(), sheet: Sheet::new() };
    let mut places = Vec::new();
    for tick in 0..103 * SECOND {
        player.shift.step();
        player.pass(0.0);
        for craft in &player.shift.craft {
            assert!(player.desk.radar.place_of(craft.id).is_some());
        }
        // The second one comes at 100 s, when the antenna does too, so only the first one's place is looked at here.
        if tick > 5 * SECOND && places.last() != Some(&player.desk.radar.place_of(0)) {
            places.push(player.desk.radar.place_of(0));
        }
    }
    assert!(places.len() == 25);
}

#[test]
fn a_heading_is_dragged_out_of_an_aircraft() {
    for size in [SIZE, (1280, 720), (3840, 2160)] {
        for (x, y, degrees) in [(200, 0, 90), (-200, 0, 270), (0, -200, 360), (0, 200, 180), (100, -100, 45)] {
            let mut player = Player::new(size);
            let from = player.aircraft();
            assert!(player.click(from, true).is_empty() && player.desk.chosen == Some(0));
            assert!(player.move_to([from[0] + x, from[1] + y]).is_empty());
            player.look();
            assert!(player.click([from[0] + x, from[1] + y], false) == [heading(degrees)]);
            assert!(player.desk.drag.is_none());
        }
    }
}

#[test]
fn a_click_only_chooses_and_a_drag_can_be_given_up() {
    let mut player = Player::new(SIZE);
    let from = player.aircraft();
    player.click(from, true);
    assert!(player.click([from[0] + 3, from[1]], false).is_empty() && player.desk.chosen == Some(0));
    for stop in [Event::Key { scancode: KEY_ESCAPE, down: true }, Event::MouseButton { button: RIGHT, down: true, at: from }, Event::Focus(false)] {
        player.click(from, true);
        player.move_to([from[0] + 300, from[1]]);
        assert!(player.send(stop).is_empty());
        assert!(player.click([from[0] + 300, from[1]], false).is_empty());
    }
    // Beside all aircraft, nothing is chosen.
    player.click([5, 540], true);
    assert!(player.desk.chosen.is_none());
}

#[test]
fn the_wheel_over_an_aircraft_is_one_order_for_its_height() {
    let mut player = Player::new(SIZE);
    let at = player.aircraft();
    player.move_to(at);
    for _ in 0..3 {
        assert!(player.send(Event::MouseWheel { x: 0.0, y: -1.0 }).is_empty());
        assert!(player.pass(0.3).is_empty());
    }
    assert!(player.pass(0.5) == [Wish::Say(0, Order::Altitude { feet: 5000 })]);
    assert!(player.pass(5.0).is_empty());
    // It goes no lower than what may be given, and elsewhere it zooms.
    for _ in 0..20 {
        player.send(Event::MouseWheel { x: 0.0, y: -10.0 });
    }
    assert!(player.pass(1.0) == [Wish::Say(0, Order::Altitude { feet: 2000 })]);
    let span = player.desk.span;
    player.move_to([5, 540]);
    player.send(Event::MouseWheel { x: 0.0, y: 1.0 });
    assert!(player.desk.span < span && player.desk.dialled.is_none());
}

#[test]
fn the_panel_gives_the_same_orders() {
    let mut player = Player::new(SIZE);
    player.look();
    let at = player.button(Press::Choose(0));
    player.click(at, true);
    player.look();
    let at = player.button(Press::Turn(0, Dial::Speed, -1));
    player.click(at, true);
    player.click(at, true);
    // Another number speaks the first one.
    let at = player.button(Press::Turn(0, Dial::Heading, 1));
    assert!(player.click(at, true) == [Wish::Say(0, Order::Speed { knots: 230 })]);
    // From the north by west, so it flew 165.
    let at = player.button(Press::Clear(0));
    assert!(player.click(at, true) == [heading(170), Wish::Say(0, Order::Approach)]);
    assert!(player.send(Event::Key { scancode: KEY_I, down: true }) == [Wish::Say(0, Order::Approach)]);
    player.shift.instruct(0, Order::Approach);
    assert!(player.send(Event::Key { scancode: KEY_I, down: true }).is_empty());
}

#[test]
fn time_stops_and_runs_faster() {
    let mut player = Player::new(SIZE);
    assert!(player.desk.pace() == 1);
    player.send(Event::Key { scancode: KEY_4, down: true });
    assert!(player.desk.pace() == 8);
    player.send(Event::Key { scancode: KEY_SPACE, down: true });
    assert!(player.desk.pace() == 0);
    let at = player.button(Press::Pace(2));
    player.click(at, true);
    assert!(player.desk.pace() == 2);
    assert!(player.send(Event::Key { scancode: KEY_ESCAPE, down: true }) == [Wish::Menu]);
}

#[test]
fn dials_go_by_whole_steps_and_round() {
    assert!(turned(163, Dial::Heading, 1) == 165 && turned(163, Dial::Heading, -1) == 160);
    assert!(turned(360, Dial::Heading, 1) == 5 && turned(5, Dial::Heading, -1) == 360);
    assert!(turned(4500, Dial::Height, 1) == 5000 && turned(4500, Dial::Height, -1) == 4000);
    assert!(turned(u32::MAX, Dial::Height, i32::MAX) == MOST_FEET && turned(0, Dial::Speed, i32::MIN) == LEAST_KNOTS);
}

#[test]
fn any_events_and_sizes_are_fine() {
    let mut player = Player::new(SIZE);
    let mut word = 7u64;
    let mut next = |limit: u64| {
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (word >> 33) % limit
    };
    for _ in 0..3000 {
        let at = if next(3) == 0 { player.aircraft() } else { [next(4000) as i32 - 1000, next(2000) as i32 - 500] };
        let down = next(2) == 0;
        let event = match next(8) {
            0 => Event::Resized { width: next(4000) as u32, height: next(3000) as u32 },
            1 => Event::MouseWheel { x: 0.0, y: [f32::NAN, f32::INFINITY, 1.0, -1.0, 0.1, -1e30][next(6) as usize] },
            2 => Event::Key { scancode: next(60) as u32, down },
            3 | 4 => Event::MouseMove { x: 0.0, y: 0.0, at },
            _ => Event::MouseButton { button: next(4) as u32, down, at },
        };
        let mut wishes = player.send(event);
        wishes.extend(player.pass(0.1));
        for wish in wishes {
            if let Wish::Say(id, order) = wish {
                assert!(player.shift.instruct(id, order));
            }
        }
        if next(30) == 0 {
            player.desk.draw(&player.shift, &player.sheet);
        }
        // It would fly out of the airspace otherwise.
        if player.shift.tick < 400 * SECOND {
            player.shift.step();
        }
        if player.desk.targets.is_empty() {
            break;
        }
    }
}

#[test]
fn calls_sound_like_calls() {
    let call = shift::FIRST[0].call;
    let said = |voice| phrase(&Said { tick: 0, call, voice, feet: 8000 }, "24");
    assert!(said(Voice::Controller(Order::Altitude { feet: 4000 })) == "Möwe 308, descend to 4,000 ft.");
    assert!(said(Voice::Controller(Order::Heading { degrees: 5, turn: Turn::Left })) == "Möwe 308, turn left heading 005.");
    assert!(said(Voice::Pilot(Word::Does(Order::Approach))) == "Cleared ILS 24, Möwe 308.");
}
