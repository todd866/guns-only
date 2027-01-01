// Space renderer: asteroid rock, moored ship, cascaded vacuum shadows, and tone-mapped output.

struct SpaceUniforms {
    view_proj: mat4x4f,
    eye: vec4f,      // xyz world eye, w time
    sun: vec4f,      // xyz unit toward sun, w exposure
    right: vec4f,
    up: vec4f,
    forward: vec4f,
    ship_pos: vec4f, // xyz moored ship centre relative to eye, w high_detail (1.0 Mac, 0.0 TV/phone)
    ship_att: vec4f, // xyzw ship attitude quaternion
    shadow0: mat4x4f, // world -> cascade 0 shadow clip (near, +-520 m)
    shadow1: mat4x4f, // world -> cascade 1 shadow clip (whole rock, +-2200 m)
    shadow_origin0: vec4f, // xyz world centre of cascade 0, w half-extent
    shadow_origin1: vec4f, // xyz world centre of cascade 1, w half-extent
    jets0: vec4f,          // right, left, up, down thruster intensity 0..1
    jets1: vec4f,          // ahead, back, total, inv_shadow_size (0 if underground)
    lens: vec4f,           // x tan_x, y tan_y, z seed_f, w active lamp count
    gal_n: vec4f,          // xyz real J2000 Galactic North Pole in space world frame
    gal_c: vec4f,          // xyz real J2000 Galactic Centre (Sagittarius)
    gal_e: vec4f,          // xyz real J2000 Galactic l=90 deg (Cygnus)
    viewport: vec4f,       // x w, y h, z 1/w, w 1/h (scene pixels of active pane)
    lamp_pos: array<vec4f, 24>,
    lamp_col: array<vec4f, 24>,
    flood_pos: array<vec4f, 8>,
    flood_axis: array<vec4f, 8>,
    mineral: array<vec4f, 8>,
    work_vp: mat4x4f,
    work_params: vec4f, // lamp number, handoff weight, inverse texture width, headlamp output
    light_bins: array<vec4u,64>,
    spin: vec4f,
}

@group(0) @binding(0) var<uniform> u: SpaceUniforms;
@group(0) @binding(1) var shadow0_tex: texture_depth_2d;
@group(0) @binding(2) var shadow1_tex: texture_depth_2d;
@group(0) @binding(3) var shadow_samp: sampler_comparison;
@group(0) @binding(6) var work_depth: texture_depth_2d;

