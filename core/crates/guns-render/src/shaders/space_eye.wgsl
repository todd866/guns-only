// Space eye adaptation: per-pane scene luminance metering sharing eye.wgsl with the main renderer.
// Eyes close quickly against sunlight/Sun glare and open slowly in deep shadow so faint stars emerge.

struct SpaceMeter {
    // Center-weighted linear luminance sum (scaled by 512 * weight) and weight sum.
    luma: atomic<i32>,
    count: atomic<i32>,
    pad: u32,
    exposure: f32,
}

struct SpaceMeterU {
    rects: array<vec4f, 4>, // per-pane normalized UV rect [u0, v0, du, dv]
    sun_uv: array<vec4f, 4>, // xy normalized scene UV of Sun disc, z local weight if in view (0 if offscreen/underground), w unused
    trim: vec4f,            // per-pane exposure trim multiplier (1.0 leaves the eye alone)
    info: vec4f,            // x = since (< 0 snaps on cut), y = pane_count
    display_rects: array<vec4f,4>,
}

@group(0) @binding(0) var scene_tex: texture_2d<f32>;
@group(0) @binding(1) var scene_samp: sampler;
@group(0) @binding(2) var<uniform> meter_u: SpaceMeterU;
@group(0) @binding(3) var<storage, read_write> meters: array<SpaceMeter, 4>;

@compute @workgroup_size(8, 8) fn space_look(@builtin(global_invocation_id) id: vec3u) {
    let pane = id.z;
    if (pane >= u32(meter_u.info.y + 0.5)) {
        return;
    }
    let local_uv = (vec2f(id.xy) + 0.5) / EYE_ACROSS;
    let r = meter_u.rects[pane];
    let uv = r.xy + local_uv * r.zw;
    let light = brightness(textureSampleLevel(scene_tex, scene_samp, uv, 0.0).rgb);
    if (!eye_usable(light)) {
        return;
    }
    // A lamp, a beam or a bolt is no brighter to the eye than sunlit steel: what glows does not darken what it flies over.
    // Weight in [16, 64], clamped luminance <= 0.5: far inside what the sum can hold.
    let weight = i32(round(64.0 * eye_weight(local_uv)));
    let clamped = clamp(light, 0.0, 0.5);
    atomicAdd(&meters[pane].luma, i32(round(clamped * 512.0 * f32(weight))));
    atomicAdd(&meters[pane].count, weight);
}

@compute @workgroup_size(1) fn space_settle(@builtin(global_invocation_id) id: vec3u) {
    let pane = id.x;
    if (pane >= u32(meter_u.info.y + 0.5)) {
        return;
    }
    let sum = f32(atomicLoad(&meters[pane].luma));
    let cnt = max(f32(atomicLoad(&meters[pane].count)), 1.0);
    atomicStore(&meters[pane].luma, 0);
    atomicStore(&meters[pane].count, 0);
    var avg_lin = sum / (512.0 * cnt);
    // Ocular veiling glare from an unoccluded Sun disc in the field of view: sampling the exact projected
    // Sun pixel means eclipsing the Sun behind the rock or ship lets the eye open back up naturally.
    let suv = meter_u.sun_uv[pane];
    if (suv.z > 0.0) {
        let sun_px = brightness(textureSampleLevel(scene_tex, scene_samp, suv.xy, 0.0).rgb);
        if (eye_usable(sun_px) && sun_px > 10.0) {
            avg_lin += suv.z * 0.85;
        }
    }
    // Reference sunlit rock + ship luminance (0.11 linear -> exposure 1.0).
    // Glare (Sun / sunlit steel filling the view) closes down; deep shadow / dark space opens up so faint stars emerge.
    let ratio = 0.11 / max(avg_lin, 0.00035);
    let power = select(0.58, 0.65, ratio < 1.0);
    let wanted = clamp(pow(ratio, power), 0.18, 7.5) * meter_u.trim[pane];
    meters[pane].exposure = eye_adapt(meters[pane].exposure, wanted, meter_u.info.x, EYE_CLOSE_PACE, EYE_OPEN_PACE);
}
