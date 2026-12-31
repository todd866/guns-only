// Shared eye-adaptation helpers used by both the atmospheric renderer (meter.wgsl) and space (space.wgsl).
// Eyes close quickly against glare and open slowly in the dark; a camera cut (since < 0) snaps immediately.

const EYE_CLOSE_PACE: f32 = 0.5;
const EYE_OPEN_PACE: f32 = 1.4;
const EYE_ACROSS: vec2f = vec2f(40.0, 24.0);

fn brightness(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

// False for infinity and NaN. Asked of the bits, because a card may assume there are none.
fn eye_usable(light: f32) -> bool {
    return (bitcast<u32>(light) & 0x7f800000u) != 0x7f800000u;
}

// Center-weighted metering mask: the middle of the picture counts most.
fn eye_weight(uv: vec2f) -> f32 {
    let from_centre = length((uv - 0.5) * vec2f(1.6, 1.2));
    return mix(1.0, 0.25, smoothstep(0.2, 0.9, from_centre));
}

// Move exposure toward `wanted` in stops with asymmetric close/open time constants.
fn eye_adapt(current: f32, wanted: f32, since: f32, close_pace: f32, open_pace: f32) -> f32 {
    let pace = select(open_pace, close_pace, wanted < current);
    let step = select(1.0 - exp(-since / pace), 1.0, since < 0.0);
    return exp2(mix(log2(max(current, 1e-6)), log2(max(wanted, 1e-6)), step));
}
