//! Two people who hold a conversation with their hands, by script: clear ones, one in a hurry, one who misreads, one who
//! asks again, and one who is asleep.

use guns_app::nordo::guest::{Guest, Manner};
use guns_app::nordo::hand::Keys;
use guns_app::nordo::signs::Sign;
use guns_app::nordo::talk::{Line, ORDER, Said, Talk, Turn};

fn talked(one: Manner, two: Manner, wants: Said, most: f64) -> Talk {
    let mut talk = Talk::new(3);
    let mut pair = [Guest::new(0, one, &[wants, Said::Number(6, 3)]), Guest::new(1, two, &[Said::Number(2, 4), Said::Sign(Sign::Gear)])];
    while talk.turn != Turn::Over && talk.time < most {
        let keys = [pair[0].keys(&talk), pair[1].keys(&talk)];
        talk.step(&keys);
    }
    talk
}

const GEAR: Said = Said::Sign(Sign::Gear);
const NOW: Said = Said::Sign(Sign::LandNow);

fn pairs(talk: &Talk) -> Vec<(Said, Said)> {
    talk.lines.iter().map(|l: &Line| (l.said, l.took)).collect()
}

#[test]
fn two_who_are_clear_understand_each_other() {
    for wants in [GEAR, NOW] {
        let talk = talked(Manner::Clear, Manner::Clear, wants, 120.0);
        assert_eq!(pairs(&talk), [wants, Said::Number(6, 3), Said::Number(2, 4), GEAR].map(|s| (s, s)));
        assert_eq!(talk.lines.len(), ORDER.len());
        assert!((35.0..100.0).contains(&talk.time), "{}", talk.time);
    }
}

/// He wants the wheels down and is in a hurry. His fist says something else, and it is read rightly.
#[test]
fn a_fist_in_a_hurry_says_land_now() {
    let talk = talked(Manner::Hurried, Manner::Clear, GEAR, 120.0);
    assert_eq!(pairs(&talk)[0], (NOW, NOW));
}

#[test]
fn six_thousand_three_hundred_is_taken_as_three_thousand_six_hundred() {
    let talk = talked(Manner::Clear, Manner::Slips, GEAR, 120.0);
    assert_eq!(pairs(&talk)[..2], [(GEAR, NOW), (Said::Number(6, 3), Said::Number(3, 6))]);
    assert_eq!(talk.lines.iter().filter(|l| l.is_right()).count(), 2);
}

#[test]
fn somebody_who_is_not_sure_is_shown_it_again() {
    let talk = talked(Manner::Clear, Manner::Unsure, GEAR, 160.0);
    assert!(talk.lines.iter().all(Line::is_right) && talk.lines[..2].iter().all(|l| l.again == 1));
}

#[test]
fn nobody_says_anything_for_somebody_who_is_asleep() {
    let talk = talked(Manner::Asleep, Manner::Clear, GEAR, 60.0);
    assert!(talk.lines.is_empty() && talk.turn == Turn::Signs(None) && talk.idle > 50.0);
}

/// Every hand is seen again as it was, and then what it was taken for.
#[test]
fn it_is_all_gone_through_again() {
    let mut talk = Talk::new(3);
    let mut pair = [Guest::new(0, Manner::Clear, &[GEAR, Said::Number(6, 3)]), Guest::new(1, Manner::Slips, &[Said::Number(2, 4), GEAR])];
    let (mut first, mut second) = (Vec::new(), Vec::new());
    while talk.turn != Turn::Over && talk.time < 120.0 {
        let keys = [pair[0].keys(&talk), pair[1].keys(&talk)];
        talk.step(&keys);
        let who = talk.looked_at();
        let list = match talk.turn {
            Turn::Signs(_) => &mut first,
            Turn::ReadBack(..) => &mut second,
            _ => continue,
        };
        let pose = talk.hand(who).pose([1.2, 0.0]);
        if pose.hand.is_some() && list.last() != Some(&pose) {
            list.push(pose);
        }
    }
    // Tapping at an ear goes by its own time; nobody did that here.
    assert!(first.len() > 400 && first.len().abs_diff(second.len()) < 40, "{} {}", first.len(), second.len());
}

/// Buttons pressed out of turn do nothing, and all of them at once break nothing.
#[test]
fn hands_that_press_everything_come_to_no_harm() {
    let mut talk = Talk::new(1);
    let all = Keys { finger: true, side: true, thumb: true, flat: true, ear: true, drink: true, push: true, nod: true, again: true };
    for i in 0..120 * 90 {
        let on = (i / 9) % 2 == 0;
        talk.step(&[if on { all } else { Keys::default() }; 2]);
    }
    assert!(talk.lines.iter().all(|l| !matches!(l.said, Said::Number(a, b) if a > 9 || b > 9)));
}
