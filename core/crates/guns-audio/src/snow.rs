//! The mountain, generated at the device rate without heap traffic.
//! Follow the separate physical sources across picture and audio block boundaries.
use crate::dsp::{CHUNK, Filter, Follow, Gain, Rate, Slide, Stereo};
use crate::synth::Hiss;
use crate::{Heard, Place};
use std::f32::consts::TAU;

// Separate noise sources at each ear. The lines sing higher as relative
// airspeed increases. Pulling a brake muffles that side and excites a
// lower cloth resonance. A soft tip beats irregularly until it refills.
#[derive(Default)]
struct Canopy {
    line: Filter,
    pocket: Filter,
    loose: Filter,
    phase: f32,
    tension: Follow,
    movement: Gain,
}

impl Canopy {
    fn tune(&mut self, air:f32, brake:f32, rate:Rate)->Slide {
        self.line.tune(820.+air*3580.,3.8,rate);
        self.pocket.tune(670.-360.*brake,1.65,rate);
        self.loose.tune(175.+140.*air,1.4,rate);
        // Short rustle at the start and end of a pull, including a
        // reversal. No trigger tied to a picture or a callback boundary.
        let held=self.tension.to(brake,0.105,rate);
        self.movement.to((brake-held).abs().min(1.))
    }
}

#[derive(Default)]
struct Side {
    canopy: Canopy,
    air: Filter,
    blade: Filter,
    base: Filter,
    spray: Filter,
    cloth: Filter,
    timber: Filter,
    wheel: Filter,
}

// The lift reports its approach early enough for several pictures at 5 Hz.
// One audio clock runs the three rollers even when one picture spans two hits.
pub const ROLLER_INTERVAL:f64=0.126;

pub fn tower_approach(seconds:f64)->f32 {
    if !(-0.6..0.4).contains(&seconds) {return 0.}
    (1.+seconds.min(0.)/0.6) as f32
}

#[derive(Default)]
struct Crossarm {
    first:Option<f64>,
    elapsed:f64,
    run:Option<(f64,f64)>,
}

impl Crossarm {
    fn advance(&mut self,approach:f32,cable:f32,rate:Rate)->f32 {
        if approach<=0. {
            *self=Self::default();
            return 0.
        }
        // At low picture rates the simulation drops excess time. Measure
        // approach speed in audio seconds before committing to the triplet.
        // Once started, even a held picture cannot replay the same wheel.
        let position=(f64::from(approach)-1.)*0.6;
        let first=*self.first.get_or_insert(position);
        if self.run.is_none() && position>= -0.33 {
            let speed=if self.elapsed>0. {
                ((position-first)/self.elapsed).clamp(0.15,1.)
            }else{1.};
            self.run=Some((position,speed));
        }
        self.elapsed+=f64::from(rate.chunk);
        let Some((time,speed))=&mut self.run else {return 0.};
        let d=time.abs();
        *time+=f64::from(rate.chunk)* *speed;
        let wheel=d.min((d-ROLLER_INTERVAL).abs());
        let shelter=if cable>0. {(cable/0.72).min(1.)}else{1.};
        (1.-wheel/0.044).max(0.) as f32*shelter
    }
}

pub(crate) struct Snow {
    side: [Side; 2],
    nearby: [Filter; 4],
    level: [Follow; 29],
    gain: [Gain; 29],
    phase: [f32; 9],
    jitter: [f32; 2],
    tower:Crossarm,
    // The recording is shared, but each bank has its own read head. A tiny
    // offset and rate difference keeps the finish crowd wide without a
    // second asset or a phase-locked mono image.
    cheer:[f64;2],
    active: bool,
}

fn cycle(phase: &mut f32, hz: f32, rate: Rate) -> f32 {
    *phase = (*phase + hz * rate.sample).fract();
    *phase * TAU
}

impl Snow {
    pub fn new(rate: Rate) -> Self {
        let side = std::array::from_fn(|i| {
            let mut f = Side::default();
            f.air.tune(830., 0.67, rate);
            // A pair of thin, separated steel edges. A board has one wider
            // resonating base and a lower chatter frequency.
            f.blade.tune(if i == 0 { 3280. } else { 3660. }, 0.95, rate);
            f.base.tune(1150., 1.15, rate);
            f.spray.tune(540., 0.75, rate);
            f.cloth.tune(1830., 1.55, rate);
            f.timber.tune(106., 1.65, rate);
            f.wheel.tune(460., 2.9, rate);
            f
        });
        let nearby = [(2670.,1.35),(890.,1.1),(1590.,1.6),(141.,1.45)].map(|(hz,q)| {
            let mut filter=Filter::default();
            filter.tune(hz,q,rate);
            filter
        });
        Self { side, nearby, level: Default::default(), gain: Default::default(), phase: [0.;9], jitter:[0.;2], tower:Default::default(), cheer:[0.,-256.], active:false }
    }

    pub fn clear(&mut self, rate: Rate) {
        if self.active { *self = Self::new(rate); }
    }

