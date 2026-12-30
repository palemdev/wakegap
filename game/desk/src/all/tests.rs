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

fn player(size: (u32, u32), shift: Shift) -> Player {
    Player { desk: Desk::new(Texture(1), size, &shift.airport), shift, sheet: Sheet::new() }
}

impl Player {
    /// Some seconds after the first aircraft came, with a picture on the screen.
    fn new(size: (u32, u32)) -> Player {
        let mut player = player(size, Shift::first());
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
    let mut player = player(SIZE, Shift::first());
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
    let at = player.button(Press::Say(0, Order::Approach));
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
        let event = match next(10) {
            0 => Event::Resized { width: next(4000) as u32, height: next(3000) as u32 },
            1 => Event::MouseWheel { x: 0.0, y: [f32::NAN, f32::INFINITY, 1.0, -1.0, 0.1, -1e30][next(6) as usize] },
            2 => Event::Key { scancode: next(60) as u32, down },
            8 => Event::Typed(char::from(next(256) as u8)),
            9 => key([KEY_ENTER, KEY_BACKSPACE, KEY_ESCAPE][next(3) as usize]),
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

fn key(scancode: u32) -> Event {
    Event::Key { scancode, down: true }
}

impl Player {
    fn write(&mut self, text: &str) -> Vec<Wish> {
        let mut wishes = self.send(key(KEY_ENTER));
        for letter in text.chars() {
            wishes.extend(self.send(Event::Typed(letter)));
        }
        wishes.extend(self.send(key(KEY_ENTER)));
        wishes
    }
}

#[test]
fn orders_are_typed_on_a_line() {
    let mut player = Player::new(SIZE);
    assert!(!player.desk.is_typing() && player.send(Event::Typed('x')).is_empty());
    let wanted = [Wish::Say(0, Order::Heading { degrees: 270, turn: Turn::Left }), Wish::Say(0, Order::Altitude { feet: 4000 })];
    for text in ["MWE308 L270 A40", "mwe 308 l270 a4000", "308 L270 A40", "L270 A40"] {
        // The last one goes to whoever was chosen by those before.
        assert!(player.write(text) == wanted && !player.desk.is_typing() && player.desk.chosen == Some(0));
    }
    // Keys are letters here, and don't stop the time or clear anybody.
    player.send(key(KEY_ENTER));
    assert!(player.send(key(KEY_SPACE)).is_empty() && player.send(key(KEY_I)).is_empty() && player.desk.pace() == 1);
    player.send(key(KEY_ESCAPE));
    assert!(!player.desk.is_typing());
}

#[test]
fn a_mistake_in_a_line_stays_there_to_be_put_right() {
    let mut player = Player::new(SIZE);
    for text in ["XYZ9 L270", "MWE308", "MWE308 L27X", "S180"] {
        assert!(player.write(text).is_empty() && player.desk.line.as_ref().unwrap().mistake.is_some());
        player.look();
        player.send(key(KEY_ESCAPE));
    }
    player.write("MWE308 S18X");
    player.send(key(KEY_BACKSPACE));
    player.send(Event::Typed('0'));
    assert!(player.send(key(KEY_ENTER)) == [Wish::Say(0, Order::Speed { knots: 180 })]);
    // An empty line just closes, and a long one stops.
    assert!(player.write("  ").is_empty() && !player.desk.is_typing());
    player.write(&"9".repeat(500));
    assert!(player.desk.line.as_ref().unwrap().text.chars().count() == 40);
}

#[test]
fn a_departure_is_cleared_with_a_key_or_the_panel() {
    let mut player = player(SIZE, Shift::load(1, 1).unwrap());
    while !player.shift.craft.iter().any(|craft| craft.is_waiting()) {
        player.shift.step();
    }
    player.look();
    let id = player.shift.craft.iter().find(|craft| craft.is_waiting()).unwrap().id;
    // It waits beside the runway, so only the list has it.
    assert!(player.desk.pixel_of(id).is_none());
    let at = player.button(Press::Choose(id));
    player.click(at, true);
    player.look();
    assert!(player.send(key(KEY_I)).is_empty());
    let at = player.button(Press::Say(id, Order::TakeOff));
    assert!(player.click(at, true) == [Wish::Say(id, Order::TakeOff)]);
    assert!(player.send(key(KEY_T)) == [Wish::Say(id, Order::TakeOff)]);
    player.shift.instruct(id, Order::TakeOff);
    assert!(player.send(key(KEY_T)).is_empty());
}

#[test]
fn a_long_list_still_fits() {
    let mut player = player(SIZE, Shift::load(1, 1).unwrap());
    // Nobody is told anything, so departures pile up.
    for _ in 0..1800 * SECOND {
        player.shift.step();
    }
    player.look();
    let strips = player.desk.buttons.iter().filter(|(_, press)| matches!(press, Press::Choose(_))).count();
    assert!(strips == player.shift.craft.len().min(13));
}

#[test]
fn a_warning_comes_before_the_mistake_and_names_both() {
    let mut player = Player::new(SIZE);
    // Nobody is told anything, so two of them meet over the airport.
    while player.desk.looming().is_empty() {
        assert!(player.shift.incidents.is_empty());
        player.shift.step();
        player.pass(0.0);
    }
    let looming = player.desk.looming()[0];
    let text = warning(&looming, &player.shift).unwrap();
    assert!(looming.seconds >= 50 && text.starts_with("Too close in ") && text.contains(" and "));
    player.look();
    player.shift.craft.clear();
    assert!(warning(&looming, &player.shift).is_none());
}

#[test]
fn m_is_for_the_sound_but_also_a_letter() {
    let mut player = Player::new(SIZE);
    assert!(player.send(key(KEY_M)) == [Wish::Sound]);
    player.send(key(KEY_ENTER));
    assert!(player.send(key(KEY_M)).is_empty());
}

#[test]
fn from_the_tower_the_mouse_looks_around_and_orders_go_on() {
    let mut player = Player::new(SIZE);
    assert!(player.desk.world(&[]).is_none());
    player.send(key(KEY_V));
    player.desk.watch(&player.shift);
    player.look();
    assert!(player.desk.world(&[]).is_some());
    // A drag turns the view, gives no heading, and the wheel gives no height.
    let before = player.desk.tower.look;
    player.click([600, 500], true);
    player.move_to([700, 520]);
    assert!(player.click([700, 520], false).is_empty() && player.desk.tower.look != before && player.desk.drag.is_none());
    let field = player.desk.tower.look.field;
    assert!(player.send(Event::MouseWheel { x: 0.0, y: 1.0 }).is_empty() && player.desk.dialled.is_none() && player.desk.tower.look.field < field);
    // The panel and the keys work as ever.
    let at = player.button(Press::Choose(0));
    player.click(at, true);
    player.send(key(KEY_F));
    assert!(player.desk.tower.followed == Some(0));
    for _ in 0..100 {
        player.pass(0.05);
    }
    player.look();
    let [x, y] = player.desk.pixel_of(0).unwrap();
    assert!((x - 750.0).abs() < 5.0 && (y - 540.0).abs() < 5.0);
    assert!(player.write("L270") == [Wish::Say(0, Order::Heading { degrees: 270, turn: Turn::Left })]);
    assert!(player.send(key(KEY_I)) == [Wish::Say(0, Order::Approach)]);
    player.send(key(KEY_F));
    assert!(player.desk.tower.followed.is_none());
    player.send(key(KEY_V));
    player.look();
    assert!(player.desk.world(&[]).is_none() && player.desk.pixel_of(0).is_some());
}

#[test]
fn the_player_runs_the_tower_and_the_ground() {
    let mut player = player(SIZE, Shift::load(3, 1).unwrap());
    let is_out = |craft: &shift::Craft| craft.gate.is_some();
    while !player.shift.craft.iter().any(is_out) {
        player.shift.step();
    }
    let id = player.shift.craft.iter().find(|craft| is_out(craft)).unwrap().id;
    player.look();
    // Nobody else waits, so N finds it.
    player.send(key(KEY_N));
    assert!(player.desk.chosen == Some(id) && player.desk.pixel_of(id).is_none());
    player.look();
    let at = player.button(Press::Say(id, Order::Taxi));
    assert!(player.click(at, true) == [Wish::Say(id, Order::Taxi)]);
    assert!(player.send(key(KEY_T)).is_empty() && player.send(key(KEY_L)).is_empty() && player.send(key(KEY_H)).is_empty());
    player.shift.instruct(id, Order::Taxi);
    assert!(player.send(key(KEY_G)).is_empty());
    while !player.shift.find(id).unwrap().is_waiting() {
        player.shift.step();
    }
    assert!(player.send(key(KEY_U)) == [Wish::Say(id, Order::LineUp)]);
    player.shift.instruct(id, Order::LineUp);
    for _ in 0..60 * SECOND {
        player.shift.step();
    }
    player.look();
    assert!(player.shift.runway_uses().len() == 1 && ground::runway(&player.shift).ends_with(" lines up"));
    let at = player.button(Press::Say(id, Order::TakeOff));
    assert!(player.click(at, true) == [Wish::Say(id, Order::TakeOff)]);
}