fn qrot(q: vec4f, v: vec3f) -> vec3f {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// ---- Shadow depth pass ----

struct ShadowPassU {
    light_vp: mat4x4f,
    ship_pos: vec4f,
    ship_att: vec4f,
}

@group(0) @binding(0) var<uniform> su: ShadowPassU;

@vertex fn vs_shadow_rock(
    @location(0) pos: vec3f,
    @location(1) _mat: vec4f,
    @location(2) _normal: vec3f,
    @location(3) _seam: f32,
) -> @builtin(position) vec4f {
    return su.light_vp * vec4f(pos, 1.0);
}

@vertex fn vs_shadow_site(@location(0) pos: vec3f) -> @builtin(position) vec4f {
    return su.light_vp * vec4f(pos, 1.0);
}

@vertex fn vs_shadow_prop(
    @location(0) pos: vec3f,
    @location(1) _normal: vec3f,
    @location(2) _color: vec3f,
    @location(3) _pbr: vec4f,
) -> @builtin(position) vec4f {
    let world = su.ship_pos.xyz + qrot(su.ship_att, pos);
    return su.light_vp * vec4f(world, 1.0);
}

// ---- Shadow sampling: razor-sharp vacuum shadows from rock and ship ----

fn sample_cascade0(uv: vec2f, z: f32, texel: f32) -> f32 {
    let s0 = textureSampleCompareLevel(shadow0_tex, shadow_samp, uv + vec2f(-0.35, -0.35) * texel, z);
    let s1 = textureSampleCompareLevel(shadow0_tex, shadow_samp, uv + vec2f( 0.35, -0.35) * texel, z);
    let s2 = textureSampleCompareLevel(shadow0_tex, shadow_samp, uv + vec2f(-0.35,  0.35) * texel, z);
    let s3 = textureSampleCompareLevel(shadow0_tex, shadow_samp, uv + vec2f( 0.35,  0.35) * texel, z);
    return 0.25 * (s0 + s1 + s2 + s3);
}

fn sample_cascade1(uv: vec2f, z: f32, texel: f32) -> f32 {
    let s0 = textureSampleCompareLevel(shadow1_tex, shadow_samp, uv + vec2f(-0.35, -0.35) * texel, z);
    let s1 = textureSampleCompareLevel(shadow1_tex, shadow_samp, uv + vec2f( 0.35, -0.35) * texel, z);
    let s2 = textureSampleCompareLevel(shadow1_tex, shadow_samp, uv + vec2f(-0.35,  0.35) * texel, z);
    let s3 = textureSampleCompareLevel(shadow1_tex, shadow_samp, uv + vec2f( 0.35,  0.35) * texel, z);
    return 0.25 * (s0 + s1 + s2 + s3);
}

fn sun_visibility(world: vec3f, geom_n: vec3f, ndl: f32) -> f32 {
    let texel = u.jets1.w;
    if (texel <= 0.0 || ndl <= 0.001) {
        return 0.0;
    }
    let slope = clamp(1.0 - ndl, 0.0, 1.0);
    // Cascade 0: near pod/ship/mouth.
    let bias0 = geom_n * (0.45 + 1.1 * slope) + u.sun.xyz * 0.45;
    let c0 = u.shadow0 * vec4f(world + bias0, 1.0);
    let uv0 = vec2f(c0.x * 0.5 + 0.5, 0.5 - c0.y * 0.5);
    let in0 = uv0.x > 0.01 && uv0.x < 0.99 && uv0.y > 0.01 && uv0.y < 0.99 && c0.z > 0.0 && c0.z < 1.0;

    // Cascade 1: whole asteroid.
    let bias1 = geom_n * (1.8 + 4.0 * slope) + u.sun.xyz * 1.6;
    let c1 = u.shadow1 * vec4f(world + bias1, 1.0);
    let uv1 = vec2f(c1.x * 0.5 + 0.5, 0.5 - c1.y * 0.5);
    let in1 = uv1.x > 0.005 && uv1.x < 0.995 && uv1.y > 0.005 && uv1.y < 0.995 && c1.z > 0.0 && c1.z < 1.0;

    if (in0) {
        let v0 = sample_cascade0(uv0, c0.z, texel);
        if (in1 && v0 > 0.001) {
            return min(v0, sample_cascade1(uv1, c1.z, texel));
        }
        return v0;
    }
    if (in1) {
        return sample_cascade1(uv1, c1.z, texel);
    }
    return 1.0;
}

// ---- Procedural 3D noise for rock micro-detail and small embedded stones ----

fn hash31(p: vec3f) -> f32 {
    var q = fract(p * vec3f(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn hash33(p: vec3f) -> vec3f {
    var q = fract(p * vec3f(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

@group(0) @binding(4) var lattice: texture_3d<f32>;
@group(0) @binding(5) var lattice_filter: sampler;

fn vnoise(p: vec3f) -> f32 {
    let f = fract(p);
    let u = f*f*(3.0-2.0*f);
    let cell = (floor(p)+u+0.5)/vec3f(textureDimensions(lattice));
    return textureSampleLevel(lattice,lattice_filter,cell,0.0).r;
}

// Piecewise planar height for broken rock. Each lattice cube contains
// six tetrahedra sharing its body diagonal. Each derivative is the
// difference along one edge of the active tetrahedron. Adjacent cells
// agree on height but can have sharply different surface normals.
fn cleavage(p: vec3f) -> vec4f {
    let i = vec3i(floor(p));
    let mask = vec3i(textureDimensions(lattice))-vec3i(1);
    let f = fract(p);
    let a = textureLoad(lattice,i & mask,0);
    let b = textureLoad(lattice,(i+vec3i(0,0,1)) & mask,0);
    let xy = f.x >= f.y;
    let yz = f.y >= f.z;
    let xz = f.x >= f.z;
    let dx = select(select(b.w-b.z,b.y-b.x,xy),select(a.w-a.z,a.y-a.x,xy),xz);
    let dy = select(select(b.z-b.x,b.w-b.y,xy),select(a.z-a.x,a.w-a.y,xy),yz);
    let dz = select(select(b.x-a.x,b.y-a.y,xz),select(b.z-a.z,b.w-a.w,xz),yz);
    let grad = vec3f(dx,dy,dz);
    return vec4f(a.x+dot(grad,f),grad);
}

fn vnoise_grad(p: vec3f) -> vec4f {
    let i = vec3i(floor(p));
    let mask = vec3i(textureDimensions(lattice))-vec3i(1);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let lo = textureLoad(lattice, i & mask, 0);
    let hi = textureLoad(lattice, (i+vec3i(0,0,1)) & mask, 0);
    let a = lo.x;
    let b = lo.y;
    let c = lo.z;
    let d = lo.w;
    let e = hi.x;
    let f1 = hi.y;
    let g = hi.z;
    let h = hi.w;
    let k0 = a;
    let k1 = b - a;
    let k2 = c - a;
    let k3 = e - a;
    let k4 = a - b - c + d;
    let k5 = a - c - e + g;
    let k6 = a - b - e + f1;
    let k7 = -a + b + c - d + e - f1 - g + h;
    let val = k0 + k1 * u.x + k2 * u.y + k3 * u.z + k4 * u.x * u.y + k5 * u.y * u.z + k6 * u.z * u.x + k7 * u.x * u.y * u.z;
    let dx = du.x * (k1 + k4 * u.y + k6 * u.z + k7 * u.y * u.z);
    let dy = du.y * (k2 + k5 * u.z + k4 * u.x + k7 * u.z * u.x);
    let dz = du.z * (k3 + k6 * u.x + k5 * u.y + k7 * u.x * u.y);
    return vec4f(val, dx, dy, dz);
}

// Single-pass 2x2x2 Worley cobble height + analytical gradient (8 cells x 1 pass instead of 27 cells x 5 passes).
fn stones_grad(p: vec3f) -> vec4f {
    let base = floor(p - 0.5);
    let frac = p - base;
    var best_d2 = 4.0;
    var best_diff = vec3f(0.0);
    for (var dz: i32 = 0; dz <= 1; dz++) {
        for (var dy: i32 = 0; dy <= 1; dy++) {
            for (var dx: i32 = 0; dx <= 1; dx++) {
                let off = vec3f(f32(dx), f32(dy), f32(dz));
                let rnd = hash33(base + off);
                let diff = off + rnd * 0.64 + 0.18 - frac;
                let d2 = dot(diff, diff);
                if (d2 < best_d2) {
                    best_d2 = d2;
                    best_diff = diff;
                }
            }
        }
    }
    let d = sqrt(best_d2);
    if (d >= 0.42) {
        return vec4f(0.0);
    }
    let val = (0.42 - d) * 2.4;
    let g = (best_diff / max(d, 0.02)) * 2.4;
    return vec4f(val, g.x, g.y, g.z);
}

// Multi-scale rock height and analytical gradient in ONE pass (5x fewer noise ops, 17x fewer stone ops).
// `foot` is how many metres one pixel covers along the surface: grain finer than that is left out instead of breaking up.
fn rock_height_and_normal(p: vec3f, n: vec3f, dist: f32, cut: f32, foot: f32) -> vec4f {
    let fade_med = clamp(1.0 - (dist - 180.0) / 900.0, 0.0, 1.0);
    let fade_fine = clamp(1.0 - (dist - 25.0) / 220.0, 0.0, 1.0) * (1.0 - smoothstep(0.14, 0.42, foot));
    let fade_grit = clamp(1.0 - (dist - 6.0) / 60.0, 0.0, 1.0) * (1.0 - smoothstep(0.04, 0.12, foot));
    let warp = vec3f(vnoise(p * 0.025 + 1.7), vnoise(p * 0.025 + 5.3), vnoise(p * 0.025 + 9.1)) * 3.8;
    let q = p + warp;

    let g0 = vnoise_grad(q * 0.042);
    var h = (g0.x - 0.5) * 1.15;
    var grad = g0.yzw * (0.042 * 1.15);

    if (fade_med > 0.01) {
        let g1 = vnoise_grad(q * 0.13);
        let g2 = vnoise_grad(q * 0.29 + 4.1);
        let g3 = vnoise_grad(q * 0.64 + 11.7);
        h += ((g1.x - 0.5) * 0.62 + (g2.x - 0.5) * 0.34 + (g3.x - 0.5) * 0.18) * fade_med;
        grad += (g1.yzw * (0.13 * 0.62) + g2.yzw * (0.29 * 0.34) + g3.yzw * (0.64 * 0.18)) * fade_med;
    }
    if (fade_fine > 0.01) {
        let chips = vnoise_grad(p * 1.8);
        h += (chips.x - 0.5) * 0.22 * fade_fine;
        grad += chips.yzw * (1.8 * 0.22 * fade_fine);
        // Embedded regolith cobbles exist on exterior crust; freshly drilled nickel-iron walls skip Worley altogether.
        let stone_mask = clamp(1.0 - cut * 1.15, 0.0, 1.0);
        if (stone_mask > 0.05) {
            let cluster = smoothstep(0.35, 0.75, vnoise(p * 0.065 + 13.4));
            let big_s = stones_grad(p * 0.36);
            let small_s = stones_grad(p * 1.25);
            let w_big = 0.26 * cluster * stone_mask * fade_fine;
            let w_small = 0.14 * (0.4 + 0.6 * cluster) * stone_mask * fade_fine;
            h += big_s.x * w_big + small_s.x * w_small;
            grad += big_s.yzw * (0.36 * w_big) + small_s.yzw * (1.25 * w_small);
        }
    }
    if (fade_grit > 0.01) {
        let grit = vnoise_grad(p * 6.2);
        h += (grit.x - 0.5) * 0.08 * fade_grit;
        grad += grit.yzw * (6.2 * 0.08 * fade_grit);
    }

    let tang = grad - n * dot(grad, n);
    let strength = clamp(1.0 - (dist - 500.0) / 3600.0, 0.38, 1.0) * 1.05;
    let out_n = normalize(n - tang * strength);
    return vec4f(out_n, h);
}

// ---- GGX Cook-Torrance PBR lighting ----

const PI: f32 = 3.14159265;

// The ringed planet fills half the sky of this small moon, and the light it throws back is what shows
// the side that the sun does not reach: cool, soft, and strongest on what faces it.
fn planet_shine(n: vec3f) -> vec3f {
    let to_planet = vec3f(u.gal_n.w, u.gal_c.w, u.gal_e.w);
    let wrap = 0.5 + 0.5 * dot(n, to_planet);
    return vec3f(0.030, 0.034, 0.042) + vec3f(0.095, 0.150, 0.205) * (wrap * wrap);
}

fn brdf_direct(n: vec3f, v: vec3f, l: vec3f, albedo: vec3f, metallic: f32, roughness: f32) -> vec3f {
    let ndl = max(dot(n, l), 0.0);
    let ndv = max(dot(n, v), 0.001);
    if (ndl <= 0.0) {
        return vec3f(0.0);
    }
    let h = normalize(l + v);
    let ndh = max(dot(n, h), 0.0);
    let vdh = max(dot(v, h), 0.0);

    let a = roughness * roughness;
    let a2 = max(a * a, 0.0004);
    let denom = ndh * ndh * (a2 - 1.0) + 1.0;
    let d = a2 / (PI * denom * denom);

    let k = (roughness + 1.0) * (roughness + 1.0) * 0.125;
    let gv = ndv / (ndv * (1.0 - k) + k);
    let gl = ndl / (ndl * (1.0 - k) + k);
    let g = gv * gl;

    let f0 = mix(vec3f(0.04), albedo, metallic);
    let f = f0 + (vec3f(1.0) - f0) * pow(1.0 - vdh, 5.0);

    let spec = (d * g * f) / max(4.0 * ndv * ndl, 0.001);
    let kd = (vec3f(1.0) - f) * (1.0 - metallic);
    // Slight lunar/regolith opposition brightness on non-metals when illuminated near view axis.
    let diff = kd * albedo / PI;
    return (diff + spec) * ndl;
}

// Twin headlamp beams from the pod (offset left/right below canopy) + thruster glow on nearby surfaces.
fn pod_lights(world: vec3f, n: vec3f, v: vec3f, albedo: vec3f, metallic: f32, roughness: f32) -> vec3f {
    var sum = vec3f(0.0);
    let r = u.right.xyz;
    let up = u.up.xyz;
    let fwd = u.forward.xyz;

    // Two focused headlamp beams (left & right on the 1.5 m pod shell, slight toe-in).
    let lamp_col = vec3f(10.0, 9.6, 9.1)*u.work_params.w;
    for (var side: i32 = 0; side < 2; side++) {
        let s = select(-1.0, 1.0, side == 1);
        let lpos = u.eye.xyz + r * (s * 0.78) - up * 0.28 + fwd * 0.35;
        let ldir = normalize(fwd - r * (s * 0.025) - up * 0.015);
        let to_l = lpos - world;
        let d = length(to_l);
        if (d < 800.0) {
            let l = to_l / max(d, 1e-4);
            let cos_a = dot(-l, ldir);
            // Tight bright twin spotlight cores + softer wide flood cone for 50 m tunnels and 600 m caverns.
            let core = smoothstep(0.90, 0.985, cos_a);
            let flood = smoothstep(0.62, 0.91, cos_a) * 0.26;
            let cone = core + flood;
            if (cone > 0.001) {
                let att = 1.0 / (1.0 + d * d / 1600.0);
                let fade = clamp(1.0 - (d - 560.0) / 240.0, 0.0, 1.0);
                sum += brdf_direct(n, v, l, albedo, metallic, roughness) * lamp_col * (cone * att * fade);
            }
        }
    }

    // Thruster light on whatever rock or hull is near the pod.
    let thrust_total = u.jets1.z;
    if (thrust_total > 0.01) {
        // Weighted direction of active exhaust plumes (opposite to thrust acceleration).
        let plume_dir = -r * (u.jets0.x - u.jets0.y) - up * (u.jets0.z - u.jets0.w) - fwd * (u.jets1.x - u.jets1.y);
        let plen = length(plume_dir);
        let p_off = select(vec3f(0.0), (plume_dir / max(plen, 1e-4)) * 1.1, plen > 0.01);
        let tpos = u.eye.xyz + p_off;
        let to_t = tpos - world;
        let td = length(to_t);
        if (td < 90.0) {
            let tl = to_t / max(td, 1e-4);
            let att = thrust_total / (1.0 + td * td / 42.0);
            let fade = clamp(1.0 - (td - 55.0) / 35.0, 0.0, 1.0);
            let tcol = mix(vec3f(2.4, 5.2, 9.0), vec3f(7.5, 9.2, 11.5), clamp(u.jets1.x, 0.0, 1.0));
            sum += brdf_direct(n, v, tl, albedo, metallic, roughness) * tcol * (att * fade);
        }
    }
    return sum;
}

// Tunnel work lamps and cavern mining rig floodlights / moving beacons.
// The lamp's projection has a 0.5 m near plane. Scale the receiver
// offset with its footprint, then convert metres to perspective depth.
fn work_visibility(world: vec3f) -> f32 {
    let p = u.work_vp * vec4f(world,1.0);
    if (p.w <= 0.5) { return 1.0; }
    let uv = p.xy / p.w * vec2f(0.5,-0.5) + 0.5;
    let texel = u.work_params.z;
    let depth = (p.z - 0.65*texel)/p.w;
    var coverage = textureSampleCompareLevel(work_depth,shadow_samp,uv,depth);
    if (u.ship_pos.w>0.5) {
        let tap = texel*0.88;
        coverage += textureSampleCompareLevel(work_depth,shadow_samp,uv+vec2f(tap,0.),depth);
        coverage += textureSampleCompareLevel(work_depth,shadow_samp,uv+vec2f(-0.5,0.866)*tap,depth);
        coverage += textureSampleCompareLevel(work_depth,shadow_samp,uv+vec2f(-0.5,-0.866)*tap,depth);
        coverage *= 0.25;
    }
    return mix(1.0,coverage,u.work_params.y);
}

// The first eight bits select tenders, the next 24 select point
// lights. Each byte of the fourth lane indexes the mineral deposits.
fn local_candidates(world: vec3f) -> vec2u {
    let cell = vec3u(clamp((world-u.eye.xyz)*0.0625+32.0,vec3f(0.),vec3f(63.)));
    let a = u.light_bins[cell.x];
    let b = u.light_bins[cell.y];
    let c = u.light_bins[cell.z];
    return vec2u(a.x & b.y & c.z, a.w & (b.w>>8u) & (c.w>>16u) & 255u);
}

fn world_lamps(mask: u32, world: vec3f, n: vec3f, v: vec3f, albedo: vec3f, metallic: f32, roughness: f32) -> vec3f {
    var sum = vec3f(0.0);
    // Shielded LED arrays. Only the receiver is lit. There is no atmospheric shaft of light in vacuum.
    var beams = mask & 255u;
    while (beams != 0u) {
        let k = i32(countTrailingZeros(beams));
        beams &= beams-1u;
        let lp = u.flood_pos[k];
        let delta = lp.xyz - world;
        let d2 = dot(delta,delta);
        if (d2 < lp.w*lp.w && dot(delta,n)>0.0) {
            let l = delta * inverseSqrt(max(d2,0.01));
            let beam = u.flood_axis[k];
            let c = dot(-l,beam.xyz);
            let cone = smoothstep(0.74,0.94,c) * (0.45+0.55*smoothstep(0.89,0.997,c));
            if (cone <= 0.0) { continue; }
            var visibility = 1.0;
            if (k == i32(u.work_params.x)) { visibility = work_visibility(world); }
            let lux = visibility * beam.w * cone / (d2 + 16.0) * (1.0-smoothstep(0.5,1.0,d2/(lp.w*lp.w)));
            sum += brdf_direct(n,v,l,albedo,metallic,roughness) * vec3f(0.82,0.92,1.0)*lux;
        }
    }
    var points = mask>>8u;
    while (points != 0u) {
        let i = countTrailingZeros(points);
        points &= points-1u;
        let lp = u.lamp_pos[i];
        let to_l = lp.xyz - world;
        let d2 = dot(to_l, to_l);
        if (d2 < lp.w * lp.w && dot(n, to_l) > 0.0) {
            let d = sqrt(d2);
            let l = to_l / max(d, 1e-4);
            let att = 1.0 / (1.0 + d2 / (lp.w * 1.45));
            let fade = clamp(1.0 - (d - lp.w * 0.65) / (lp.w * 0.35), 0.0, 1.0);
            sum += brdf_direct(n, v, l, albedo, metallic, roughness) * u.lamp_col[i].rgb * (att * fade);
        }
    }
    return sum;
}

// Fast branchless atan approximation (accurate for analytic volumetric integrals, zero transcendental stall).
fn atan_fast(x: f32) -> f32 {
    let ax = abs(x);
    let r = select(1.5707963 - ax / (ax * ax + 0.28), ax / (1.0 + 0.28 * ax * ax), ax <= 1.0);
    return select(-r, r, x >= 0.0);
}

// Closed-form analytic Mie volumetric scattering integral across priority point lamps.
fn volumetric_lamps(world: vec3f, dist: f32, v: vec3f, high_detail: f32) -> vec3f {
    let count = i32(u.lens.w + 0.5);
    if (count <= 0 || dist < 4.0) {
        return vec3f(0.0);
    }
    let ro = u.eye.xyz;
    let rd = -v;
    let max_t = min(dist, 460.0);
    let limit = min(count, select(4, 6, high_detail > 0.5));
    var sum = vec3f(0.0);
    for (var i: i32 = 0; i < 6; i++) {
        if (i >= limit) {
            break;
        }
        let lp = u.lamp_pos[i];
        let to_l = lp.xyz - ro;
        let d_cam2 = dot(to_l, to_l);
        let reach = lp.w * 1.3;
        if (d_cam2 > (max_t + reach) * (max_t + reach)) {
            continue;
        }
        let t_proj = clamp(dot(to_l, rd), 0.0, max_t);
        let closest = ro + rd * t_proj - lp.xyz;
        let h2 = dot(closest, closest);
        if (h2 > reach * reach) {
            continue;
        }
        let s = max(lp.w * 0.14, 3.8);
        let inv_h = inverseSqrt(h2 + s * s);
        let integral = (atan_fast((max_t - t_proj) * inv_h) - atan_fast(-t_proj * inv_h)) * inv_h;
        let win = clamp(1.0 - (h2 / (reach * reach)), 0.0, 1.0);
        sum += u.lamp_col[i].rgb * (integral * win * 0.0042);
    }
    return min(sum, vec3f(0.32));
}

// ---- Asteroid rock ----

struct RockOut {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) mat: vec4f,
}

@vertex fn vs_rock(
    @location(0) pos: vec3f,
    @location(1) mat: vec4f,
    @location(2) normal: vec3f,
    @location(3) _seam: f32,
) -> RockOut {
    let rel = pos - u.eye.xyz;
    return RockOut(u.view_proj * vec4f(rel, 1.0), pos, normalize(normal), mat);
}

@fragment fn fs_rock(in: RockOut) -> @location(0) vec4f {
    let to_eye = u.eye.xyz - in.world;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 1e-4);
    let geom_n = normalize(in.normal);
    let cut = clamp(in.mat.x, 0.0, 1.0);
    let dust_bowl = clamp(in.mat.y, 0.0, 1.0);
    let cavern = clamp(in.mat.z, 0.0, 1.0);
    let far = in.mat.w;

    let high_detail = u.ship_pos.w;
    let foot = max(length(dpdx(in.world)), length(dpdy(in.world)));
    let nh = rock_height_and_normal(in.world, geom_n, dist, cut, foot);
    var n = nh.xyz;
    let h0 = nh.w;
    // Tilt the broken beds away from the lattice axes. Use a coarser
    // joint set to displace the finer one across the fault.
    let turn = mat3x3f(vec3f(-1.,2.,2.),vec3f(2.,-1.,2.),vec3f(2.,2.,-1.))*(1./3.);
    let beds = cleavage(turn*in.world*vec3f(0.037,0.078,0.048));
    let seam_a = cleavage(in.world*0.132 + vec3f(1.,19.,37.) + beds.x*0.52);
    let seam_b = cleavage(turn*in.world*0.39 + seam_a.x*0.46);
    let fracture = seam_a.x-0.49 + (seam_b.x-0.5)*0.22;
    let split = abs(fracture);
    let fissure = (1.-smoothstep(0.002,0.029,split))*(1.-smoothstep(90.,340.,dist));
    let face = (seam_a.yzw + turn*seam_b.yzw*0.65)*sign(fracture);
    let fault = beds.x - 0.46 + (seam_a.x-0.5)*0.12;
    let rim = (1.-smoothstep(0.005,0.047,abs(fault)))*(1.-smoothstep(420.,950.,dist));
    let chip = turn*(beds.yzw*vec3f(0.52,1.,0.68)) + 0.23*seam_a.yzw;
    let relief = (0.33+0.5*fissure)*face + chip*(0.47+0.68*rim)*sign(fault);
    let broken = (1.-0.78*cut)*(1.-0.55*dust_bowl);
    n = normalize(n-(relief-geom_n*dot(geom_n,relief))*(0.48+0.64*broken));
    // Close-range cleavage on higher detail hardware.
    if (high_detail > 0.5 && dist < 140.0) {
        let cf = clamp(1.0 - (dist - 18.0) / 122.0, 0.0, 1.0) * (1.0 - smoothstep(0.24, 0.7, foot));
        let c1 = cleavage(in.world * 0.78 + vec3f(3.7, 9.2, 1.4));
        let c2 = vnoise_grad(in.world * 1.18 + vec3f(12.1, 4.3, 8.6));
        let sg1 = sign(c1.x - 0.5);
        let sg2 = sign(c2.x - 0.5);
        let cgrad = c1.yzw * (sg1 * 0.22) + c2.yzw * (sg2 * 0.14);
        let ctang = cgrad - n * dot(cgrad, n);
        n = normalize(n - ctang * (cf * 0.85));
    }

    // Rotary drill grooves around the haulage tunnel walls (4 m main rings + gentle anti-aliased cutter ribs).
    let cut_clean = smoothstep(0.18, 0.84, cut);
    let tunnel_wall = clamp(cut_clean * (1.0 - cavern), 0.0, 1.0);
    let aa_fine = clamp(1.0 - fwidth(far) * 3.8, 0.0, 1.0);
    let groove_fade = clamp(1.0 - (dist - 18.0) / 110.0, 0.0, 1.0) * aa_fine;
    let groove_big = cos(far * 1.5707963);         // 4 m period matching rock.rs
    let groove_fine = cos(far * 13.09);            // 0.48 m cutter tool striations
    let groove_slope = (-sin(far * 1.5707963) * 0.20 - sin(far * 13.09) * 0.14 * groove_fade) * tunnel_wall;
    // Screen-space derivative of `far` gives the world tangent direction along the tunnel bore.
    let df_dx = dpdx(far);
    let df_dy = dpdy(far);
    let dp_dx = dpdx(in.world);
    let dp_dy = dpdy(in.world);
    let bore_raw = dp_dx * df_dx + dp_dy * df_dy;
    let bore_len = length(bore_raw);
    if (tunnel_wall > 0.02 && bore_len > 1e-5) {
        let bore_t = normalize(bore_raw - n * dot(bore_raw, n));
        n = normalize(n + bore_t * groove_slope * 0.42);
    }

    // Broad geological mineral veins inside caverns (subtle recessed strata, not thin bright cobwebs).
    var crystal = 0.0;
    if (cavern > 0.20) {
        let cwarp = vec3f(vnoise(in.world * 0.010 + 2.1), vnoise(in.world * 0.010 + 8.7), vnoise(in.world * 0.010 + 14.3)) * 22.0;
        let cp = in.world + cwarp;
        let strata = abs(fract(dot(cp, vec3f(0.0045, 0.0065, -0.0035)) + vnoise(cp * 0.018) * 0.28) * 2.0 - 1.0);
        let vein_band = pow(1.0 - strata, 18.0);
        let vein_patch = smoothstep(0.56, 0.86, vnoise(in.world * 0.014 + 31.4));
        crystal = clamp(vein_band * vein_patch * smoothstep(0.25, 0.75, cavern) * 0.22, 0.0, 1.0);
    }

    // ---- Surface materials ----
    let ao = clamp(0.70 + 0.44 * h0, 0.36, 1.12) * (1.0 - mix(0.31, 0.15, cut_clean) * fissure);
    let mottle = vnoise(in.world * 0.016 + 3.1);
    let strata_tone = vnoise(in.world * vec3f(0.008, 0.028, 0.008) + 7.4);
    let streak = vnoise(in.world * 0.065 + vec3f(far * 0.02, 0.0, 0.0));

    // 1. Fractured basalt-iron outer crust: readable warm/cool geological contrast instead of flat muddy grey.
    let crust_dark = vec3f(0.066, 0.065, 0.074);
    let crust_warm = vec3f(0.205, 0.172, 0.143);
    let crust_albedo = mix(crust_dark, crust_warm, clamp(0.60 * mottle + 0.40 * strata_tone, 0.0, 1.0)) * ao;
    let crest_metal = smoothstep(0.66, 0.92, vnoise(in.world * 0.09 + 5.5)) * 0.26;

    // 2. Lighter dusty lunar-grey regolith settled in crater bowls and rim ejecta.
    let dust_pocket = clamp(dust_bowl * 0.78 + smoothstep(0.56, 0.94, 1.0 - ao * 0.85) * 0.24, 0.0, 1.0) * (1.0 - cut_clean);
    // Windless surface. Folded copper bands break through the grey floor along fractured edges.
    let fold = dot(in.world,vec3f(0.19,-0.14,0.11)) + mottle*9.0 + 1.45*streak;
    let strata = abs(sin(fold + 1.8*vnoise(in.world*0.21)));
    let copper = (1.0 - smoothstep(0.015,0.17,strata)) * smoothstep(0.44,0.78,streak);
    let slate = mix(vec3f(0.035,0.048,0.067),vec3f(0.19,0.154,0.118),smoothstep(0.29,0.73,mottle+0.2*streak));
    let dust_albedo = mix(slate,vec3f(0.18,0.121,0.086),copper*0.5)*(0.72+0.5*vnoise(in.world*0.38))*ao;

    // 3. Cut industrial mine rock (tunnel & cavern): richer warm-amber / cool-slate iron-nickel strata.
    let groove_shade = mix(1.0, 0.76 + 0.24 * (0.72 * groove_big + 0.28 * groove_fine * groove_fade), tunnel_wall);
    let iron_band = smoothstep(0.52, 0.86, strata_tone);
    let tunnel_rock = mix(vec3f(0.16, 0.155, 0.165), vec3f(0.35, 0.30, 0.245), streak);
    // A cavern's far wall is told by its shape. Bands of colour as strong as the light on it would pass for smoke.
    let cavern_rock = mix(vec3f(0.205, 0.194, 0.186), vec3f(0.262, 0.222, 0.186), iron_band);
    let cut_albedo = mix(tunnel_rock, cavern_rock, smoothstep(0.15, 0.75, cavern)) * ao * groove_shade;

    // 4. Subtle smoky-quartz mineral ore seams embedded in cavern walls.
    let crystal_albedo = vec3f(0.46, 0.44, 0.40);

    // Blend exterior crust -> crater dust -> cut mine rock -> mineral seams.
    var albedo = mix(crust_albedo, dust_albedo, dust_pocket);
    var metallic = mix(0.16 + crest_metal, 0.02, dust_pocket);
    var roughness = mix(0.84 - crest_metal * 0.22, 0.96, dust_pocket);

    albedo = mix(albedo, cut_albedo, cut_clean);
    let cut_metal = mix(0.42, 0.30, smoothstep(0.15, 0.75, cavern));
    let cut_rough = mix(0.56 + (1.0 - streak) * 0.16, 0.64 + (1.0 - strata_tone) * 0.16, smoothstep(0.15, 0.75, cavern));
    metallic = mix(metallic, cut_metal, cut_clean);
    roughness = mix(roughness, cut_rough, cut_clean);

    albedo = mix(albedo, crystal_albedo, crystal);
    metallic = mix(metallic, 0.22, crystal);
    roughness = mix(roughness, 0.34, crystal);

    // Mineralisation along a fault. The ore position is shared with the beam collision query.
    var trace = vec3f(0.);
    let candidates = local_candidates(in.world);
    var deposits = candidates.y;
    while (deposits != 0u) {
        let i = countTrailingZeros(deposits);
        deposits &= deposits-1u;
        let ore = u.mineral[i];
        let q = in.world-ore.xyz;
        let r2 = dot(q,q);
        if (r2 < 180.) {
            let grade = clamp(i32(ore.w)-1, 0, 4);
            let tint = array<vec3f,5>(vec3f(0.075,0.31,0.57),vec3f(0.86,0.41,0.064),
                vec3f(0.065,0.44,0.27),vec3f(0.74,0.80,0.84),vec3f(0.86,0.18,0.44))[grade];
            let band = dot(q,vec3f(0.51,0.71,-0.32)) + 4.0*(seam_b.x-0.5);
            let lode = abs(band + (vnoise(in.world*1.54)-0.5)*1.05);
            // Branching ribbons broken by host-rock inclusions. Only the exposed
            // metal reflects the work lights. Leave dark gangue between plates.
            let grain = vnoise(in.world*3.8 + seam_a.x*1.7);
            let fork = abs(band*0.84 + (seam_a.x-0.5)*4.6 - 0.75);
            let extent = 1.0-smoothstep(5.0,154.0,r2);
            let flecks = smoothstep(0.28,0.64,grain+0.48*(seam_b.x-0.5));
            let main = 1.0-smoothstep(0.11,0.82+0.6*flecks,lode);
            let branch = 1.0-smoothstep(0.05,0.38,fork);
            let mixin = max(main,branch)*extent*(0.26+0.74*flecks);
            albedo *= 1.0-0.38*extent*(1.0-flecks)*(1.0-smoothstep(0.5,2.5,lode));
            n = normalize(n-0.36*mixin*(face-geom_n*dot(geom_n,face)));
            albedo = mix(albedo,tint,mixin);
            metallic = mix(metallic,0.83,mixin);
            roughness = mix(roughness,0.24,mixin);
            trace += tint*mixin*0.023;
        }
    }

    let oxide = smoothstep(0.30,0.78,0.6*seam_a.x+0.4*seam_b.x);
    let ground = mix(vec3f(0.76,0.75,0.73),vec3f(1.24,1.16,1.06),oxide);
    albedo *= (1.-mix(0.56,0.22,cut_clean)*rim*rim)*(0.70+0.58*beds.x)*mix(vec3f(1.),ground,broken);
    // ---- Direct sun with sharp vacuum shadow ----
    if (in.mat.y < 0.) {
        // The base is occluded by its supporting triangle. Keep the planes
        // of a broken rock legible even in the tender's broad white beam.
        let edge = smoothstep(0.0,0.30,-1.0-in.mat.y);
        albedo *= mix(vec3f(0.22,0.23,0.26),vec3f(1.25,1.32,1.44),edge);
        n = normalize(mix(geom_n,n,0.38));
    }
    let l = normalize(u.sun.xyz);
    let geom_ndl = max(dot(geom_n, l), 0.0);
    let vis = sun_visibility(in.world, geom_n, geom_ndl);
    let sun_mask = vis * smoothstep(0.0, 0.04, geom_ndl);
    let sun_col = vec3f(5.4, 5.25, 4.95);
    var light = brdf_direct(n, v, l, albedo, metallic, roughness) * sun_col * sun_mask + trace;

    // Pod twin headlamps + nearby thruster glow + tunnel work lamps + cavern rig lights.
    let pod_lit = pod_lights(in.world, n, v, albedo, metallic, roughness);
    let lamp_lit = world_lamps(candidates.x,in.world, n, v, albedo, metallic, roughness);
    light += pod_lit + lamp_lit;
    if (crystal > 0.05) {
        light += crystal_albedo * crystal * (length(pod_lit + lamp_lit) * 0.20);
    }
    // View-dependent metallic pyrite / mica micro-glints under sweeping headlamps and sun (high detail).
    if (high_detail > 0.5 && dist < 130.0) {
        let local_l = length(pod_lit + lamp_lit) + sun_mask * 2.2;
        if (local_l > 0.06) {
            let gf = clamp(1.0 - (dist - 14.0) / 116.0, 0.0, 1.0);
            let sp_rnd = hash33(floor(in.world * 4.8));
            let sp_on = smoothstep(0.915, 0.992, sp_rnd.x);
            let sp_n = normalize(n + (sp_rnd - 0.5) * 0.72);
            let sp_h = normalize(v + normalize(u.forward.xyz * 0.85 + l * 0.15));
            let glint = pow(max(dot(sp_n, sp_h), 0.0), 56.0) * sp_on * gf * min(local_l, 3.0);
            let glint_col = mix(vec3f(0.95, 0.82, 0.52), vec3f(0.76, 0.88, 1.0), sp_rnd.y);
            light += glint_col * (glint * mix(0.28, 0.62, cut_clean));
        }
    }

    // Ambient bounce: crisp dark vacuum shadows outside; readable 3D hemispherical bounce + depth cues underground.
    let exterior = 1.0 - cut_clean;
    let radial = normalize(in.world + vec3f(1e-4));
    let sun_side = 0.20 + 0.80 * max(dot(radial, l), 0.0);
    let star_fill = planet_shine(n) * exterior;
    let rock_bounce = vec3f(0.022, 0.021, 0.022) * max(0.0, dot(geom_n, radial)) * exterior * sun_side;
    // Underground hemispherical bounce (strong warm/cool directional contrast + crevice AO so 3D cavern crags pop).
    let key_dir = normalize(vec3f(0.45, 0.72, 0.52));
    let key_wrap = clamp(dot(n, key_dir) * 0.5 + 0.5, 0.0, 1.0);
    let hemi = 0.5 + 0.5 * dot(n, vec3f(0.0, 1.0, 0.0));
    let cave_hemi = (mix(vec3f(0.010, 0.011, 0.014), vec3f(0.225, 0.204, 0.180), key_wrap * key_wrap * key_wrap)
        + mix(vec3f(0.042, 0.030, 0.022), vec3f(0.026, 0.028, 0.032), hemi)) * cut_clean * ao;
    let diff_col = albedo * (1.0 - metallic * 0.65);
    light += diff_col * (star_fill + rock_bounce) + albedo * cave_hemi;

    // Metallic rim glint from starlight & cavern bounce so rock silhouettes separate cleanly from deeper walls.
    let fres = pow(1.0 - max(dot(n, v), 0.0), 3.5);
    light += albedo * fres * (star_fill * 1.5 + cave_hemi * 0.75);

    // Subtle volumetric depth fog inside cut tunnels and caverns only: separates near (40 m) from far walls (350 m)
    // without washing out sculptural rock relief, plus closed-form analytic Mie volumetric lamp halos.
    if (cut_clean > 0.10) {
        let fog_w = smoothstep(0.10, 0.65, cut_clean);
        let fog_d = 1.0 - exp(-dist / mix(420.0, 680.0, cavern));
        let lamp_scatter = clamp(length(lamp_lit) * 0.016 + length(pod_lit) * 0.014, 0.0, 0.45);
        let fog_col = mix(
            mix(vec3f(0.014, 0.012, 0.012), vec3f(0.016, 0.015, 0.014), smoothstep(0.15, 0.75, cavern)),
            vec3f(0.048, 0.036, 0.026),
            lamp_scatter,
        );
        light = mix(light, fog_col, clamp(fog_d * 0.18 * fog_w, 0.0, 0.20));
        if (high_detail > 0.5 || cut_clean > 0.22) {
            light += volumetric_lamps(in.world, dist, v, high_detail) * fog_w;
        }
    } else if (high_detail > 0.5 && dist > 8.0 && dist < 380.0) {
        light += volumetric_lamps(in.world, dist, v, high_detail) * 0.14;
    }

    return vec4f(light, 1.0);
}

// ---- Moored ship and solid props ----

struct PropOut {
    @builtin(position) clip: vec4f,
    @location(0) normal: vec3f,
    @location(1) color: vec3f,
    @location(2) pbr: vec4f,
    @location(3) rel: vec3f,
    @location(4) world: vec3f,
    @location(5) local_pos: vec3f,
}

@vertex fn vs_prop(
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) pbr: vec4f,
) -> PropOut {
    let rel = u.ship_pos.xyz + qrot(u.ship_att, pos);
    let world = u.eye.xyz + rel;
    let n = normalize(qrot(u.ship_att, normal));
    return PropOut(u.view_proj * vec4f(rel, 1.0), n, color, pbr, rel, world, pos);
}

// Analytical environment reflection for bare stainless steel: reflects the asteroid rock, stars, galaxy and sun.
fn space_env(world: vec3f, refl: vec3f, sun: vec3f, roughness: f32) -> vec3f {
    // Ray-sphere intersection against the ~1.25 km asteroid centred at the origin.
    let b = dot(world, refl);
    let r_rock = 1280.0;
    let c = dot(world, world) - r_rock * r_rock;
    let disc = b * b - c;
    var env = vec3f(0.004, 0.005, 0.008);
    if (disc > 0.0 && -b > 0.0) {
        let t = max(-b - sqrt(disc), 0.0);
        let hit = world + refl * t;
        let hn = normalize(hit);
        let lit = max(dot(hn, sun), 0.0);
        // Reflected charcoal rock face: crisp dark silhouette on night side, subtle warm-grey sheen on sunlit side.
        let m = 0.72 + 0.56 * vnoise(hit * 0.006);
        env = vec3f(0.006, 0.006, 0.008) + vec3f(0.11, 0.11, 0.115) * (lit * m);
    } else {
        // Subtle galactic band + rare bright star glints mirrored on polished stainless skin.
        let lat = dot(refl, u.gal_n.xyz);
        let band = exp(-lat * lat * 16.0);
        env += vec3f(0.014, 0.017, 0.024) * band;
        let glint = smoothstep(0.985, 1.0, hash31(floor(refl * 36.0))) * (1.0 - roughness);
        env += vec3f(0.55, 0.62, 0.78) * glint;
    }
    // Crisp solar reflection corona on curved bare steel.
    let sdot = max(dot(refl, sun), 0.0);
    let sharp = mix(420.0, 28.0, roughness);
    env += vec3f(1.0, 0.98, 0.94) * (pow(sdot, sharp) * mix(5.5, 0.6, roughness));
    return env;
}

@fragment fn fs_prop(in: PropOut) -> @location(0) vec4f {
    var n = normalize(in.normal);
    let l = normalize(u.sun.xyz);
    let v = normalize(-in.rel);
    var albedo = in.color;
    let metallic = in.pbr.x;
    var roughness = max(in.pbr.y, 0.08);
    let emissive = in.pbr.z;
    let tag = in.pbr.w;

    // Bare 304L stainless steel barrel sheets: crisp dark circumferential weld lines and subtle cold-rolled sheen.
    if (tag > 0.5) {
        let weld = smoothstep(0.988, 1.0, abs(cos(in.local_pos.z * 1.745)));
        let grain = vnoise(in.local_pos * vec3f(2.2, 2.2, 0.5)) - 0.5;
        albedo *= 1.0 - weld * 0.34 + grain * 0.04;
        roughness = clamp(roughness + weld * 0.09 + grain * 0.03, 0.08, 0.35);
    }

    let ndl = max(dot(n, l), 0.0);
    let vis = sun_visibility(in.world, n, ndl);
    let sun_col = vec3f(5.8, 5.7, 5.5);
    var light = brdf_direct(n, v, l, albedo, metallic, roughness) * sun_col * vis;

    // Bare steel environment reflection of the rock, sun and stars.
    let ndv = max(dot(n, v), 0.001);
    let f0 = mix(vec3f(0.04), albedo, metallic);
    let fres = f0 + (max(vec3f(1.0 - roughness), f0) - f0) * pow(1.0 - ndv, 5.0);
    let refl = reflect(-v, n);
    let env = space_env(in.world, refl, l, roughness);
    // Faint sunlit rock bounce on diffuse/non-metal parts (tiles, bay interior).
    let to_rock = normalize(-in.world);
    let rock_diff = max(dot(n, to_rock), 0.0) * vec3f(0.032, 0.032, 0.035);
    light += albedo * (1.0 - metallic) * (rock_diff + planet_shine(n)) + env * fres;

    // Warm interior payload bay work lamps lighting the open bay walls, floor, trusses and open doors.
    let bay_center = vec3f(0.0, 2.2, 5.85);
    let to_bay = bay_center - in.local_pos;
    let bd = length(to_bay);
    if (bd < 13.0 && in.local_pos.y > -1.4 && in.local_pos.z > -2.5 && in.local_pos.z < 14.5) {
        let bl_local = to_bay / max(bd, 1e-4);
        let bl_world = normalize(qrot(u.ship_att, bl_local));
        let att = 1.0 / (1.0 + bd * bd / 14.0);
        let fade = clamp(1.0 - (bd - 8.5) / 4.5, 0.0, 1.0);
        light += brdf_direct(n, v, bl_world, albedo, metallic, roughness) * vec3f(7.5, 6.6, 5.2) * (att * fade);
    }

    // Pod twin headlamps + thruster glow.
    light += pod_lights(in.world, n, v, albedo, metallic, roughness);
    // Emissive lamps, viewport cabin glow and navigation beacons.
    light += albedo * emissive;
    return vec4f(light, 1.0);
}

// ---- World-space props (tunnel work lamps, cavern mining rigs) & drifting rock/ice chips ----

@vertex fn vs_world_prop(
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) pbr: vec4f,
) -> PropOut {
    let rel = pos - u.eye.xyz;
    return PropOut(u.view_proj * vec4f(rel, 1.0), normalize(normal), color, pbr, rel, pos, pos);
}

fn qmul(a: vec4f, b: vec4f) -> vec4f {
    return vec4f(
        a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
        a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
        a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
    );
}

@vertex fn vs_chip(
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) _color: vec3f,
    @location(3) _pbr: vec4f,
    @location(4) base_pos: vec4f,
    @location(5) drift: vec4f,
    @location(6) spin: vec4f,
    @location(7) init_q: vec4f,
) -> PropOut {
    let t = u.eye.w;
    // Slow periodic drift so chips gently float near the mouth and cavern forever without flying off.
    let offset = vec3f(sin(t * 0.14 + base_pos.x), cos(t * 0.11 + base_pos.y), sin(t * 0.13 + base_pos.z)) * drift.xyz * 8.0;
    let center = base_pos.xyz + offset;
    let half_a = spin.w * t * 0.5;
    let dq = vec4f(spin.xyz * sin(half_a), cos(half_a));
    let q = normalize(qmul(dq, init_q));
    let world = center + qrot(q, pos * base_pos.w);
    let rel = world - u.eye.xyz;
    let n = normalize(qrot(q, normal));
    let is_ice = drift.w;
    // Dark charcoal-metallic rock shards vs pale glistening crystalline ice chips.
    let col = mix(vec3f(0.055, 0.058, 0.064), vec3f(0.76, 0.88, 0.96), is_ice);
    let pbr = mix(vec4f(0.35, 0.72, 0.0, 0.0), vec4f(0.12, 0.14, 0.0, 2.0), is_ice);
    return PropOut(u.view_proj * vec4f(rel, 1.0), n, col, pbr, rel, world, pos);
}

// Analytic cavern + deep-space IBL for machined metals, crystals, pods, rigs and portal bulkheads.
fn cavern_env(world: vec3f, refl: vec3f, sun: vec3f, roughness: f32, high_detail: f32) -> vec3f {
    let r_len = length(world);
    let cave_w = 1.0 - smoothstep(1060.0, 1280.0, r_len);
    var env = space_env(world, refl, sun, roughness);
    if (cave_w > 0.01) {
        let up_y = refl.y * 0.5 + 0.5;
        let cave_amb = mix(vec3f(0.055, 0.038, 0.026), vec3f(0.032, 0.058, 0.088), up_y);
        // Subtle industrial overhead light-strip band reflections.
        let strip = pow(max(abs(refl.y), 0.0), mix(18.0, 4.0, roughness)) * (0.5 + 0.5 * vnoise(refl * 3.2));
        var lamps_ibl = vec3f(0.0);
        if (high_detail > 0.5) {
            let count = min(i32(u.lens.w + 0.5), 3);
            for (var i: i32 = 0; i < 3; i++) {
                if (i >= count) {
                    break;
                }
                let lp = u.lamp_pos[i];
                let to_l = lp.xyz - world;
                let d2 = dot(to_l, to_l);
                if (d2 < lp.w * lp.w * 1.8 && d2 > 0.25) {
                    let dir_l = to_l * inverseSqrt(d2);
                    let lobe = pow(max(dot(refl, dir_l), 0.0), mix(52.0, 6.0, roughness));
                    let att = 1.0 / (1.0 + d2 / (lp.w * 2.2));
                    lamps_ibl += u.lamp_col[i].rgb * (lobe * att * 0.16);
                }
            }
        }
        let cave_col = cave_amb + vec3f(0.10, 0.13, 0.17) * strip + min(lamps_ibl, vec3f(2.2));
        env = mix(env, cave_col, cave_w);
    }
    return env;
}

// Laminated, anti-glare pressure panes. Premultiplied specular is an
// addition to the transmitted scene, even at normal incidence.
@fragment fn fs_glass(in: PropOut) -> @location(0) vec4f {
    let n = normalize(in.normal);
    let v = -normalize(in.rel);
    let r = reflect(-v,n);
    let sun = normalize(u.sun.xyz);
    let fresnel = 0.069 + 0.91*pow(1.-clamp(dot(v,n),0.,1.),5.);
    let env = cavern_env(in.world,r,sun,0.09,u.ship_pos.w);
    let horizon = dot(r,normalize(in.world));
    let ground = (1.-smoothstep(-0.06,0.01,horizon))*vec3f(0.42,0.32,0.21);
    let rim = vec3f(0.1,0.19,0.25)*exp(-abs(horizon)*27.);
    let glint = 5.*pow(max(0.,dot(sun,r)),380.)*sun_visibility(in.world,n,dot(n,sun));
    let spec = (env+ground+glint+vec3f(0.012,0.046,0.098))*fresnel;
    return vec4f(spec+rim+vec3f(0.001,0.006,0.009),0.40+0.60*fresnel);
}

@fragment fn fs_world_prop(in: PropOut) -> @location(0) vec4f {
    if (in.pbr.w == -5.) {
        return vec4f(in.color*in.pbr.z,1.);
    }
    // A short-lived, venting plume. PBR carries radius, age and tint for
    // this material. Sample in the local expanding frame so knots advect.
    if in.pbr.w < -6.5 {
        let age = in.pbr.y;
        let axis = normalize(in.rel);
        let offset = (in.world-in.color)/in.pbr.x;
        let cross_section = offset-axis*dot(offset,axis);
        if dot(cross_section,cross_section) > 1.0 { discard; }
        var energy = 0.0;
        for (var i=0; i<9; i++) {
            let p = cross_section+axis*(f32(i)*0.2-0.8);
            let q = p*3.3+fract(in.color*0.027)*11.0;
            let clouds = vnoise(q+age*1.6)+0.48*vnoise(q*2.65-age*3.4)+0.23*vnoise(q*6.7);
            let density = max(0.0,0.71-length(p)+(clouds-0.86)*0.86-age*0.88);
            energy += density*density;
        }
        let heat = energy*max(0.0,1.0-age/0.74);
        if heat < 0.018 { discard; }
        let glow = vec3f(1.0,0.084+0.31*in.pbr.z,0.019)*heat*3.2+
                   vec3f(1.0,0.89,0.68)*heat*heat*heat*1.8;
        return vec4f(glow,1.0);
    }
    var n = normalize(in.normal);
    let l = normalize(u.sun.xyz);
    let dist = length(in.rel);
    let v = -in.rel / max(dist, 1e-4);
    var albedo = in.color;
    var metallic = in.pbr.x;
    var roughness = max(in.pbr.y, 0.06);
    var emissive = in.pbr.z;
    let tag = in.pbr.w;
    let high_detail = u.ship_pos.w;

    let is_steel = tag < 1.5 && emissive < 0.1;
    let is_ice = tag >= 1.5 && tag < 2.5;
    let is_crystal = tag >= 2.5 && tag < 3.5;

    // Tri-planar machined hull seams & brushed metal grain on bare steel rigs, pods, pylons & bulkheads.
    if (tag > 6.5) {
        // Vehicle UVs use the unposed hull coordinates, including during rolls.
        let q = in.pbr.xyz;
        let glass = tag > 8.5 && tag < 9.5;
        metallic = select(0.29,0.78,tag < 7.5);
        roughness = select(0.49,0.354,tag < 7.5);
        emissive = 0.;
        if (glass) {
            roughness = 0.087;
            metallic = 0.12;
        } else if (tag > 9.5) {
            roughness = 0.81;
            metallic = 0.04;
        } else {
            // Hull-space derivatives recover the visible panel plane even
            // while a craft banks. Fade the kerf and fasteners by footprint.
            let local_n = abs(cross(dpdx(q),dpdy(q)));
            let face = select(select(q.xy,q.xz,local_n.y>local_n.z),q.zy,local_n.x>max(local_n.y,local_n.z));
            let grid = (face+vec2f(0.11,0.077))*vec2f(1.27,2.02);
            let tile = floor(grid);
            let uv = 0.5-abs(fract(grid)-0.5);
            let fw = clamp(fwidth(grid),vec2f(0.0001),vec2f(1.));
            let seam2 = (1.-smoothstep(vec2f(0.002),0.011+fw,uv))*min(vec2f(1.),0.02/fw);
            let seam = max(seam2.x,seam2.y);
            let bolt = (1.-smoothstep(0.012,0.019+fw.y,length((uv-vec2f(0.044,0.066))*vec2f(1.55,1.))))*min(1.,0.016/fw.y);
            let sheet = hash31(vec3f(tile,5.));
            let wear = vnoise(q*vec3f(12.,14.,3.));
            let grain = vnoise(q*vec3f(97.,127.,19.));
            let chip = smoothstep(0.71,0.89,grain*0.51+wear*0.49+0.14*seam);
            let patina = mix(0.82,1.03,sheet)*(0.71+0.39*wear+0.15*grain);
            albedo = mix(albedo,vec3f(0.21,0.2,0.185),chip)*patina*(1.-0.73*seam-0.67*bolt);
            roughness += 0.086*(grain-0.5)+0.12*seam+0.1*(sheet-0.5);
            // A rolled lip at each joint catches low-angle highlights.
            let slope = max(vec2f(0.),1.-abs(uv-0.016)*70.)*min(vec2f(1.),0.017/fw);
            let edge = max(slope.x,slope.y);
            let du = dpdx(in.rel);
            let dv = dpdy(in.rel);
            let gx = cross(dv,n);
            let gy = cross(n,du);
            let det = dot(gx,du);
            let h = 0.0021*edge-0.003*seam-0.0026*bolt+0.00012*grain;
            let bump = (gx*dpdx(h)+gy*dpdy(h))*sign(det)/max(abs(det),0.0000001);
            n = normalize(n-bump);
        }
    } else if (tag > 4.5) {
        let q = in.pbr.xyz;
        let cut = vnoise_grad(q*4.7);
        let grit = vnoise_grad(q*19.1);
        let fold = q.y + 0.18*q.x-0.21*q.z+(cut.x-0.5)*0.38+(grit.x-0.5)*0.12;
        let stripe = min(abs(fold+0.12),abs(fold-0.26)*2.4);
        let waste = tag > 5.5;
        let grade = select((1.0-smoothstep(0.032,0.14,stripe))*smoothstep(0.15,0.46,grit.x),0.,waste);
        let matrix = vec3f(0.095,0.079,0.066)*(0.36+0.82*cut.x+0.52*grit.x);
        albedo = mix(matrix,in.color*vec3f(0.87,0.81,0.75),grade);
        metallic = mix(0.13,0.86,grade);
        roughness = mix(0.81,0.25,grade);
        let heat = select(0.,in.color.x,waste);
        albedo += vec3f(0.65,0.12,0.012)*heat;
        emissive = 0.066*grade + 1.7*heat;
        // Derive the bump basis from the moving facet instead of world axes.
        let du = dpdx(in.rel);
        let dv = dpdy(in.rel);
        let h = 0.034*cut.x + 0.013*grit.x + 0.014*grade;
        let gx = cross(dv,n);
        let gy = cross(n,du);
        let det = dot(gx,du);
        let slope = (gx*dpdx(h)+gy*dpdy(h))*sign(det)/max(abs(det),0.0000001);
        n = normalize(n-slope);
    } else if (is_steel) {
        let fp = abs(fract(in.local_pos * 0.34) - 0.5);
        let fw = fwidth(in.local_pos * 0.34);
        let edge_m = smoothstep(0.475 - fw.x * 0.7, 0.495, fp.x)
                   + smoothstep(0.475 - fw.y * 0.7, 0.495, fp.y)
                   + smoothstep(0.475 - fw.z * 0.7, 0.495, fp.z);
        let seam = clamp(edge_m, 0.0, 1.0);
        let seam_fade = clamp(1.0 - (dist - 40.0) / 360.0, 0.0, 1.0);
        let grain = vnoise(in.local_pos * vec3f(3.6, 0.8, 3.6)) - 0.5;
        let pits = vnoise(in.local_pos*2.6 + 7.0);
        let dust = vnoise(in.local_pos*0.32 + 14.4);
        let wear = smoothstep(0.69,0.94,0.6*pits+0.54*dust);
        albedo = mix(albedo,vec3f(0.085,0.081,0.072),wear*0.86);
        albedo *= 0.80 + 0.28*dust - seam*0.55*seam_fade + grain*0.12;
        roughness = clamp(roughness + seam * 0.08 * seam_fade + grain * 0.04, 0.08, 0.55);
    }

    let ndl = max(dot(n, l), 0.0);
    let vis = sun_visibility(in.world, n, ndl);
    let sun_col = vec3f(5.8, 5.7, 5.5);
    var light = brdf_direct(n, v, l, albedo, metallic, roughness) * sun_col * vis;
    let pod_lit = pod_lights(in.world, n, v, albedo, metallic, roughness);
    let lamp_lit = world_lamps(local_candidates(in.world).x,in.world, n, v, albedo, metallic, roughness);
    // Automatic close-range dimming on retroreflective vehicle finishes.
    // The wide beam for distant rock faces otherwise clips nearby paint.
    if (tag > 6.5) {
        light += pod_lit*(0.021+0.43*smoothstep(14.,110.,dist)) + lamp_lit*0.58;
    } else {
        light += pod_lit + lamp_lit;
    }

    // Directional warm/cool cavern hemispherical bounce so undersides & backsides always hold 3D form.
    let cave_w = 1.0 - smoothstep(1060.0, 1280.0, length(in.world));
    let hemi = 0.5 + 0.5 * n.y;
    let cave_bounce = mix(vec3f(0.036, 0.025, 0.017), vec3f(0.024, 0.040, 0.062), hemi) * cave_w;
    light += albedo * (1.0 - metallic * 0.55) * (planet_shine(n) * (1.0 - cave_w) + vec3f(0.010, 0.011, 0.014) + cave_bounce * 1.45);

    // Analytic cavern+space Fresnel IBL reflections.
    let ndv = max(dot(n, v), 0.001);
    let f0 = mix(vec3f(0.04), albedo, metallic);
    let fres_schlick = f0 + (max(vec3f(1.0 - roughness), f0) - f0) * pow(1.0 - ndv, 5.0);
    let refl = reflect(-v, n);
    if (tag > 6.5) {
        let env = cavern_env(in.world,refl,l,roughness,high_detail);
        let grazing = pow(1.-clamp(ndv,0.,1.),3.);
        let window = tag > 8.5 && tag < 9.5;
        let horizon = smoothstep(-0.07,0.04,dot(refl,normalize(in.world)));
        let reflection = mix(vec3f(0.32,0.21,0.12),vec3f(0.015,0.023,0.05),horizon);
        light += (env+reflection)*fres_schlick + vec3f(0.072,0.11,0.16)*grazing*(1.-roughness);
        if (window) {
            let polar = abs(dot(refl,normalize(in.world)));
            light = light*0.38 + vec3f(0.068,0.14,0.21)*exp(-polar*16.);
        }
        light += albedo*mix(vec3f(0.031,0.023,0.019),vec3f(0.049,0.072,0.105),hemi);
    } else if (tag > 4.5) {
        light += cavern_env(in.world,refl,l,roughness,high_detail)*fres_schlick*0.94;
    } else if (tag >= 3.5) {
        // Pod-local finish keeps machining marks locked to the tool under roll and translation.
        let local = vec3f(dot(in.rel,u.right.xyz),dot(in.rel,u.up.xyz),dot(in.rel,u.forward.xyz));
        let brush = vnoise(local*vec3f(540.,540.,18.));
        let wear = smoothstep(0.57,0.92,vnoise(local*52.0));
        let reflected = cavern_env(in.world,refl,l,roughness,high_detail);
        // The narrow cabin inspection strips are fixed to the canopy frame.
        // Grazing reflections pick out the machined radius of the boom collars.
        let across = abs(dot(refl,u.right.xyz));
        let above = dot(refl,u.up.xyz);
        let width = 0.035+roughness*0.28;
        let strip = exp(-pow(abs(above-0.63)/width,2.0))*smoothstep(0.12,0.52,across);
        let sill = exp(-pow(abs(across-0.92)/width,2.0))*smoothstep(-0.2,0.25,above);
        let bay = vec3f(0.86,0.91,0.98)*strip + vec3f(0.68,0.49,0.36)*sill;
        let soot = smoothstep(0.98,1.57,local.z);
        light += (reflected*0.7 + bay*(1.0-roughness)*1.8)*fres_schlick;
        light += albedo*vec3f(0.13,0.15,0.17)*(0.38+0.62*ndv);
        light *= (0.78+0.37*brush-0.40*wear)*(1.0-0.36*soot);
    } else if (is_steel) {
        let env = cavern_env(in.world, refl, l, roughness, high_detail);
        light += env * fres_schlick * 1.15;
    } else if (is_ice) {
        let fres = pow(1.0 - ndv, 4.0);
        light += albedo * fres * 0.34;
    } else if (is_crystal) {
        // Refractive crystal geodes, ore gems, reactor core & key cores: backlit subsurface + internal caustics + diamond rim.
        let env = cavern_env(in.world, refl, l, roughness, high_detail);
        let rim = pow(1.0 - ndv, 2.8);
        let back_sun = pow(max(dot(v, -l), 0.0), 2.5) * vis;
        let caustic = 0.55 + 0.45 * vnoise(in.local_pos * 2.6 + vec3f(u.eye.w * 0.28, -u.eye.w * 0.19, u.eye.w * 0.14));
        let inner_energy = 0.38 + length(pod_lit + lamp_lit) * 0.22 + back_sun * 0.9;
        let sss_col = mix(albedo, vec3f(1.0, 0.98, 0.95), 0.08);
        light += sss_col * (caustic * inner_energy * 0.54 + rim * 0.52) + env * fres_schlick * 1.35;
    }

    if tag > 6.5 {
        let contact = clamp((tag-round(tag))/0.375,0.,1.);
        light *= 1.-0.86*contact;
    }
    // Subtle analytic volumetric halo over cavern props (high detail only to keep TV fast).
    if (high_detail > 0.5 && cave_w > 0.05 && dist > 6.0) {
        light += volumetric_lamps(in.world, dist, v, high_detail) * (cave_w * 0.45);
    }

    light += albedo * emissive;
    return vec4f(light, 1.0);
}

// ---- Deep-space sky: real J2000 Milky Way band, terrible white Sun, and Yale BSC5 catalogue stars ----

struct SkyOut {
    @builtin(position) clip: vec4f,
    @location(0) ndc: vec2f,
}

@vertex fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let x = f32((i & 1u) << 2u) - 1.0;
    let y = f32((i & 2u) << 1u) - 1.0;
    // Reversed-Z depth == 0.0 is infinity (behind all solid geometry).
    return SkyOut(vec4f(x, y, 0.0, 1.0), vec2f(x, y));
}

// Ice and dust occupy two thin belts in the equatorial plane. Radii
// are in planet units. The same gaps transmit daylight and starlight.
fn belt_opacity(radius:f32) -> f32 {
    let inner = smoothstep(1.18,1.38,radius)*(1.-smoothstep(1.52,1.57,radius));
    let outer = smoothstep(1.588,1.606,radius)*(1.-smoothstep(1.73,1.77,radius));
    let gap = 1.-0.68*(1.-smoothstep(0.004,0.018,abs(radius-1.685)));
    return (0.43*inner+0.23*outer)*gap;
}

// Only used when the sightline intersects the planet's neighbourhood.
// Signed depth distinguishes the near ring from the arc behind the limb.
fn belt_depth(dir:vec3f, pole:vec3f) -> f32 {
    let slope = dot(dir,u.spin.xyz);
    if (abs(slope)<0.0001) { return -1.; }
    return dot(pole,u.spin.xyz)/(0.24*slope);
}

@fragment fn fs_sky(in: SkyOut) -> @location(0) vec4f {
    let raw = u.forward.xyz + u.right.xyz * (in.ndc.x * u.lens.x) + u.up.xyz * (in.ndc.y * u.lens.y);
    let dir = normalize(raw);

    // Real J2000 Galactic coordinates aligned to the Yale BSC5 celestial sphere.
    let lat = dot(dir, u.gal_n.xyz);
    let lon_c = dot(dir, u.gal_c.xyz);
    let lon_e = dot(dir, u.gal_e.xyz);
    let gdir = vec3f(lon_c, lat, lon_e);

    // Faint Milky Way band: unresolved star-cloud glow strongest toward the Sagittarius Galactic Centre,
    // split along the midplane by the dark Great Rift interstellar dust lane.
    let band_wide = exp(-lat * lat * 14.0);
    let band_spine = exp(-lat * lat * 55.0);
    let core_glow = pow(max(lon_c, 0.0), 2.5);
    let bulge = exp(-(lat * lat * 18.0 + lon_e * lon_e * 6.5)) * smoothstep(0.0, 0.65, lon_c);

    let n1 = vnoise(gdir * 4.5 + vec3f(1.3, 2.7, 4.1));
    let n2 = vnoise(gdir * 11.0 + vec3f(6.4, 1.9, 8.2));
    let n3 = vnoise(gdir * 24.0 + vec3f(3.1, 7.5, 2.3));
    let cloud = (0.48 + 0.52 * n1) * (0.58 + 0.42 * n2);

    // Great Rift dark dust lane running along the Galactic equator (strongest from Cygnus through Sagittarius).
    let rift_n = vnoise(gdir * 6.8 + vec3f(11.2, 3.6, 5.4)) * 0.60 + n3 * 0.40;
    let rift_lon = 0.55 + 0.45 * smoothstep(-0.4, 0.7, lon_c + lon_e * 0.5);
    let rift = smoothstep(0.36, 0.66, rift_n) * exp(-lat * lat * 180.0) * rift_lon;

    let arm_col = vec3f(0.0028, 0.0034, 0.0048);
    let core_col = vec3f(0.0068, 0.0060, 0.0052);
    let gal_col = mix(arm_col, core_col, clamp(core_glow * 0.65 + bulge * 0.5, 0.0, 1.0));
    var sky = gal_col * (band_wide * 0.60 + band_spine * 0.55 + bulge * 0.85) * cloud * (1.0 - 0.80 * rift);

    // Solve the ray/sphere and ray/plane intersections in planet radii.
    let pole = vec3f(u.gal_n.w, u.gal_c.w, u.gal_e.w);
    let mu = dot(dir,pole);
    if mu > 0.895 {
        let plane = dir - pole*mu;
        let r2 = dot(plane,plane) / 0.0576;
        let limb = sqrt(max(0.,1.-r2));
        let near = mu/0.24 - limb;
        let centre = pole/0.24;
        let globe = normalize(dir*near-centre);
        let sun = normalize(u.sun.xyz);
        let day = dot(globe,sun);
        let axis = u.spin.xyz;
        if r2 < 1.0 {
            let lat_g = dot(globe,axis);
            let jet = globe + axis*(lat_g*4.0);
            let curl = vnoise(jet*3.9) - 0.5;
            let eddy = vnoise(jet*13.0+curl*1.7)-0.5;
            let fine = vnoise(jet*42.0+eddy*2.0)-0.5;
            let band = lat_g + 0.036*curl + 0.009*eddy;
            let belt = vnoise(vec3f(band*11.0,2.7,1.0));
            let wisps = vnoise(vec3f(band*93.0,eddy*0.34,1.1));
            let cloud = clamp(0.02+0.78*belt+0.24*wisps+0.22*eddy+0.14*fine,0.0,1.0);
            let gas = mix(vec3f(0.021,0.062,0.118),vec3f(0.39,0.54,0.59),cloud);
            let scatter = vec3f(0.11,0.28,0.43)*pow(1.0-limb,2.6);
            let to_sheet = -lat_g/max(dot(axis,sun),0.001);
            let shade = select(1.,1.-belt_opacity(length(globe+sun*to_sheet)),to_sheet>0.);
            sky = gas*(0.002+1.18*max(day,0.)*shade) + scatter*smoothstep(-0.13,0.5,day);
        }
        sky += vec3f(0.048,0.13,0.21)*exp(-abs(r2-1.0)*99.0)*smoothstep(-0.12,0.4,day);
        let hit = belt_depth(dir,pole);
        if hit>0. && (r2>=1. || hit<near) {
            let point = dir*hit-centre;
            let radius = length(point);
            if radius>1.10 && radius<1.85 {
                // Differentiate the ray/plane hit along the radial direction.
                // At grazing angles several fine bands collapse into a pixel.
                let radial = point/radius;
                let slope = dot(dir,axis);
                let dr = radial-axis*(dot(radial,dir)/slope);
                let footprint = min(0.085,length(dr)*hit*2.*u.lens.y*u.viewport.w);
                let blur = 0.36*footprint;
                let opacity = 0.5*belt_opacity(radius)
                    + 0.25*(belt_opacity(radius-blur)+belt_opacity(radius+blur));
                let closest = point+sun*max(0.,-dot(point,sun));
                let lit = smoothstep(0.985,1.015,length(closest));
                let grain = vnoise(vec3f(radius*69.,7.,14.));
                let ice = mix(grain,0.5, smoothstep(0.004,0.022,footprint));
                let dust = mix(vec3f(0.15,0.131,0.10),vec3f(0.44,0.42,0.36),ice);
                sky = mix(sky,dust*(0.006+lit*max(dot(sun,axis),0.)),opacity);
            }
        }
    }

    // The Sun: a small, blindingly white, terrible disc with a tight, careful optical glow (no fake lens flare).
    let sun_dot = dot(dir, normalize(u.sun.xyz));
    let ang = acos(clamp(sun_dot, -1.0, 1.0));
    // Real solar radius ~0.27 deg (0.0047 rad); crisp core at 0.0065 rad so it stays small and terrible at 1080p.
    let disc = smoothstep(0.0074, 0.0056, ang);
    let inner_corona = exp(-ang * 58.0) * 1.65;
    let outer_glow = exp(-ang * 12.0) * 0.095 + exp(-ang * 4.2) * 0.014;
    let sun_white = vec3f(1.0, 0.99, 0.96);
    let corona_tint = vec3f(1.0, 0.96, 0.90);
    sky += sun_white * (disc * 90.0) + corona_tint * (inner_corona + outer_glow);

    return vec4f(sky, 1.0);
}

// ---- Instanced real-sky stars (Yale BSC5): steady, non-twinkling, Nyquist-filtered sub-pixel points ----

// Linear HDR radiance scale for a Vmag = 0.0 star (exact Pogson flux 10^(-0.4 * Vmag) preserves real brightness ratios).
const STAR_GAIN: f32 = 2.6;

struct StarOut {
    @builtin(position) clip: vec4f,
    @location(0) px: vec2f,
    @location(1) col: vec3f,
    @location(2) flux: f32,
    @location(3) halo_w: f32,
    @location(4) rad2: f32,
}

@vertex fn vs_star(
    @builtin(vertex_index) vi: u32,
    @location(0) dir_mag: vec4f,
    @location(1) col_flux: vec4f,
) -> StarOut {
    let dir = dir_mag.xyz;
    let vmag = dir_mag.w;
    let cz = dot(dir, u.forward.xyz);
    // Cull stars behind the camera or occulted by the solar photosphere.
    if (cz <= 0.01 || dot(dir, vec3f(u.gal_n.w,u.gal_c.w,u.gal_e.w)) > 0.970773 || dot(dir, normalize(u.sun.xyz)) > 0.99997) {
        return StarOut(vec4f(2.0, 2.0, 0.0, 1.0), vec2f(0.0), vec3f(0.0), 0.0, 0.0, 1.0);
    }
    let cx = dot(dir, u.right.xyz) / (cz * u.lens.x);
    let cy = dot(dir, u.up.xyz) / (cz * u.lens.y);
    if (abs(cx) > 1.08 || abs(cy) > 1.08) {
        return StarOut(vec4f(2.0, 2.0, 0.0, 1.0), vec2f(0.0), vec3f(0.0), 0.0, 0.0, 1.0);
    }

    // Equilateral triangle circumscribing a circle of inradius R (half the vertices/triangles of a quad).
    var corner = vec2f(0.0, 2.0);
    if (vi == 1u) {
        corner = vec2f(-1.7320508, -1.0);
    } else if (vi == 2u) {
        corner = vec2f(1.7320508, -1.0);
    }

    // Faint stars stay crisp ~2.8 px radius; rare 0th-2nd mag jewels get a gentle ocular scattering halo.
    let rad = select(2.8, clamp(2.8 + (2.5 - vmag) * 1.4, 2.8, 7.8), vmag < 2.5);
    let halo_w = clamp((2.5 - vmag) * 0.04, 0.0, 0.12);
    let px = corner * rad;
    let ndc = vec2f(cx, cy) + px * vec2f(2.0 * u.viewport.z, 2.0 * u.viewport.w);
    let pole = vec3f(u.gal_n.w,u.gal_c.w,u.gal_e.w);
    var transmission = 1.;
    if dot(dir,pole)>0.895 {
        let hit = belt_depth(dir,pole);
        if hit>0. { transmission -= belt_opacity(length(dir*hit-pole/0.24)); }
    }
    return StarOut(vec4f(ndc, 0.0, 1.0), px, col_flux.rgb, col_flux.a*transmission, halo_w, rad * rad);
}

@fragment fn fs_star(in: StarOut) -> @location(0) vec4f {
    let r2 = dot(in.px, in.px);
    if (r2 >= in.rad2) {
        return vec4f(0.0);
    }
    // Nyquist-filtered Gaussian core (sigma = 0.72 px): integrated flux varies by < 0.05% across sub-pixel shifts,
    // eliminating pixel-snapping shimmer and crawling as the camera turns. Zero time term: no twinkle in vacuum.
    let core = 0.30703 * exp(-r2 * 0.96451);
    var psf = core;
    if (in.halo_w > 0.001) {
        // Gentle ocular scattering halo (sigma = 2.1 px, unit integral) preserving spectral tint on bright stars.
        let halo = 0.03609 * exp(-r2 * 0.11338);
        psf = mix(core, halo, in.halo_w);
    }
    let edge = smoothstep(in.rad2, in.rad2 * 0.72, r2);
    let rgb = in.col * (in.flux * STAR_GAIN * psf * edge);
    return vec4f(rgb, 0.0);
}