    // A late picture can still belong to this crossing. Reset the filters
    // as usual but preserve the wheel sequence through a short forward gap.
    pub fn gap(&mut self,rate:Rate,continuing:bool) {
        let tower=std::mem::take(&mut self.tower);
        self.clear(rate);
        if continuing {self.tower=tower;}
    }

    pub fn mix(&mut self, world: &mut Stereo, h: &Heard, hiss: &Hiss, rate: Rate) {
        let here = h.place() == Place::CarPark || h.snow_crowd > 0. || h.snow_sled > 0.;
        if !self.active && !here { return; }
        let wheel=self.tower.advance(if here {h.snow_sheaves}else{0.},h.snow_cable,rate);
        let target = if here {
            [h.snow_wind, h.snow_skis, h.snow_board, h.snow_powder, h.snow_wing, h.snow_landing,
             h.snow_sled, h.snow_tracks, h.snow_tiller, h.snow_rotor, h.snow_cable, wheel,
             h.nearby_ski_l,h.nearby_ski_r,h.nearby_board_l,h.nearby_board_r,
             h.nearby_wing_l,h.nearby_wing_r,h.nearby_hit_l,h.nearby_hit_r,
             h.ski_skid,h.board_skid,h.snow_grind,h.snow_crowd,
             h.wing_flow,h.wing_brake_l,h.wing_brake_r,h.wing_luff_l,h.wing_luff_r]
        } else { [0.;29] };
        let times = [0.055,0.009,0.011,0.025,0.028,0.003,0.045,0.063,0.04,0.085,0.048,0.004,
                     0.018,0.018,0.018,0.018,0.036,0.036,0.004,0.004,0.012,0.012,0.016,0.027,
                     0.040,0.016,0.016,0.009,0.009];
        // A second bank can answer when the first is fading, even if
        // its envelope has outlived the recording. Ignore the initial
        // attack while the gain is still catching up to a held cue.
        if target[23]>self.level[23].0+0.19 && (self.level[23].0<0.001 || self.cheer[0]>22050.) {
            self.cheer=[0.,-256.];
        }
        let slides: [_;29] = std::array::from_fn(|i| {
            let seconds = if matches!(i,5|18|19|27|28) && target[i]<self.level[i].0 {0.056} else {times[i]};
            self.gain[i].to(self.level[i].to(target[i], seconds, rate))
        });
        self.active = slides.iter().any(|s| !s.is_silent());
        if !self.active { return; }
        let [wind,skis,board,powder,wing,landing,sled,cat,tiller,rotor,cable,rollers,
             ski_l,ski_r,base_l,base_r,foil_l,foil_r,hit_l,hit_r,skid,smear,grind,crowd,
             airflow,left,right,luff_l,luff_r] = slides;
        let brakes=[left,right];
        let tips=[luff_l,luff_r];
        let movement:Option<[Slide;2]>=(!wing.is_silent()).then(||std::array::from_fn(|ch|{
            self.side[ch].canopy.tune(self.level[24].0,self.level[25+ch].0,rate)
        }));
        let passing=slides[12..20].iter().any(|s| !s.is_silent());
        let [cloth,track,motor,blade,drive,tread,ski_edge,board_edge,wire] = &mut self.phase;
        for i in 0..CHUNK {
            let gust = if wing.is_silent() {0.} else {
                let p = cycle(cloth, 8. + 7.*self.level[4].0 + hiss.pink[2][i], rate);
                wing.at(i) * (0.62 + 0.38*libm::sinf(p))
            };
            // The edge grips and skips. Modulate both ears together with a
            // little irregularity from the snow. A wider board flexes slower.
            let skip=|phase:&mut f32,jitter:&mut f32,base:f32,amount:f32| {
                let hz=base*(0.72+0.56*amount+*jitter);
                let old=*phase;
                let wave=-libm::cosf(cycle(phase,hz,rate));
                // Hold a different spacing for each catch, changing at the trough.
                if *phase<old {*jitter=0.35*hiss.white[2][i].clamp(-1.,1.);}
                amount*(0.36+0.64*(0.5+0.5*wave).powi(2))
            };
            let scrape=if skid.is_silent() {0.}else{skip(ski_edge,&mut self.jitter[0],51.,skid.at(i))};
            let skid_base=if smear.is_silent() {0.}else{skip(board_edge,&mut self.jitter[1],27.,smear.at(i))};
            let mut centre = 0.;
            let mut crowd_stereo=[0.;2];
            if !crowd.is_silent() {
                const PCM:&[u8]=include_bytes!("../../../assets/sound/skyline.pcm");
                let sample=|k:usize|f32::from(i16::from_le_bytes([PCM[2*k],PCM[2*k+1]]))/32768.;
                for (ch,head) in self.cheer.iter_mut().enumerate() {
                    // Stop at the recording boundary. Do not extrapolate a
                    // fractional sample after the one-shot has finished.
                    if *head<0. {*head+=22050.*f64::from(rate.sample);continue}
                    if *head >= (PCM.len()/2-1) as f64 {continue}
                    let n=*head as usize;
                    let frac=(*head-n as f64) as f32;
                    // The right bank arrives 11.6 ms later and runs just
                    // under the left pitch. Both keep a natural one-shot tail.
                    crowd_stereo[ch]=crowd.at(i)*(if ch==0 {0.82}else{0.77})*
                        (sample(n)+(sample(n+1)-sample(n))*frac);
                    *head+=22050.*f64::from(rate.sample)*if ch==0 {1.0}else{0.994};
                }
            }
            if !grind.is_silent() {
                let p=cycle(wire,144.+267.*grind.at(i)+12.*hiss.pink[2][i],rate);
                centre+=grind.at(i)*(0.034*libm::sinf(p)+0.022*libm::sinf(2.*p)*hiss.pink[2][i]);
            }
            if !cable.is_silent() {
                let p = cycle(drive, 73., rate);
                centre += cable.at(i)*(0.019*libm::sinf(p) + 0.006*libm::sinf(4.*p));
            }
            if !sled.is_silent() {
                let p = cycle(motor, 42.+154.*self.level[6].0, rate);
                centre += sled.at(i)*(0.098*libm::sinf(p)+0.048*libm::sinf(p*2.)+0.027*libm::sinf(p*5.));
            }
            if !cat.is_silent() {
                let p = cycle(track, 28.+43.*self.level[7].0, rate);
                let belt = cycle(tread, 5.+23.*self.level[7].0, rate);
                let links = (0.5+0.5*libm::sinf(belt)).powi(4);
                centre += cat.at(i)*(0.104*libm::sinf(p)+0.067*libm::sinf(p*3.)+0.12*links*hiss.pink[2][i]);
            }
            if !rotor.is_silent() {
                let p = cycle(blade, 19., rate);
                let beat = (0.5+0.5*libm::sinf(p)).powi(3);
                centre += rotor.at(i)*(0.19*beat*hiss.pink[2][i]+0.052*libm::sinf(3.*p)+0.024*libm::sinf(9.*p));
            }
            // One waveform per source in both ears keeps the image stable
            // as the gains cross. These filters never feed the player's edges.
            if passing {
                let white=hiss.white[2][i];
                let pink=hiss.pink[2][i];
                let [steel,base,foil,hit]=&mut self.nearby;
                let ski=0.135*steel.band(white);
                let board=0.19*base.band(white);
                let canopy=0.19*foil.band(pink)*(0.75+0.25*hiss.pink[0][i]);
                let landing=0.78*hit.band(pink)+0.036*white;
                world[0][i]+=ski*ski_l.at(i)+board*base_l.at(i)+canopy*foil_l.at(i)+landing*hit_l.at(i);
                world[1][i]+=ski*ski_r.at(i)+board*base_r.at(i)+canopy*foil_r.at(i)+landing*hit_r.at(i);
            }
            for (ch, (samples,f)) in world.iter_mut().zip(&mut self.side).enumerate() {
                let white = hiss.white[ch][i];
                let pink = hiss.pink[ch][i];
                let air = f.air.low(pink);
                let grit = f.blade.band(white);
                let chatter = f.base.band(white);
                let soft = f.spray.low(pink);
                let fabric = f.cloth.band(white);
                let thud = f.timber.band(pink);
                let clack = f.wheel.band(pink);
                if let Some(motion)=&movement {
                    let side=&mut f.canopy;
                    let pull=0.86*brakes[ch].at(i)+0.14*brakes[1-ch].at(i);
                    let loose=0.88*tips[ch].at(i)+0.12*tips[1-ch].at(i);
                    let speed=airflow.at(i);
                    let beat=cycle(&mut side.phase,5.4+speed*8.2+1.6*ch as f32+2.3*pink.clamp(-1.,1.),rate);
                    let snap=(0.5+0.5*libm::sinf(beat)).powi(4);
                    let line=side.line.band(white);
                    let brake=side.pocket.band(pink);
                    let flap=side.loose.band(pink);
                    samples[i]+=wing.at(i)*(
                        speed*(1.-0.76*pull)*(1.-0.60*loose)*0.29*line
                        +pull*(0.26*brake+0.062*air)
                        +motion[ch].at(i)*(0.23*fabric+0.19*brake)
                        +loose*(0.19+0.81*snap)*(0.54*flap+0.17*fabric));
                }
                samples[i] += centre + crowd_stereo[ch] + wind.at(i)*0.15*air
                    + skis.at(i)*(0.16*grit+0.055*chatter)
                    + board.at(i)*(0.23*chatter+0.081*soft)
                    + grind.at(i)*(0.18*grit+0.23*clack)
                    + scrape*(0.29*grit+0.065*chatter)
                    + skid_base*(0.39*chatter+0.22*soft)
                    + powder.at(i)*0.235*soft + gust*(0.14*fabric+0.118*air)
                    + landing.at(i)*(0.96*thud+0.22*soft+0.06*grit)
                    + tiller.at(i)*(0.13*chatter+0.085*soft)
                    + rollers.at(i)*(0.51*clack+0.34*thud);
            }
        }
    }
}
