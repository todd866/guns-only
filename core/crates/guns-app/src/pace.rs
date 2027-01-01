//! Keeps the frame rate up by drawing the scene smaller when the graphics card falls behind. The
//! instruments are always drawn at full size. With a known display rate, a sustained recovery earns
//! one upward trial per size. A failed trial cannot repeat. On an unknown display the only exception is
//! when no smaller size made any difference. Then it is the display that shows few pictures, or something
//! other than the card that is slow, and the full size comes back for good.

/// Shares of the first size to try, in turn.
const STEPS: [f32; 5] = [1.0, 0.85, 0.72, 0.6, 0.5];
// At 4K, two TV cameras can exhaust the 20 ms budget even at 85%.
// Keep the same models, MSAA and native instruments. Only size the 3D targets.
const TV_SHARED: [f32; 5] = [0.80, 0.75, 0.70, 0.60, 0.50];
/// Pictures a second to aim for. Nobody asks for more, and a display that shows fewer finds itself in the
/// exception above.
const ENOUGH: f64 = 60.0;
/// Seconds in a row that have to be bad. Loading and other apps cause single ones, and one bad second can
/// fall across two that are counted.
const PATIENCE: u32 = 3;
/// Pictures in a row that each take longer than a quarter of a second. One is a hidden page or a file being read;
/// this many are a scene far too large for what draws it.
const CRAWL: u8 = 8;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    step: usize,
    tv_shared: bool,
    // A starting estimate for one camera is not a measured limit for two.
    provisional: bool,
    drive_seen: bool,
    // A hot shared display that missed at 70% must cool before trying it again.
    hot_limit: bool,
    rally: bool,
    hot: bool,
    // Zero until a native display reports its refresh period.
    refresh: u32,
    good: u32,
    near: u8,
    tried: u8,
    // A higher split resolution can miss in bursts several seconds apart.
    trial_left: u8,
    trial_slow: bool,
    /// Pictures a second just before the first step down.
    at_first: f64,
    settled: bool,
    seconds: f64,
    pictures: u32,
    bad: u32,
    crawl: u8,
}

impl Pace {
    /// For several pictures on one display, which cost more than one: as small as the one had to be already, and smaller if it
    /// must. It is counted apart, so that somebody who flies alone afterwards has his own size back.
    pub fn for_more(&self) -> Pace {
        let step = if self.provisional { 0 } else { self.step };
        Pace { refresh: self.refresh, step, hot: self.hot, ..Pace::default() }
    }

    // At 4K the opening drive misses refreshes on each of the first three
    // rungs. Start at the first sustainable size, then measure as usual.
    pub(crate) fn start_drive(&mut self, tv: bool, size: (u32, u32)) {
        if tv && self.refresh >= 48 && u64::from(size.0) * u64::from(size.1) >= 3840 * 2160
            && !self.tv_shared && !self.drive_seen {
            self.drive_seen = true;
            if self.step != 0 { return; }
            self.pause();
            self.step = 3;
            self.provisional = true;
        }
    }

    /// A separate ladder avoids expensive full-size probes during a shared race.
    pub(crate) fn shared_display(&mut self, tv: bool, size: (u32, u32), rally: bool) {
        let high = tv && u64::from(size.0) * u64::from(size.1) >= 3840 * 2160;
        if high != self.tv_shared {
            let limit = self.share();
            let step = if high { TV_SHARED.iter().position(|&s| s <= limit).unwrap_or(TV_SHARED.len()-1) } else { 0 };
            *self = Self { refresh: self.refresh, tv_shared: high, hot: self.hot, step, ..Self::default() };
        }
        self.rally = rally;
        self.enforce_floor();
    }

    // Joining in free drive can precede a stage by just a few frames.
    // Allocate both views at the stage size once. Free drive can still
    // climb back to 80% when the two cameras have proved sustainable.
    pub(crate) fn driver_joined(&mut self) {
        if self.tv_shared && self.refresh != 0 && self.step < self.stage_step() {
            self.step = self.stage_step();
            self.pause();
        }
    }

