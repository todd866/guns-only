// Space finish: eye-adapted 17-tap dual-scale Karis bloom, AgX Punchy hue-preserving tone map,
// conditional corner optical dispersion, vignette, reactor alarm rim and IGN 8-bit sRGB dither.

struct SpaceMeterU {
    rects: array<vec4f, 4>,
    sun_uv: array<vec4f, 4>,
    trim: vec4f,
    info: vec4f,
    display_rects: array<vec4f,4>,
}

@group(0) @binding(0) var scene_tex: texture_2d<f32>;
@group(0) @binding(1) var scene_samp: sampler;
@group(0) @binding(2) var<uniform> finish_u: vec4f; // x scale, y alarm 0..1, z time, w pane_count
@group(0) @binding(3) var<uniform> finish_meters: array<vec4f, 4>; // .w is adapted exposure per pane
@group(0) @binding(4) var<uniform> finish_meter_u: SpaceMeterU;

struct FullV {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
}

@vertex fn vs_full(@builtin(vertex_index) i: u32) -> FullV {
    let x = f32((i & 1u) << 2u) - 1.0;
    let y = f32((i & 2u) << 1u) - 1.0;
    return FullV(vec4f(x, y, 0.0, 1.0), vec2f(x * 0.5 + 0.5, 0.5 - y * 0.5));
}

fn agx_default_contrast(x: vec3f) -> vec3f {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2
        - 40.14 * x4 * x
        + 31.96 * x4
        - 6.868 * x2 * x
        + 0.4298 * x2
        + 0.1191 * x
        - 0.00232;
}

fn agx_punchy_srgb(color: vec3f) -> vec3f {
    // Blender-calibrated AgX Punchy: deep cinema blacks, vivid amber/gold/cobalt/emerald, zero chalky pastels.
    let inset = mat3x3f(
        vec3f(0.84247906, 0.04232824, 0.04237565),
        vec3f(0.07843360, 0.87846864, 0.07843360),
        vec3f(0.07922375, 0.07916613, 0.87914297),
    );
    let outset = mat3x3f(
        vec3f(1.19687900, -0.05289685, -0.05297163),
        vec3f(-0.09802088, 1.15190313, -0.09804345),
        vec3f(-0.09902974, -0.09896118, 1.15107368),
    );
    var v = max(inset * max(color * 1.12, vec3f(0.0)), vec3f(1e-6));
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    v = clamp((log2(v) - min_ev) / (max_ev - min_ev), vec3f(0.0), vec3f(1.0));
    v = max(agx_default_contrast(v), vec3f(0.0));
    // Apply Punchy look in linear-ish AgX outset space so primary hues stay accurate (gold stays gold, not olive).
    var srgb = clamp(outset * v, vec3f(0.0), vec3f(1.0));
    let luma = dot(srgb, vec3f(0.2126, 0.7152, 0.0722));
    srgb = pow(max(srgb, vec3f(0.0)), vec3f(1.26));
    srgb = clamp(vec3f(luma) + (srgb - vec3f(luma)) * 1.32, vec3f(0.0), vec3f(1.0));
    return srgb;
}

fn bloom_tap(bounds: vec4f, uv: vec2f, px: vec2f, off: vec2f, exp_scale: f32) -> vec3f {
    let c = textureSampleLevel(scene_tex, scene_samp, clamp(uv + off * px, bounds.xy, bounds.zw), 0.0).rgb * exp_scale;
    let peak = max(c.r, max(c.g, c.b));
    let knee = smoothstep(1.05, 2.5, peak);
    let keep = max(peak - 1.05, 0.0) * knee / max(peak, 1e-4);
    let extracted = min(c * keep, vec3f(6.0));
    let luma = dot(extracted, vec3f(0.2126, 0.7152, 0.0722));
    return extracted / (1.0 + luma * 0.14);
}

fn ign(pos: vec2f) -> f32 {
    return fract(52.9829189 * fract(dot(pos, vec2f(0.06711056, 0.00583715))));
}

