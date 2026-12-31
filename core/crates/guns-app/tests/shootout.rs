//! The game on foot in the hangar, from the menu to the end of a match: two, three and four people on pads whose triggers are only
//! on and off, the last on the television remote, and the computer in the places nobody has taken.

use guns_app::shootout::arena::Arena;
use guns_app::shootout::guest::Guest;
use guns_app::shootout::rules::Grade;
use guns_app::{App, Go, Page, Plain};
use guns_core::{Device, DeviceInput, Held};

/// Every place a computer walks to can be reached from every other.
#[test]
fn there_is_a_way_from_everywhere_to_everywhere() {
    let a = Arena::new();
    let n = a.marks.len();
    let none: Vec<_> = (0..n).flat_map(|x| (0..n).map(move |y| (x, y))).filter(|(x, y)| x != y && a.way(*x, *y).is_empty()).collect();
    assert!(none.is_empty(), "{} pairs with no way between them, {:?} first", none.len(), none[0]);
}

/// A whole match by so many people: the scores at the end, how far each of them walked, and how long it took.
fn match_of(people: usize, seed: u64) -> ([u32; 4], [f64; 4], f64) {
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    app.set_shape((1920, 1080));
    app.advance(0.0, &DeviceInput::default());
    app.fly_to(Go::Hangar, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
    let device = |k: usize| if k + 1 == people { Device::Remote } else { Device::Pad };
    let mut guests: Vec<Guest> = (0..people).map(|k| Guest::new(device(k), Grade::Ace, seed + k as u64)).collect();
    let (mut far, mut was) = ([0.0; 4], None::<[guns_core::V3; 4]>);
    for i in 1..60 * 60 * 6 {
        let time = f64::from(i) / 60.0;
        let sat = time < 0.2;
        let held: Vec<Held> = guests
            .iter_mut()
            .enumerate()
            .map(|(k, g)| {
                let id = k as u32 + 1;
                match (app.place_of(id), app.shootout()) {
                    (Some(seat), Some(game)) if !sat || k == 0 => g.held(id, seat, game, true, k > 0 && sat),
                    _ => Guest::joins(g.device, id),
                }
            })
            .collect();
        app.advance_all(time, &held);
        let game = app.shootout().expect("the match goes on");
        let feet = std::array::from_fn(|k| game.fighters[k].feet);
        if let Some(was) = was {
            (0..4).for_each(|k| far[k] += (feet[k] - was[k]).length().min(0.5));
        }
        was = Some(feet);
        if game.is_over() {
            return (std::array::from_fn(|k| game.scores()[k]), far, time);
        }
    }
    panic!("a match of {people} never ended");
}

#[test]
fn a_match_runs_to_its_end_and_the_same_hands_give_the_same_match() {
    for people in 1..=4 {
        let one = match_of(people, 11);
        println!("{people} people: {:?}, walked {:.0?} m, in {:.0} s", one.0, one.1, one.2);
        assert!(one.1.iter().all(|m| *m > 40.0), "somebody stood still: {:?}", one.1);
        assert!(one.0.iter().any(|s| *s >= 10) || one.2 > 290.0, "it ended early: {one:?}");
        assert_eq!(one, match_of(people, 11), "the same hands, another match");
    }
}

/// On the television's menu it is a line of its own, and the way out of it is the menu's.
#[test]
fn it_starts_and_is_left_by_the_menu() {
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &pad);
    app.fly_to(Go::Hangar, &pad);
    app.advance(0.1, &pad);
    assert!(app.in_hall());
    app.fly_to(Go::About, &pad);
    app.advance(0.2, &pad);
    assert!(!app.in_hall() && app.page() == Page::Flying);
}

/// For timing a machine: so many pictures with nobody there, and it plays.
#[test]
fn it_plays_by_itself_in_as_many_pictures_as_it_is_told() {
    for pictures in 1..=4 {
        let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
        app.time_shootout(pictures);
        for i in 0..60 * 40 {
            app.advance(f64::from(i) / 60.0, &DeviceInput::default());
        }
        let game = app.shootout().expect("it goes on");
        assert_eq!(game.panes().len(), pictures);
        assert!(app.page() == Page::Flying && game.scores().iter().sum::<u32>() > 0, "{pictures}: {:?}", game.scores());
    }
}
