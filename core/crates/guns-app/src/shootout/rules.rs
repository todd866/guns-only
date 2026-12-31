//! Every number that decides a game in the hangar, in one table. A rule is one line of [`Rule::ALL`]: how much, in what unit,
//! and what it is for. The game asks the table and keeps no copy; `every_rule_holds` in tests/shootout.rs takes each line in
//! turn and makes the game show that it is so. All of it is invented for play: nothing here is how anything real is used.

use guns_core::units::deg;

/// The guns there are. Everybody begins with the first, and the other two lie about the hangar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gun {
    #[default]
    Stock,
    /// Slow and heavy.
    Hammer,
    /// Quick and light.
    Dart,
}

impl Gun {
    pub const ALL: [Gun; 3] = [Gun::Stock, Gun::Hammer, Gun::Dart];
    /// What it is called on the picture.
    pub fn name(self) -> &'static str {
        match self {
            Gun::Stock => "GUN",
            Gun::Hammer => "HAMMER",
            Gun::Dart => "DART",
        }
    }
}

/// What a number says about a gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfGun {
    /// Shots in it before it must be filled again.
    Shots,
    /// Seconds from one shot to the next.
    Every,
    /// Seconds to fill it.
    Load,
    /// How much one shot takes off the body.
    Hurts,
    /// How far off a shot may go, standing still: a cone that wide across.
    Spread,
    /// The same at a run.
    Moving,
    /// How far each shot throws the aim up.
    Kick,
}

impl OfGun {
    pub const ALL: [OfGun; 7] = [OfGun::Shots, OfGun::Every, OfGun::Load, OfGun::Hurts, OfGun::Spread, OfGun::Moving, OfGun::Kick];
    fn name(self) -> &'static str {
        match self {
            OfGun::Shots => "shots",
            OfGun::Every => "every",
            OfGun::Load => "fill",
            OfGun::Hurts => "hurts",
            OfGun::Spread => "still",
            OfGun::Moving => "moving",
            OfGun::Kick => "kick",
        }
    }
}

/// How good the computer is when it fills a seat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grade {
    #[default]
    Rookie,
    Hand,
    Ace,
}

impl Grade {
    pub const ALL: [Grade; 3] = [Grade::Rookie, Grade::Hand, Grade::Ace];
    /// What it is called on the picture.
    pub fn name(self) -> &'static str {
        match self {
            Grade::Rookie => "NEW",
            Grade::Hand => "FAIR",
            Grade::Ace => "SHARP",
        }
    }
    fn table(self) -> &'static str {
        match self {
            Grade::Rookie => "new",
            Grade::Hand => "fair",
            Grade::Ace => "sharp",
        }
    }
}

/// What a number says about the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfBot {
    /// Seconds after somebody comes into view before it turns towards them.
    SeesIn,
    /// How far off its aim is when it first turns: a cone that wide across.
    OffBy,
    /// Seconds for that to shrink to a third.
    Settles,
    /// How far its aim wanders while it fires: either side of the mark.
    Waves,
}

impl OfBot {
    pub const ALL: [OfBot; 4] = [OfBot::SeesIn, OfBot::OffBy, OfBot::Settles, OfBot::Waves];
    fn name(self) -> &'static str {
        match self {
            OfBot::SeesIn => "sees in",
            OfBot::OffBy => "off by",
            OfBot::Settles => "settles",
            OfBot::Waves => "waves",
        }
    }
}

/// Seconds for the aim to settle after the kick of a shot: too small to be a rule anybody feels a number for.
pub const SETTLES: f64 = 0.25;