@fragment fn fs_finish(in: FullV) -> @location(0) vec4f {
    let tex_size = vec2f(textureDimensions(scene_tex));
    let px = 1.0 / max(tex_size, vec2f(1.0));
    var i = 0u;
    var scene_uv = in.uv;
    if finish_u.w > 1.5 {
        let count = u32(finish_u.w+0.5);
        for (; i < count; i++) {
            let dst = finish_meter_u.display_rects[i];
            if all(in.clip.xy >= dst.xy) && all(in.clip.xy < dst.xy+dst.zw) {
                let src = finish_meter_u.rects[i];
                scene_uv = src.xy + ((in.clip.xy-dst.xy)/dst.zw)*src.zw;
                break;
            }
        }
        // Never stretch the last pilot's picture into the separator or
        // an unused fourth quadrant.
        if i == count { return vec4f(0.,0.,0.,1.); }
    }
    let exp_scale = max(finish_meters[i].w,0.05) * finish_u.x;
    // Clamp all optical taps to texel centres, including the widest halo.
    let rect = finish_meter_u.rects[i];
    let bounds = vec4f(rect.xy + 0.5*px, rect.xy + rect.zw - 0.5*px);
    let uv = clamp(scene_uv,bounds.xy,bounds.zw);

    let q = ((scene_uv - rect.xy) / rect.zw) * 2.0 - vec2f(1.0);
    let r2 = dot(q, q);
    // Conditional extreme-corner optical dispersion (<0.8 px only in outer corners; center 75% does 1 fetch).
    var base: vec3f;
    if (r2 > 0.78) {
        let ca_amt = smoothstep(0.78, 1.85, r2) * 0.80;
        let ca_dir = q * px * ca_amt;
        let br = textureSampleLevel(scene_tex, scene_samp, clamp(uv + ca_dir, bounds.xy, bounds.zw), 0.0).r;
        let bg = textureSampleLevel(scene_tex, scene_samp, uv, 0.0).g;
        let bb = textureSampleLevel(scene_tex, scene_samp, clamp(uv - ca_dir, bounds.xy, bounds.zw), 0.0).b;
        base = vec3f(br, bg, bb) * exp_scale;
    } else {
        base = textureSampleLevel(scene_tex, scene_samp, uv, 0.0).rgb * exp_scale;
    }

    // 17-tap dual-scale optical bloom with Karis luma weighting (tight 1.5 px + mid 3.8 px + wide 9.5 px). The two outer rings
    // turn and breathe from pixel to pixel, or a thin bright streak would get a row of copies of itself beside it.
    let grain = ign(in.clip.xy);
    let turn = vec2f(cos(grain * 1.5708), sin(grain * 1.5708));
    let reach = 0.55 + 0.9 * ign(in.clip.yx + 17.0);
    var b_tight = bloom_tap(bounds, uv, px, vec2f(0.0, 0.0), exp_scale) * 0.28;
    let r1 = 1.5;
    b_tight += bloom_tap(bounds, uv, px, vec2f( r1,  r1), exp_scale) * 0.18;
    b_tight += bloom_tap(bounds, uv, px, vec2f(-r1,  r1), exp_scale) * 0.18;
    b_tight += bloom_tap(bounds, uv, px, vec2f( r1, -r1), exp_scale) * 0.18;
    b_tight += bloom_tap(bounds, uv, px, vec2f(-r1, -r1), exp_scale) * 0.18;

    let r2c = 3.8;
    var b_mid = bloom_tap(bounds, uv, px, vec2f(r2c * turn.x - (0.0) * turn.y, r2c * turn.y + (0.0) * turn.x) * reach, exp_scale) * 0.25;
    b_mid += bloom_tap(bounds, uv, px, vec2f(-r2c * turn.x - (0.0) * turn.y, -r2c * turn.y + (0.0) * turn.x) * reach, exp_scale) * 0.25;
    b_mid += bloom_tap(bounds, uv, px, vec2f(0.0 * turn.x - (r2c) * turn.y, 0.0 * turn.y + (r2c) * turn.x) * reach, exp_scale) * 0.25;
    b_mid += bloom_tap(bounds, uv, px, vec2f(0.0 * turn.x - (-r2c) * turn.y, 0.0 * turn.y + (-r2c) * turn.x) * reach, exp_scale) * 0.25;

    let r3c = 9.5;
    let r3d = 6.7;
    var b_wide = bloom_tap(bounds, uv, px, vec2f(r3c * turn.x - (0.0) * turn.y, r3c * turn.y + (0.0) * turn.x) * reach, exp_scale) * 0.125;
    b_wide += bloom_tap(bounds, uv, px, vec2f(-r3c * turn.x - (0.0) * turn.y, -r3c * turn.y + (0.0) * turn.x) * reach, exp_scale) * 0.125;
    b_wide += bloom_tap(bounds, uv, px, vec2f(0.0 * turn.x - (r3c) * turn.y, 0.0 * turn.y + (r3c) * turn.x) * reach, exp_scale) * 0.125;
    b_wide += bloom_tap(bounds, uv, px, vec2f(0.0 * turn.x - (-r3c) * turn.y, 0.0 * turn.y + (-r3c) * turn.x) * reach, exp_scale) * 0.125;
    b_wide += bloom_tap(bounds, uv, px, vec2f(r3d * turn.x - (r3d) * turn.y, r3d * turn.y + (r3d) * turn.x) * reach, exp_scale) * 0.125;
    b_wide += bloom_tap(bounds, uv, px, vec2f(-r3d * turn.x - (r3d) * turn.y, -r3d * turn.y + (r3d) * turn.x) * reach, exp_scale) * 0.125;
    b_wide += bloom_tap(bounds, uv, px, vec2f(r3d * turn.x - (-r3d) * turn.y, r3d * turn.y + (-r3d) * turn.x) * reach, exp_scale) * 0.125;
    b_wide += bloom_tap(bounds, uv, px, vec2f(-r3d * turn.x - (-r3d) * turn.y, -r3d * turn.y + (-r3d) * turn.x) * reach, exp_scale) * 0.125;

    let bloom = b_tight * 0.20 + b_mid * 0.13 + b_wide * 0.075;
    var srgb_col = agx_punchy_srgb(base + bloom);

    // Subtle cinematic edge vignette + pulsing crimson reactor-escape alarm edge.
    let edge = clamp(r2 * 0.55, 0.0, 1.0);
    srgb_col *= 1.0 - edge * 0.10;
    if (finish_u.y > 0.001) {
        let pulse = 0.5 + 0.5 * sin(finish_u.z * 6.5);
        let rim = smoothstep(0.35, 1.0, edge) * finish_u.y * (0.28 + 0.35 * pulse);
        srgb_col = mix(srgb_col, vec3f(0.97, 0.38, 0.28), clamp(rim, 0.0, 0.52));
    }

    // 8-bit Interleaved Gradient Noise dithering in display (sRGB) domain removes dark cavern banding.
    let dither = (ign(in.clip.xy) - 0.5) / 255.0;
    srgb_col = clamp(srgb_col + vec3f(dither), vec3f(0.0), vec3f(1.0));
    return vec4f(pow(srgb_col, vec3f(2.2)), 1.0);
}