    // At 4K/50 Hz the two rally views missed refreshes at 75% both
    // at launch and on the upward trial. Keep 70% through the stage.
    fn stage_step(&self) -> usize {
        if self.refresh >= 50 { 2 } else { 1 }
    }

    fn floor(&self) -> usize {
        // Keep 70% where it works. After sustained misses there, the forest
        // and pass held 60%. Still allow a recovery from 50% while hot.
        if self.hot_limit { return 3; }
        if self.tv_shared && (self.rally || self.hot) { self.stage_step() } else { 0 }
    }

    pub(crate) fn thermal_pressure(&mut self, hot: bool) {
        if self.hot == hot { return; }
        self.hot = hot;
        if !hot { self.hot_limit = false; }
        self.enforce_floor();
    }

    fn enforce_floor(&mut self) {
        let floor = self.floor();
        if self.step < floor {
            // A forced drop can cross two rungs. Reopen each one we
            // actually held, without retrying a higher size that failed.
            for rung in self.step + 1..=floor { self.tried &= !(1 << rung); }
            self.step = floor;
            self.pause();
        }
    }

    /// Use the hardware period, never the interval between callbacks (which includes dropped frames).
    pub fn display_period(&mut self, period: f64) {
        let refresh = if (1.0 / 240.0..=1.0 / 23.0).contains(&period) {
            (1.0 / period).round().min(ENOUGH) as u32
        } else {
            ENOUGH as u32
        };
        if self.refresh != refresh {
            *self = Self { refresh, tv_shared: self.tv_shared, rally: self.rally, hot: self.hot, ..Self::default() };
            self.step = self.floor();
        }
    }

    pub(crate) fn target(&self) -> u32 {
        self.refresh
    }

    /// The share to draw at.
    pub fn share(&self) -> f32 {
        if self.tv_shared { TV_SHARED[self.step] } else { STEPS[self.step] }
    }

    /// Time spent reading says nothing about the cost of a frame. Keep the chosen scale.
    pub fn pause(&mut self) {
        self.good = 0;
        self.near = 0;
        (self.seconds, self.pictures, self.bad) = (0.0, 0, 0);
        (self.trial_left, self.trial_slow) = (0, false);
        self.crawl = 0;
    }

    /// Count one picture, `gap` seconds after the last. Returns the share to draw at from now on, when
    /// that has changed.
    pub fn count(&mut self, gap: f64) -> Option<f32> {
        if self.settled {
            return None;
        }
        if !gap.is_finite() || gap <= 0.0 || gap > 0.25 {
            // The page was hidden or the machine was busy with something else, unless it goes on like this.
            let crawl = if (0.25..5.0).contains(&gap) { self.crawl + 1 } else { 0 };
            self.pause();
            if crawl == CRAWL { return self.smaller(1.0 / gap); }
            self.crawl = crawl;
            return None;
        }
        self.crawl = 0;
        self.seconds += gap;
        self.pictures += 1;
        if self.seconds < 1.0 {
            return None;
        }
        let rate = self.pictures as f64 / self.seconds;
        (self.seconds, self.pictures) = (0.0, 0);
        let target = if self.refresh == 0 { ENOUGH } else { f64::from(self.refresh) };
        self.bad = if rate < (if self.tv_shared { 0.97 } else { 0.92 }) * target { self.bad + 1 } else { 0 };
        // During the first ten measured seconds at a higher 4K split size,
        // two slow windows reject the trial even if a few clean ones separate
        // them. Do not count a single resize hitch as sustained pressure.
        let failed_trial = self.trial_left > 0 && self.trial_slow && self.bad != 0;
        if self.trial_left > 0 {
            self.trial_left -= 1;
            self.trial_slow |= self.bad != 0;
        }
        // A clean second proves this size works, not that a larger one failed.
        if self.bad != 0 { self.provisional = false; }
        // Once a difficult section has passed, recover detail one step
        // at a time. Do not keep oscillating on a marginal GPU.
        // One missed refresh every few seconds should not strand the scene
        // at menu quality. Allow three such seconds per fifteen, never a
        // sustained shortfall. A failed upward trial still cannot repeat.
        let clean = rate >= 0.99 * target;
        let near = target >= 48. && rate >= target - 1.05 && self.near < 3;
        if self.refresh != 0 && self.step > self.floor() && (clean || near) && self.tried & (1 << self.step) == 0 {
            self.near += u8::from(!clean);
            self.good += 1;
            if self.good == 15 {
                self.good = 0;
                self.near = 0;
                self.tried |= 1 << self.step;
                self.step -= 1;
                if self.tv_shared && self.refresh >= 48 && self.share() >= 0.70 {
                    self.trial_left = 10;
                    self.trial_slow = false;
                }
                return Some(self.share());
            }
        } else {
            self.good = 0;
            self.near = 0;
        }
        if !failed_trial && self.bad < (if self.tv_shared { 2 } else { PATIENCE }) {
            return None;
        }
        self.smaller(rate)
    }