/// One rule of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// The first with this many falls of somebody else has won.
    FirstTo,
    /// Minutes at the most; then whoever has the most has won.
    Minutes,
    /// Seconds before anybody may move.
    Countdown,
    /// Seconds the board at the end waits before Again takes a press, so that the last shot does not skip it.
    AgainAfter,
    /// Metres a second at the whole of the stick.
    Run,
    /// The highest step that is climbed without jumping, metres.
    Step,
    /// Radians a second that the stick turns, at the whole of it.
    Look,
    /// The same, up and down.
    LookUp,
    /// Degrees the aim may go up or down from level.
    Pitch,
    /// What a body takes before it falls.
    Health,
    /// Seconds that somebody lies where they fell.
    Down,
    /// Seconds after coming back that nothing hurts.
    Safe,
    /// Metres within which, in plain sight of somebody, is no place to come back.
    ClearOf,
    /// How much slower the stick turns near somebody, as a share.
    HelpSlow,
    /// Degrees from the middle of the picture within which somebody counts as near.
    HelpCone,
    /// Radians a second that the aim is drawn towards somebody near the middle.
    HelpPull,
    /// Degrees from the middle within which it is drawn.
    HelpPullCone,
    /// The same four for the television remote, which has one thumb and no stick to aim with.
    RemoteSlow,
    RemoteCone,
    RemotePull,
    RemotePullCone,
    /// Seconds before a thing lying in the hangar comes back.
    Back,
    /// What the vest adds, on top of health.
    Vest,
    /// How much more a shot off the head takes, for each of the body.
    Head,
    /// Metres that a shot reaches.
    Reach,
    Gun(Gun, OfGun),
    Bot(Grade, OfBot),
}

impl Rule {
    /// The table, in the order it is read out.
    pub const ALL: [Rule; 25 + 21 + 12] = [
        Rule::FirstTo,
        Rule::Minutes,
        Rule::Countdown,
        Rule::AgainAfter,
        Rule::Run,
        Rule::Step,
        Rule::Look,
        Rule::LookUp,
        Rule::Pitch,
        Rule::Health,
        Rule::Down,
        Rule::Safe,
        Rule::ClearOf,
        Rule::HelpSlow,
        Rule::HelpCone,
        Rule::HelpPull,
        Rule::HelpPullCone,
        Rule::RemoteSlow,
        Rule::RemoteCone,
        Rule::RemotePull,
        Rule::RemotePullCone,
        Rule::Back,
        Rule::Vest,
        Rule::Head,
        Rule::Reach,
        Rule::Gun(Gun::Stock, OfGun::Shots),
        Rule::Gun(Gun::Stock, OfGun::Every),
        Rule::Gun(Gun::Stock, OfGun::Load),
        Rule::Gun(Gun::Stock, OfGun::Hurts),
        Rule::Gun(Gun::Stock, OfGun::Spread),
        Rule::Gun(Gun::Stock, OfGun::Moving),
        Rule::Gun(Gun::Stock, OfGun::Kick),
        Rule::Gun(Gun::Hammer, OfGun::Shots),
        Rule::Gun(Gun::Hammer, OfGun::Every),
        Rule::Gun(Gun::Hammer, OfGun::Load),
        Rule::Gun(Gun::Hammer, OfGun::Hurts),
        Rule::Gun(Gun::Hammer, OfGun::Spread),
        Rule::Gun(Gun::Hammer, OfGun::Moving),
        Rule::Gun(Gun::Hammer, OfGun::Kick),
        Rule::Gun(Gun::Dart, OfGun::Shots),
        Rule::Gun(Gun::Dart, OfGun::Every),
        Rule::Gun(Gun::Dart, OfGun::Load),
        Rule::Gun(Gun::Dart, OfGun::Hurts),
        Rule::Gun(Gun::Dart, OfGun::Spread),
        Rule::Gun(Gun::Dart, OfGun::Moving),
        Rule::Gun(Gun::Dart, OfGun::Kick),
        Rule::Bot(Grade::Rookie, OfBot::SeesIn),
        Rule::Bot(Grade::Rookie, OfBot::OffBy),
        Rule::Bot(Grade::Rookie, OfBot::Settles),
        Rule::Bot(Grade::Rookie, OfBot::Waves),
        Rule::Bot(Grade::Hand, OfBot::SeesIn),
        Rule::Bot(Grade::Hand, OfBot::OffBy),
        Rule::Bot(Grade::Hand, OfBot::Settles),
        Rule::Bot(Grade::Hand, OfBot::Waves),
        Rule::Bot(Grade::Ace, OfBot::SeesIn),
        Rule::Bot(Grade::Ace, OfBot::OffBy),
        Rule::Bot(Grade::Ace, OfBot::Settles),
        Rule::Bot(Grade::Ace, OfBot::Waves),
    ];

