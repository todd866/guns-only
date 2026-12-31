//! Elmendorf overhead. One fixed-tick airframe supplies the instruments,
//! camera and contact model. The shared Jet is a readout in the air.
use super::*;
use guns_flight::{Worn, f16};

pub(super) struct Viper {
    plane: f16::Aircraft,
    actual: f16::Controls,
    outside: bool,
    guided: bool,
}

impl Viper {
    pub(super) fn surfaces(&self, frame: &mut JetFrame) {
        let c = self.actual;
        let left = (-c.aileron/deg(20.)) as f32;
        frame.surfaces.aileron = [left,-left];
        frame.surfaces.tail = [(c.tail/deg(24.)) as f32;2];
        frame.surfaces.rudder = [(c.rudder/deg(30.)) as f32;2];
        frame.surfaces.nozzle = [0.;2];
    }
}

impl Flight {
    pub fn is_viper(&self) -> bool { self.viper.is_some() }
    pub fn guided(&self) -> bool { self.viper.as_ref().is_some_and(|v| v.guided) }
    pub fn guide_circuit(&mut self, on: bool) {
        if let Some(v) = &mut self.viper { v.guided = on; }
    }
    pub fn out_of_range(&self) -> bool { self.viper.as_ref().is_some_and(|v| v.outside) }

    pub fn viper_initial(law: Handling, runway: &Runway) -> Self {
        let mut f = Self::on_initial(law,runway);
        f.runway = Some(*runway);
        f.install_viper();
        f
    }

    fn install_viper(&mut self) {
        let jet = &mut self.jet;
        let heading = jet.vel.heading();
        let cas = jet.cas();
        let air = Atmosphere::Standard.at(jet.pos.y);
        let mut speed = cas;
        for _ in 0..8 { speed *= cas/calibrated(speed,&air); }
        let trim = f16::Flight::level(jet.pos.y,speed).expect("level initial at circuit altitude");
        let (mut plane,actual) = trim.aircraft(heading);
        plane.pos = jet.pos;
        plane.instruments(actual,jet).expect("valid initial trim");
        // Provisional approach cues and shared contact geometry. The
        // clean reference does not supply landing configuration data.
        jet.worn = Some(Worn { approach:155.*KT, on_speed:deg(11.), corner:400.*KT,
            rotate:150.*KT, pull:9., stands:[runway::standing(0.),runway::standing(deg(90.))] });
        self.command.lever = jet.spool;
        self.viper = Some(Viper { plane,actual,outside:false,guided:true });
    }

    pub(super) fn fly_viper(&mut self, intent: &Intent, land: &dyn Land) {
        let mut stick = match intent {
            Intent::Hands(c) => Stick { pitch:c.pitch,roll:c.roll,yaw:c.yaw,
                power:Power::Lever(lever(c.throttle)),override_limit:c.override_limit,..Default::default() },
            _ => self.wish(intent),
        };
        // Speed hold has the same brake as the pilot. At idle alone the
        // clean airframe otherwise carries excess speed through a turn.
        if let Power::Speed(speed) = stick.power {
            self.jet.brake_out = Some(self.jet.cas() > speed + 12.0);
        }
        let demand = match stick.power {
            Power::Lever(l) => l,
            Power::Speed(speed) => (self.command.lever+DT*0.04*(speed-self.jet.cas())).clamp(0.,f22::LEVER_MAX),
        };
        stick.power = Power::Lever(demand);
        self.command.lever = demand;
        let v = self.viper.as_mut().expect("selected aircraft");
        if v.outside { return; }
        let jet = &mut self.jet;
        if let (Some(roll),Some(strip)) = (&mut self.rollout,&self.runway) {
            v.actual.lever = demand.min(1.)*0.77+(share(demand)-1.).max(0.)*0.23;
            let ground = land.height(jet.pos.x,jet.pos.z);
            let state = roll.roll(jet,&stick,demand,None,(strip,ground),Some((&mut v.plane.power,v.actual)));
            (v.plane.pos,v.plane.vel,v.plane.att,v.plane.rates) = (jet.pos,jet.vel,jet.att,jet.rates);
            match state {
                Rolling::Airborne => {
                    self.rollout = None;
                    self.circuit.leg = Leg::Away;
                }
                Rolling::OffTheRunway => self.crash(Some(Fault::OffTheRunway)),
                Rolling::Stopped => self.tell(EventKind::Stopped),
                Rolling::On => {}
            }
            return;
        }
        jet.gear.step(true);
        let mut plane = v.plane;
        let mut actual = v.actual;
        let brake = if jet.brake_out == Some(true) { 1.0 } else { 0.0 };
        jet.brake += (brake - jet.brake).clamp(-3.0*DT, 3.0*DT);
        let drag = f16::gear_drag(jet) + jet.brake * 5.0;
        if plane.fly(&mut actual,stick).is_some() {
            let lost = (1.0-self.hurt.thrust())*jet.thrust/f16::MASS;
            plane.vel -= (plane.vel.unit()*(drag+self.hurt.drag) + plane.att.forward()*lost)*DT;
            if plane.instruments(actual,jet).is_some() {
                (v.plane,v.actual) = (plane,actual);
                return self.meet_the_ground(land);
            }
        }
        // Keep the last valid frame visible for restart, never hand off to another jet.
        v.outside = true;
    }
}