    /// One size down, at `rate` pictures a second.
    fn smaller(&mut self, rate: f64) -> Option<f32> {
        self.bad = 0;
        if self.step == 0 {
            self.at_first = rate;
        }
        if self.step + 1 == STEPS.len() {
            // A CPU-bound stretch can make every size equally slow. On a
            // known display keep sampling so the next stretch can recover.
            if self.refresh != 0 { return None; }
            self.settled = true;
            if rate >= 1.1 * self.at_first { return None; }
            self.step = self.floor();
            return Some(self.share());
        }
        if self.tv_shared && self.hot && self.refresh >= 50 && self.step == 2 {
            self.hot_limit = true;
        }
        self.trial_left = 0;
        self.step += 1;
        Some(self.share())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every share asked for while a display that shows `rate` pictures a second is drawn on by a card that
    /// takes `cost` seconds at full size, and in proportion to the number of pixels otherwise.
    fn shares(rate: f64, cost: f64) -> Vec<f32> {
        let mut pace = Pace::default();
        let (mut share, mut out, mut owed) = (1.0, Vec::new(), 0.0);
        for _ in 0..3_000 {
            // A picture that is late waits for the display's next turn.
            owed += cost * (share * share) as f64 * rate;
            let turns = (owed - 1e-9).ceil().max(1.0);
            owed = (owed - turns).max(0.0);
            if let Some(s) = pace.count(turns / rate) {
                share = s;
                out.push(s);
            }
        }
        out
    }

    #[test]
    fn split_tv_stays_within_budget_after_a_clean_section() {
        let mut solo = Pace::default();
        solo.display_period(0.020);
        let mut pair = solo.for_more();
        let uhd = (3840,2160);
        pair.shared_display(false,uhd,false);
        assert_eq!(pair.share(),1.);
        pair.shared_display(true,(1920,1080),false);
        assert_eq!(pair.share(),1.);
        pair.shared_display(true,uhd,false);
        for _ in 0..2000 {
            pair.shared_display(true,uhd,false);
            assert_eq!(pair.count(0.020),None);
        }
        assert_eq!(pair.share(),0.80);
        let scales = (0..50).filter_map(|_| pair.count(0.040)).collect::<Vec<_>>();
        assert_eq!(scales, [0.75]);
        assert_eq!(pair.share(),0.75);
        for _ in 0..1500 { pair.count(0.020); }
        assert_eq!(pair.share(),0.80);
        pair.display_period(1./60.);
        assert_eq!(pair.share(),0.80);
        pair.shared_display(true,(1920,1080),false);
        assert_eq!(pair.share(),1.);
        assert_eq!(solo.share(),1.);
    }

    #[test]
    fn opening_drive_passes_on_only_a_measured_limit() {
        let uhd = (3840,2160);
        let mut solo = Pace::default();
        for (tv,size,period) in [(false,uhd,0.020),(true,(1920,1080),0.020),(true,uhd,1./30.)] {
            solo.display_period(period);
            solo.start_drive(tv,size);
            assert_eq!(solo.share(),1.);
        }
        solo.display_period(0.020);
        solo.start_drive(true,uhd);
        assert_eq!(solo.share(),0.60);
        for _ in 0..3 { solo.count(0.020); }
        solo.pause();
        let join = |pace: Pace| {
            let mut pair = pace.for_more();
            pair.shared_display(true,uhd,false);
            pair.driver_joined();
            pair.share()
        };
        assert_eq!(join(solo),0.70);
        for _ in 0..50 { solo.count(0.020); }
        assert_eq!(join(solo),0.70);
        let mut busy = solo;
        for _ in 0..25 { busy.count(0.040); }
        assert_eq!(join(busy),0.60);
        for _ in 0..50 { busy.count(0.040); }
        assert_eq!(join(busy),0.50);
        for expected in [0.72,0.85,1.] {
            let changes = (0..750).filter_map(|_| solo.count(0.020)).collect::<Vec<_>>();
            assert_eq!(changes,[expected]);
        }
    }

    #[test]
    fn late_drive_start_does_not_reapply_after_recovery() {
        let mut solo = Pace::default();
        solo.display_period(0.020);
        for _ in 0..3 { solo.count(0.040); }
        for expected in [0.60,0.72,0.85,1.] {
            for _ in 0..750 {
                solo.start_drive(true,(3840,2160));
                assert_eq!(solo.share(),expected);
                solo.count(0.020);
            }
        }
        let mut measured = Pace { step: 2, refresh: 50, ..Pace::default() };
        measured.start_drive(true,(3840,2160));
        assert_eq!(measured.share(),0.72);
    }

    // Reconstruct the missed refresh counts in each one-second TV sample.
    // The cache records aggregates, not the order of individual frame gaps.
    fn split_second(p: &mut Pace, missed: u32) -> Option<f32> {
        let hz = p.target();
        let gap = 1. / f64::from(hz);
        let mut change = None;
        for i in 0..hz-missed {
            let next = p.count(if i < missed { 2.*gap } else { gap });
            if let Some(share) = next { assert!(change.replace(share).is_none()); }
        }
        change
    }

    #[test]
    fn split_city_rejects_separated_bursts_only_after_raising_detail() {
        let mut p = Pace { step:3, refresh:50, tv_shared:true, ..Pace::default() };
        // Join hitch, another slow second, then fifteen clean seconds at 60%.
        for i in 1..=27 {
            let change = split_second(&mut p, if i == 1 || i == 12 {2} else {0});
            assert_eq!(change, (i == 27).then_some(0.70));
        }
        // At 70% the mean fell to 46, then 42, with three clean seconds between.
        for missed in [4,0,0,0] { assert_eq!(split_second(&mut p,missed),None); }
        assert_eq!(split_second(&mut p,8),Some(0.60));
        for _ in 0..45 { assert_eq!(split_second(&mut p,0),None); }
        assert_eq!(p.share(),0.60);
    }

    #[test]
    fn split_trial_forgives_one_hitch_and_expires_on_pause_or_stable_driving() {
        for hz in [50,60] {
            let mut pair = Pace { step:3, refresh:hz, tv_shared:true, ..Pace::default() };
            for _ in 0..15 { split_second(&mut pair,0); }
            assert_eq!(pair.share(),0.70);
            assert_eq!(split_second(&mut pair,4),None);
            for pause in [false,true] {
                let mut p = pair;
                if pause { p.pause(); }
                else { for _ in 0..10 { assert_eq!(split_second(&mut p,0),None); } }
                assert_eq!(split_second(&mut p,4),None);
                for _ in 0..15 { split_second(&mut p,0); }
                assert_eq!(p.share(),0.75);
            }
        }
    }

    #[test]
    fn recovery_from_half_scale_and_non_tv_displays_keep_their_patience() {
        for (tv_shared,step,hz) in [(true,4,50),(false,3,50),(true,3,30)] {
            let mut p = Pace { step, refresh:hz, tv_shared, ..Pace::default() };
            for _ in 0..16 { split_second(&mut p,0); }
            assert_eq!(p.step,step-1);
            for missed in [6,0,0,6] { assert_eq!(split_second(&mut p,missed),None); }
        }
    }

    #[test]
    fn hot_split_recovers_from_half_size_without_repeating_the_failed_probe() {
        let mut pair = Pace::default();
        pair.display_period(0.020);
        pair.thermal_pressure(true);
        pair.shared_display(true,(3840,2160),true);
        for _ in 0..100 { pair.count(0.040); }
        assert_eq!(pair.share(),0.50);
        for _ in 0..1500 { pair.count(0.020); }
        assert_eq!(pair.share(),0.60);
        pair.thermal_pressure(false);
        for _ in 0..750 { pair.count(0.020); }
        assert_eq!(pair.share(),0.70);
    }

    #[test]
    fn driver_join_reuses_stage_targets_and_free_drive_can_recover() {
        let uhd = (3840,2160);
        let mut solo = Pace::default();
        solo.display_period(0.020);
        let mut pair = solo.for_more();
        pair.shared_display(true,uhd,false);
        pair.driver_joined();
        assert_eq!(pair.share(),0.70);
        let mut stage = pair;
        for tick in 0..1000 {
            stage.shared_display(true,uhd,tick >= 4);
            assert_eq!(stage.count(0.020),None);
            assert_eq!(stage.share(),0.70);
        }
        for _ in 0..749 {
            pair.shared_display(true,uhd,false);
            assert_eq!(pair.count(0.020),None);
        }
        assert_eq!(pair.count(0.020),Some(0.75));
        for _ in 0..749 { assert_eq!(pair.count(0.020),None); }
        assert_eq!(pair.count(0.020),Some(0.80));
        let mut slower_tv = solo.for_more();
        slower_tv.display_period(1./30.);
        slower_tv.shared_display(true,uhd,false);
        slower_tv.driver_joined();
        assert_eq!(slower_tv.share(),0.75);
        assert_eq!(solo.share(),1.);
        for (tv,size) in [(true,(1920,1080)),(false,uhd)] {
            let mut pair = solo.for_more();
            pair.shared_display(tv,size,false);
            pair.driver_joined();
            assert_eq!(pair.share(),1.);
        }
        let mut slow = Pace { step: 3, ..solo }.for_more();
        slow.shared_display(true,uhd,false);
        slow.driver_joined();
        assert_eq!(slow.share(),0.60);
    }

    #[test]
    fn rally_holds_its_4k_budget_through_joins_heat_and_forest_recovery() {
        let uhd = (3840,2160);
        let mut solo = Pace::default();
        solo.display_period(0.020);
        let mut pair = solo.for_more();
        pair.shared_display(true,uhd,false);
        assert_eq!(pair.share(),0.80);
        pair.shared_display(true,uhd,true);
        assert_eq!(pair.share(),0.70);
        for tick in 0..2000 {
            pair.thermal_pressure((300..1200).contains(&tick));
            pair.shared_display(true,uhd,true);
            assert_eq!(pair.count(0.020),None);
        }
        pair.display_period(1./30.);
        assert_eq!(pair.share(),0.75);
        pair.display_period(1./60.);
        assert_eq!(pair.share(),0.70);
        pair.display_period(0.020);
        for _ in 0..50 { pair.count(0.040); }
        assert_eq!(pair.share(),0.60);
        for _ in 0..1600 { pair.count(0.020); }
        assert_eq!(pair.share(),0.70);
        pair.shared_display(true,uhd,false);
        for _ in 0..750 { pair.count(0.020); }
        assert_eq!(pair.share(),0.75);
        for _ in 0..750 { pair.count(0.020); }
        assert_eq!(pair.share(),0.80);
        pair.shared_display(true,(1920,1080),true);
        assert_eq!(pair.share(),1.);
        pair.shared_display(false,uhd,true);
        assert_eq!(pair.share(),1.);
        assert_eq!(solo.share(),1.);
    }

    #[test]
    fn hot_tv_holds_headroom_until_cool_and_stable() {
        let mut solo = Pace::default();
        solo.display_period(0.020);
        solo.thermal_pressure(true);
        assert_eq!(solo.share(),1.);
        let mut pair = solo.for_more();
        pair.shared_display(true,(3840,2160),false);
        assert_eq!(pair.share(),0.70);
        for _ in 0..1500 { assert_eq!(pair.count(0.020),None); }
        pair.display_period(1./30.);
        assert_eq!(pair.share(),0.75);
        pair.display_period(1./60.);
        assert_eq!(pair.share(),0.70);
        pair.display_period(0.020);
        // An oscillating temperature reading must not hide a slow forest.
        for _ in 0..25 { pair.count(0.040); }
        pair.thermal_pressure(false);
        for _ in 0..25 { pair.count(0.040); }
        pair.thermal_pressure(true);
        assert_eq!(pair.share(),0.60);
        for _ in 0..1500 { pair.count(0.020); }
        assert_eq!(pair.share(),0.70);
        // Repeat the forced drop from 80% to catch a stranded 75% trial.
        for _ in 0..2 {
            pair.thermal_pressure(false);
            for expected in [0.75,0.80] {
                for _ in 0..749 { assert_eq!(pair.count(0.020),None); }
                assert_eq!(pair.count(0.020),Some(expected));
            }
            pair.thermal_pressure(true);
            assert_eq!(pair.share(),0.70);
        }
        pair.thermal_pressure(false);
        for _ in 0..1500 { pair.count(0.020); }
        assert_eq!(pair.share(),0.80);
        // This time the trial actually fails. Heat must not re-arm it.
        for _ in 0..50 { pair.count(0.040); }
        pair.thermal_pressure(true);
        pair.thermal_pressure(false);
        for _ in 0..1500 { pair.count(0.020); }
        assert_eq!(pair.share(),0.75);
        pair.thermal_pressure(true);
        pair.shared_display(true,(1920,1080),false);
        assert_eq!(pair.share(),1.);
        pair.shared_display(false,(3840,2160),false);
        assert_eq!(pair.share(),1.);
    }

    #[test]
    fn television_keeps_detail_at_fifty_but_reacts_to_missed_frames() {
        let mut pace = Pace::default();
        for _ in 0..1200 {
            pace.display_period(0.020);
            assert_eq!(pace.count(0.020), None);
        }
        let mut split = pace.for_more();
        for _ in 0..200 {
            assert_eq!(split.count(0.020), None);
        }
        assert!((0..100).any(|_| split.count(0.040).is_some()));
        split.display_period(1.0 / 60.0);
        assert_eq!(split.share(), 1.0);
        assert!((0..200).any(|_| split.count(0.020).is_some()));
    }

    #[test]
    fn recover_after_a_busy_pass_without_hunting() {
        let mut p = Pace::default();
        p.display_period(0.020);
        let mut pair = p.for_more();
        for _ in 0..75 { pair.count(0.040); }
        assert_eq!(pair.share(),0.85);
        for _ in 0..700 { pair.count(0.020); }
        pair.pause();
        for _ in 0..700 { pair.count(0.020); }
        assert_eq!(pair.share(),0.85);
        for _ in 0..50 { pair.count(0.020); }
        assert_eq!(pair.share(),1.);
        for _ in 0..75 { pair.count(0.040); }
        for _ in 0..5000 { pair.count(0.020); }
        assert_eq!(pair.share(),0.85);
        assert_eq!(p.share(),1.);
        pair.display_period(1./60.);
        assert_eq!(pair.share(),1.);
    }

    #[test]
    fn a_slow_forest_does_not_disable_the_tv_budget_for_the_rest_of_the_game() {
        let mut p = Pace::default();
        p.display_period(0.020);
        // 35 complete windows of 17 frames so the next window starts clean.
        for _ in 0..35*17 { p.count(0.060); }
        assert_eq!(p.share(),0.50);
        for _ in 0..750 { p.count(0.020); }
        assert_eq!(p.share(),0.60);
        for _ in 0..75 { p.count(0.040); }
        assert_eq!(p.share(),0.50);
    }

    #[test]
    fn two_pictures_are_counted_apart_from_one() {
        let mut one = Pace::default();
        let slow = |p: &mut Pace| while p.count(1.0 / 30.0).is_none() {};
        slow(&mut one);
        let mut two = one.for_more();
        assert_eq!(two.share(), one.share());
        slow(&mut two);
        assert!(two.share() < one.share());
    }

    #[test]
    fn a_card_that_keeps_up_is_left_alone() {
        for rate in [60.0, 75.0, 120.0, 144.0] {
            assert!(shares(rate, 0.9 / rate).is_empty(), "{rate}");
        }
        // Half the turns of a fast display are still sixty.
        assert!(shares(120.0, 0.015).is_empty());
    }

    #[test]
    fn a_card_that_is_slow_from_the_first_picture_gets_less_to_do_until_it_keeps_up() {
        // Exactly thirty a second, with never a quicker picture to compare with.
        assert_eq!(shares(60.0, 0.030), [0.85, 0.72]);
        assert_eq!(shares(60.0, 0.018), [0.85]);
        assert_eq!(shares(60.0, 0.040), [0.85, 0.72, 0.6]);
    }

    #[test]
    fn a_hopeless_card_stops_at_half_size() {
        assert_eq!(shares(60.0, 0.2), STEPS[1..]);
    }

    #[test]
    fn a_slow_display_gets_its_full_size_back() {
        for rate in [24.0, 30.0, 50.0] {
            assert_eq!(shares(rate, 0.01).last(), Some(&1.0), "{rate}");
        }
    }

    #[test]
    fn one_bad_second_or_a_hidden_page_changes_nothing() {
        let changes = |gaps: &dyn Fn(u32) -> f64| {
            let mut pace = Pace::default();
            (0..600).filter(|i| pace.count(gaps(*i)).is_some()).count()
        };
        assert_eq!(changes(&|i| if (200..230).contains(&i) { 0.034 } else { 1.0 / 60.0 }), 0);
        assert_eq!(changes(&|i| if i % 50 == 0 { 3.0 } else { 1.0 / 60.0 }), 0);
    }
}

#[test]
fn what_crawls_gets_less_to_do_and_single_long_gaps_change_nothing() {
    // Two pictures a second at the full size, and quicker with fewer pixels.
    let mut pace = Pace::default();
    let (mut share, mut waited) = (1.0_f32, 0.0);
    for _ in 0..200 {
        let gap = 0.5 * f64::from(share * share);
        waited += gap;
        if let Some(s) = pace.count(gap) { share = s; }
        if share == STEPS[4] { break; }
    }
    assert_eq!(share, STEPS[4]);
    assert!(waited < 25.0, "half the size after {waited:.0} s");
    // Files read now and then, a page that is hidden again and again, a menu between two slow stretches.
    let mut pace = Pace::default();
    for n in 0..400 { assert_eq!(pace.count(if n % 8 == 7 { 1.0 / 60.0 } else { 0.4 }), None); }
    for _ in 0..40 { assert_eq!(pace.count(60.0), None); }
    for n in 0..100 {
        if n % 7 == 0 { pace.pause(); }
        assert_eq!(pace.count(0.4), None);
    }
}

#[test]
fn reading_between_presses_cannot_lower_the_resolution() {
    let mut pace = Pace::default();
    for _ in 0..120 {
        assert_eq!(pace.count(0.2), None);
        pace.pause();
    }
    assert_eq!(pace.share(), 1.0);
}

#[test]
fn isolated_misses_allow_a_sharper_drive_but_constant_misses_do_not() {
    for hz in [50,60] {
        let mut p = Pace { step:3, refresh:hz, ..Pace::default() };
        let mut second = |lost: u32| {
            // Use an actual two-refresh gap for a late picture.
            let gap = 1.0 / f64::from(hz);
            let mut result = p.count(gap * f64::from(lost+1));
            for _ in 1..hz-lost { result = result.or(p.count(gap)); }
            result
        };
        for _ in 0..30 { assert_eq!(second(1),None); }
        // A deeper hitch breaks the streak.
        assert_eq!(second(2),None);
        for i in 1..15 { assert_eq!(second(u32::from(i%5 == 0)),None); }
        assert_eq!(second(1),Some(0.72));
        for _ in 0..3 { second(hz/5); }
        for _ in 0..45 { assert_eq!(second(0),None); }
        assert_eq!(p.share(),0.60);
    }
}