    /// How much, in [`Rule::unit`].
    pub fn value(self) -> f64 {
        match self {
            Rule::FirstTo => 10.0,
            Rule::Minutes => 5.0,
            Rule::Countdown => 3.0,
            Rule::AgainAfter => 1.5,
            Rule::Run => 5.2,
            Rule::Step => 0.5,
            Rule::Look => 4.0,
            Rule::LookUp => 2.4,
            Rule::Pitch => 70.0,
            Rule::Health => 100.0,
            Rule::Down => 2.0,
            Rule::Safe => 1.5,
            Rule::ClearOf => 6.0,
            Rule::HelpSlow => 0.55,
            Rule::HelpCone => 6.0,
            Rule::HelpPull => 1.4,
            Rule::HelpPullCone => 2.5,
            Rule::RemoteSlow => 0.8,
            Rule::RemoteCone => 14.0,
            Rule::RemotePull => 5.0,
            Rule::RemotePullCone => 8.0,
            Rule::Back => 20.0,
            Rule::Vest => 50.0,
            Rule::Head => 2.0,
            Rule::Reach => 60.0,
            Rule::Gun(gun, of) => match (gun, of) {
                (Gun::Stock, OfGun::Shots) => 18.0,
                (Gun::Stock, OfGun::Every) => 0.17,
                (Gun::Stock, OfGun::Load) => 1.5,
                (Gun::Stock, OfGun::Hurts) => 20.0,
                (Gun::Stock, OfGun::Spread) => 1.0,
                (Gun::Stock, OfGun::Moving) => 2.4,
                (Gun::Stock, OfGun::Kick) => 0.3,
                (Gun::Hammer, OfGun::Shots) => 6.0,
                (Gun::Hammer, OfGun::Every) => 0.36,
                (Gun::Hammer, OfGun::Load) => 2.4,
                (Gun::Hammer, OfGun::Hurts) => 34.0,
                (Gun::Hammer, OfGun::Spread) => 0.8,
                (Gun::Hammer, OfGun::Moving) => 3.6,
                (Gun::Hammer, OfGun::Kick) => 1.1,
                (Gun::Dart, OfGun::Shots) => 30.0,
                (Gun::Dart, OfGun::Every) => 0.085,
                (Gun::Dart, OfGun::Load) => 1.1,
                (Gun::Dart, OfGun::Hurts) => 10.0,
                (Gun::Dart, OfGun::Spread) => 1.8,
                (Gun::Dart, OfGun::Moving) => 3.2,
                (Gun::Dart, OfGun::Kick) => 0.15,
            },
            Rule::Bot(grade, of) => match (grade, of) {
                (Grade::Rookie, OfBot::SeesIn) => 0.65,
                (Grade::Rookie, OfBot::OffBy) => 8.0,
                (Grade::Rookie, OfBot::Settles) => 1.9,
                (Grade::Rookie, OfBot::Waves) => 2.2,
                (Grade::Hand, OfBot::SeesIn) => 0.4,
                (Grade::Hand, OfBot::OffBy) => 4.5,
                (Grade::Hand, OfBot::Settles) => 1.1,
                (Grade::Hand, OfBot::Waves) => 1.4,
                (Grade::Ace, OfBot::SeesIn) => 0.25,
                (Grade::Ace, OfBot::OffBy) => 2.5,
                (Grade::Ace, OfBot::Settles) => 0.6,
                (Grade::Ace, OfBot::Waves) => 0.8,
            },
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Rule::FirstTo => "falls",
            Rule::Minutes => "minutes",
            Rule::Countdown | Rule::AgainAfter | Rule::Down | Rule::Safe | Rule::Back | Rule::Gun(_, OfGun::Every | OfGun::Load) | Rule::Bot(_, OfBot::SeesIn | OfBot::Settles) => "seconds",
            Rule::Run | Rule::Step | Rule::ClearOf | Rule::Reach => "metres",
            Rule::Look | Rule::LookUp | Rule::HelpPull | Rule::RemotePull => "radians",
            Rule::Pitch | Rule::HelpCone | Rule::HelpPullCone | Rule::RemoteCone | Rule::RemotePullCone | Rule::Gun(_, OfGun::Spread | OfGun::Moving | OfGun::Kick) | Rule::Bot(_, OfBot::OffBy | OfBot::Waves) => "degrees",
            Rule::HelpSlow | Rule::RemoteSlow => "share",
            Rule::Health | Rule::Vest | Rule::Gun(_, OfGun::Hurts) => "health",
            Rule::Head => "times",
            Rule::Gun(_, OfGun::Shots) => "shots",
        }
    }

    /// Degrees, as radians.
    pub fn radians(self) -> f64 {
        assert_eq!(self.unit(), "degrees", "{self:?}");
        deg(self.value())
    }

    /// Every line of the table about one gun.
    pub const fn gun(gun: Gun) -> [Rule; 7] {
        [Rule::Gun(gun, OfGun::Shots), Rule::Gun(gun, OfGun::Every), Rule::Gun(gun, OfGun::Load), Rule::Gun(gun, OfGun::Hurts), Rule::Gun(gun, OfGun::Spread), Rule::Gun(gun, OfGun::Moving), Rule::Gun(gun, OfGun::Kick)]
    }

    /// Every line of the table about one grade of the computer.
    pub const fn bot(grade: Grade) -> [Rule; 4] {
        [Rule::Bot(grade, OfBot::SeesIn), Rule::Bot(grade, OfBot::OffBy), Rule::Bot(grade, OfBot::Settles), Rule::Bot(grade, OfBot::Waves)]
    }

    /// The table as it is read out: a line for each.
    pub fn lines() -> Vec<String> {
        Rule::ALL.iter().map(|r| format!("{:<14}{:>7} {}", r.name(), r.value(), r.unit())).collect()
    }

    /// What a line is about.
    pub fn name(self) -> String {
        match self {
            Rule::Gun(gun, of) => format!("{}: {}", gun.name().to_lowercase(), of.name()),
            Rule::Bot(grade, of) => format!("{}: {}", grade.table(), of.name()),
            Rule::FirstTo => "first to".into(),
            Rule::Minutes => "longest".into(),
            Rule::Countdown => "count-in".into(),
            Rule::AgainAfter => "again after".into(),
            Rule::Run => "run".into(),
            Rule::Step => "step".into(),
            Rule::Look => "turn".into(),
            Rule::LookUp => "look up".into(),
            Rule::Pitch => "pitch".into(),
            Rule::Health => "health".into(),
            Rule::Down => "down".into(),
            Rule::Safe => "safe".into(),
            Rule::ClearOf => "clear of".into(),
            Rule::HelpSlow => "help slows".into(),
            Rule::HelpCone => "help cone".into(),
            Rule::HelpPull => "help pulls".into(),
            Rule::HelpPullCone => "pull cone".into(),
            Rule::RemoteSlow => "remote slows".into(),
            Rule::RemoteCone => "remote cone".into(),
            Rule::RemotePull => "remote pulls".into(),
            Rule::RemotePullCone => "remote pull cone".into(),
            Rule::Back => "back after".into(),
            Rule::Vest => "vest".into(),
            Rule::Head => "head counts".into(),
            Rule::Reach => "reach".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_whole() {
        assert_eq!(Rule::ALL.len(), 58);
        for (k, rule) in Rule::ALL.iter().enumerate() {
            assert!(rule.value() > 0.0 && !Rule::ALL[..k].contains(rule), "{rule:?}");
        }
        for gun in Gun::ALL {
            assert!(Rule::gun(gun).iter().all(|r| Rule::ALL.contains(r)));
        }
        for grade in Grade::ALL {
            assert!(Rule::bot(grade).iter().all(|r| Rule::ALL.contains(r)));
        }
    }

    #[test]
    fn it_reads_out() {
        let lines = Rule::lines();
        assert_eq!(lines[0], "first to           10 falls");
        assert!(lines.iter().all(|l| l.len() < 40), "{lines:#?}");
        assert_eq!(Rule::Pitch.radians().to_degrees(), 70.0);
    }
}
