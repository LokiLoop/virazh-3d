struct Globals {
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    cam_fwd: vec4<f32>,
    cam_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    fog_color: vec4<f32>,
    params: vec4<f32>,
    tint: vec4<f32>,
    sky_zen: vec4<f32>,  // rgb + night
    sky_hi: vec4<f32>,   // rgb + clouds
    sky_lo: vec4<f32>,   // rgb + synth sun
    sky_hor: vec4<f32>,  // rgb + aurora
    sun_col: vec4<f32>,  // rgb + wetness
    water_d: vec4<f32>,  // rgb + neon band
    water_s: vec4<f32>,  // rgb + coral
    road_c: vec4<f32>,   // rgb + sun power
    neon_a: vec4<f32>,   // rgb + lightning flash
    neon_b: vec4<f32>,   // rgb
    extra_c: vec4<f32>,  // x = track length
    shadow_vp: mat4x4<f32>,
    shadow_par: vec4<f32>, // x = enabled, y = texel, z = bias, w = strength
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var micro_tex: texture_2d<f32>;
@group(0) @binding(2) var noise_tex: texture_2d<f32>;
@group(0) @binding(3) var rep_samp: sampler;
@group(0) @binding(4) var shadow_tex: texture_depth_2d;
@group(0) @binding(5) var shadow_samp: sampler_comparison;
@group(0) @binding(6) var mat_tex: texture_2d_array<f32>;

// HD profile flag (0 = standard, 1 = HD package): drives shadow kernel, bloom and AA quality.
fn hd_k() -> f32 {
    return clamp(g.extra_c.w, 0.0, 1.0);
}

fn shadow_hash(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Sun shadow lookup: rotated PCF with slope-scaled bias and normal offset.
// Standard: 3x3 rotated PCF (9 taps). HD: 12-tap golden-angle disk with
// gaussian falloff (softer, less banding, no acne). Safe inside non-uniform
// branches: explicit LOD compare sampling only.
fn sun_shadow(world: vec3<f32>, n: vec3<f32>) -> f32 {
    if (g.shadow_par.x < 0.5) {
        return 1.0;
    }
    let hd = hd_k();
    let sun = normalize(g.sun_dir.xyz);
    let ndl = clamp(dot(n, sun), 0.0, 1.0);
    let wp = world + n * (0.06 + 0.10 * (1.0 - ndl)) + sun * 0.02;
    let clip = g.shadow_vp * vec4<f32>(wp, 1.0);
    let ndc = clip.xyz / max(clip.w, 1e-4);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let inside = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0) * step(ndc.z, 1.0);
    if (inside < 0.5) {
        return 1.0;
    }
    let ts = g.shadow_par.y;
    let depth = ndc.z - g.shadow_par.z - 0.00035 * (1.0 - ndl);
    let rnd = shadow_hash(floor(world.xz * 11.0) + floor(world.y * 11.0)) * 6.2831853;
    var lit = 0.0;
    if (hd > 0.5) {
        var wsum = 0.0;
        let ca = cos(rnd);
        let sa = sin(rnd);
        for (var i = 0; i < 12; i = i + 1) {
            let fi = f32(i);
            let ang = fi * 2.39996323;
            let rad = sqrt((fi + 0.5) / 12.0) * 2.4;
            let o0 = vec2<f32>(cos(ang), sin(ang)) * rad;
            let o = vec2<f32>(o0.x * ca - o0.y * sa, o0.x * sa + o0.y * ca) * ts;
            let w = 1.12 - rad * 0.34;
            lit += textureSampleCompareLevel(shadow_tex, shadow_samp, uv + o, depth) * w;
            wsum += w;
        }
        lit = lit / wsum;
    } else {
        let ca = cos(rnd);
        let sa = sin(rnd);
        var wsum = 0.0;
        for (var yy = -1; yy <= 1; yy = yy + 1) {
            for (var xx = -1; xx <= 1; xx = xx + 1) {
                let o0 = vec2<f32>(f32(xx), f32(yy)) * 1.35;
                let o = vec2<f32>(o0.x * ca - o0.y * sa, o0.x * sa + o0.y * ca) * ts;
                let center = select(0.0, 1.0, xx == 0 && yy == 0);
                let w = select(select(0.58, 0.78, xx == 0 || yy == 0), 1.0, center > 0.5);
                lit += textureSampleCompareLevel(shadow_tex, shadow_samp, uv + o, depth) * w;
                wsum += w;
            }
        }
        lit = lit / wsum;
    }
    let edge = smoothstep(0.0, 0.05, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)));
    let k = clamp(g.shadow_par.w * edge, 0.0, 1.0);
    return mix(1.0, lit, k);
}

fn detail_lod(uv: vec2<f32>) -> f32 {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    return clamp(8.0 + 0.5 * log2(max(max(dot(dx, dx), dot(dy, dy)), 1e-8)), 0.0, 8.0);
}

fn micro_sample(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(micro_tex, rep_samp, uv, detail_lod(uv));
}

fn noise_sample(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(noise_tex, rep_samp, uv, detail_lod(uv));
}

// PBR detail layer from `assets/tex/detail.bin`: RG = tangent normal, B = roughness, A = albedo lum.
// Layers: 0 asphalt, 1 brick wall, 2 ground, 3 stone/concrete.
fn mat_sample(layer: i32, uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(mat_tex, rep_samp, uv, layer, detail_lod(uv));
}

// Recenter fbm output (mean ~0.5, narrow range) to a full 0..1 contrast span.
fn spread(v: f32, k: f32) -> f32 {
    return clamp((v - 0.5) * k + 0.5, 0.0, 1.0);
}

// Cheap world-space bump: tangent frame from the geometric normal, tilted by a
// 2D detail gradient (unpacked micro normal rg * 2 - 1).
fn perturb(n: vec3<f32>, d: vec2<f32>, k: f32) -> vec3<f32> {
    let a = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.z) > 0.7);
    let t = normalize(cross(a, n) + vec3<f32>(1e-5, 0.0, 0.0));
    let b = cross(n, t);
    return normalize(n + (t * d.x + b * d.y) * k);
}


fn sun_glow() -> vec3<f32> {
    return g.sun_col.rgb * vec3<f32>(1.0, 0.70, 0.46);
}

fn sun_pow() -> f32 {
    return clamp(g.road_c.w, 0.0, 1.4);
}

fn night_k() -> f32 {
    return clamp(g.sky_zen.w, 0.0, 1.0);
}

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm4(p0: vec2<f32>) -> f32 {
    var p = p0;
    var s = 0.0;
    var a = 0.5;
    for (var i = 0; i < 4; i = i + 1) {
        s += a * vnoise(p);
        p = p * 2.03 + vec2<f32>(17.3, 9.1);
        a *= 0.5;
    }
    return s;
}

// Theme sky gradient (sky dome, sea reflection, wet-road reflections).
fn sky_gradient(dir: vec3<f32>) -> vec3<f32> {
    let sun = normalize(g.sun_dir.xyz);
    let y = dir.y;
    let zen = g.sky_zen.rgb;
    let high = g.sky_hi.rgb;
    let low = g.sky_lo.rgb;
    let hor = g.sky_hor.rgb;
    var col = mix(hor, low, smoothstep(0.0, 0.10, y));
    col = mix(col, high, smoothstep(0.06, 0.28, y));
    col = mix(col, zen, smoothstep(0.22, 0.72, y));
    let hd = normalize(vec2<f32>(dir.x, dir.z) + vec2<f32>(0.00001, 0.0));
    let hs = normalize(vec2<f32>(sun.x, sun.z) + vec2<f32>(0.00001, 0.0));
    let az = max(dot(hd, hs), 0.0);
    let warm = pow(az, 5.0) * (1.0 - smoothstep(0.0, 0.32, abs(y)));
    col += sun_glow() * warm * 0.22 * (0.35 + 0.65 * clamp(sun_pow(), 0.0, 1.2));
    return col;
}

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var o: SkyOut;
    o.clip = vec4<f32>(pts[i], 0.5, 1.0);
    o.ndc = pts[i];
    return o;
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let aspect = g.cam_right.w;
    let tan_half = g.cam_fwd.w;
    let dir = normalize(
        g.cam_fwd.xyz
        + g.cam_right.xyz * (in.ndc.x * aspect * tan_half)
        + g.cam_up.xyz * (in.ndc.y * tan_half)
    );
    let sun = normalize(g.sun_dir.xyz);
    let time = g.params.x;
    let y = dir.y;

    var col = sky_gradient(dir);

    let nk = night_k();

    // ---- stars (above the horizon glow)
    let star_y = smoothstep(0.16, 0.5, y) * smoothstep(0.06, 0.55, nk);
    if (star_y > 0.001) {
        let sp = dir.xz / (y + 0.35) * 150.0;
        let cell = floor(sp);
        let h = hash21(cell);
        let star = smoothstep(0.9965, 1.0, h);
        let tw = 0.55 + 0.45 * sin(time * 2.6 + h * 91.0);
        col += vec3<f32>(0.85, 0.82, 1.0) * star * tw * star_y * 1.1;
    }

    // ---- low horizon haze blending sky into the fog colour
    let haze = 1.0 - smoothstep(0.0, 0.22, abs(y));
    col = mix(col, mix(g.sky_hor.rgb, g.fog_color.rgb, 0.55), haze * 0.18);

    // ---- realistic cumulus: two fbm scales, self-shadowing, sun-lit tops
    let cov = clamp(g.sky_hi.w, 0.0, 1.0);
    if (y > 0.005 && cov > 0.01) {
        let wind = vec2<f32>(time * 0.0075, 0.0);
        let p = dir.xz / (y + 0.13);
        let c1 = fbm4(p * vec2<f32>(0.72, 1.32) + wind);
        let c2 = fbm4(p * vec2<f32>(1.95, 3.25) + wind * 1.4 + vec2<f32>(5.2, 1.3));
        let shape = c1 * 0.74 + c2 * 0.30;
        let thr = mix(0.60, 0.36, cov);
        let dens = smoothstep(thr, thr + 0.15, shape);
        let hd = normalize(vec2<f32>(dir.x, dir.z) + vec2<f32>(0.00001, 0.0));
        let hs = normalize(vec2<f32>(sun.x, sun.z) + vec2<f32>(0.00001, 0.0));
        let p_sh = p - hs * 0.42;
        let s1 = vnoise(p_sh * vec2<f32>(0.36, 0.66) + wind * 0.5 + vec2<f32>(3.1, 0.7));
        let s2 = vnoise(p_sh * vec2<f32>(0.975, 1.625) + vec2<f32>(8.4, 2.6));
        let shadow = smoothstep(thr + 0.01, thr + 0.20, s1 * 0.55 + s2 * 0.22 + 0.28);
        let az = max(dot(hd, hs), 0.0);
        let cloud_dark = g.sky_hi.rgb * 0.62 + g.sky_zen.rgb * 0.35 + vec3<f32>(0.03, 0.035, 0.05);
        let cloud_lit = mix(g.sky_lo.rgb * 1.22 + vec3<f32>(0.10, 0.10, 0.11), g.sky_hor.rgb * 1.15 + vec3<f32>(0.12, 0.11, 0.09), 0.40);
        let lit_k = clamp((1.0 - shadow * 0.82) * (0.60 + 0.40 * smoothstep(0.0, 0.30, y)) + pow(az, 3.0) * 0.22, 0.0, 1.0);
        var ccol = mix(cloud_dark, cloud_lit, lit_k);
        let edge = (1.0 - smoothstep(0.0, 0.18, dens)) * dens * 4.0;
        ccol += sun_glow() * edge * pow(az, 4.0) * 0.55 * (0.4 + 0.6 * sun_pow());
        let fade = smoothstep(0.005, 0.07, y) * (1.0 - smoothstep(0.80, 0.98, y) * 0.25);
        let m = dens * fade * smoothstep(0.02, 0.22, cov) * (0.62 + 0.38 * cov);
        col = mix(col, ccol, clamp(m * 0.95, 0.0, 0.95));
    }

    // ---- horizon haze
    col += sun_glow() * exp(-abs(y) * 30.0) * 0.11;

    // ---- aurora curtains on dark skies
    let aur = g.sky_hor.w;
    if (aur > 0.01 && y > 0.015) {
        let az = atan2(dir.x, dir.z);
        let mask = smoothstep(0.015, 0.07, y) * (1.0 - smoothstep(0.42, 0.72, y));
        var ac = vec3<f32>(0.0);
        for (var i = 0; i < 3; i = i + 1) {
            let fi = f32(i);
            let c_az = 0.9 * sin(az * (1.3 + fi * 0.45) + time * (0.10 + fi * 0.04) + fi * 2.3)
                + 0.35 * sin(az * (3.1 + fi) - time * 0.07 + fi * 1.1);
            let d = atan2(sin(az - c_az), cos(az - c_az));
            let ribbon = exp(-pow(d / (0.10 + 0.02 * fi), 2.0));
            let el = 0.16 + fi * 0.08 + 0.05 * sin(az * (4.0 + fi * 1.7) + time * 0.21 + fi * 1.4);
            let hgt = 0.075 + 0.025 * fi;
            let vert = exp(-pow((y - el) / hgt, 2.0)) + 0.35 * exp(-pow((y - el * 1.7) / (hgt * 1.8), 2.0));
            let r1 = 0.5 + 0.5 * sin(az * (47.0 + fi * 23.0) + time * (0.55 + fi * 0.25) + sin(az * 7.0 + fi) * 2.2);
            let r2 = 0.5 + 0.5 * sin(az * (131.0 + fi * 19.0) - time * (0.8 + fi * 0.3) + fi * 1.9);
            let rays = pow(clamp(r1 * 0.68 + r2 * 0.32, 0.0, 1.0), 1.6);
            let k = ribbon * vert * (0.28 + 0.72 * rays);
            let c = mix(g.neon_a.rgb, g.neon_b.rgb, clamp((y - el) / (hgt * 2.2) + 0.5 + 0.18 * sin(az * 2.1 + fi), 0.0, 1.0));
            ac += c * k * (1.0 - 0.18 * fi);
        }
        col += ac * aur * 0.62 * mask;
    }

    // ---- synthwave sun with slits + small real sun on non-synth themes
    let sd = dot(dir, sun);
    let synth = clamp(g.sky_lo.w, 0.0, 1.0);
    if (sd > 0.90) {
        let rr = acos(clamp(sd, -1.0, 1.0));
        let disc_s = (1.0 - smoothstep(0.060, 0.066, rr)) * smoothstep(0.22, 0.35, synth);
        let sun_pair = mix(g.neon_a.rgb * 1.12, g.sun_col.rgb * 1.35, smoothstep(0.0, 0.12, y - (sun.y - 0.055)));
        let gap = step(0.38, fract((y - sun.y) * 78.0));
        let slit = mix(1.0, gap, smoothstep(sun.y + 0.015, sun.y - 0.015, y) * synth);
        let disc_r = (1.0 - smoothstep(0.0085, 0.0115, rr)) * (1.0 - smoothstep(0.15, 0.30, synth));
        col = mix(col, sun_pair * 1.15, disc_s * slit);
        col = mix(col, g.sun_col.rgb * 2.4 + vec3<f32>(0.10, 0.08, 0.05), disc_r * (0.35 + 0.65 * sun_pow()));
    }
    let glow = pow(max(sd, 0.0), 8.0) * 0.11 + pow(max(sd, 0.0), 32.0) * 0.20 + pow(max(sd, 0.0), 140.0) * 0.42;
    col += sun_glow() * glow * (0.35 + 0.65 * sun_pow());

    // ---- sea below the horizon (far background only)
    if (y < 0.0) {
        let sea = mix(g.water_d.rgb * 0.9 + g.water_s.rgb * 0.35, g.water_d.rgb * 0.55, smoothstep(0.0, -0.10, y));
        let path = exp(-abs(dir.x - sun.x * 0.9) * 13.0);
        let shimmer = 0.6 + 0.4 * sin(y * 520.0 + time * 2.4 + dir.x * 37.0);
        var sc = sea + sun_glow() * path * shimmer * smoothstep(0.0, -0.02, y) * 0.8 * (0.3 + 0.7 * sun_pow());
        col = mix(col, sc, smoothstep(-0.002, -0.012, y));
    }

    // ---- lightning flash
    let fl = g.neon_a.w;
    if (fl > 0.001) {
        col += vec3<f32>(0.72, 0.80, 1.0) * fl * (0.20 + 0.50 * smoothstep(0.0, 0.55, y) + 0.35 * smoothstep(0.0, 0.4, max(sd, 0.0)));
    }

    col += g.tint.rgb * g.tint.a;
    return vec4<f32>(col, 1.0);
}

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) kind: f32,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) kind: f32,
};

@vertex
fn vs_world(v: VIn) -> VOut {
    var o: VOut;
    o.clip = g.view_proj * vec4<f32>(v.pos, 1.0);
    o.world = v.pos;
    o.normal = v.normal;
    o.color = v.color;
    o.uv = v.uv;
    o.kind = v.kind;
    return o;
}

// Depth-only sun shadow pass: terrain, buildings, rocks, props, foliage and
// guardrails cast; road, sea, blob shadows, billboards, glass and emitters skip.
@vertex
fn vs_shadow(v: VIn) -> @builtin(position) vec4<f32> {
    let k = v.kind;
    let skip = (k > -2.5 && k < -0.5) || (k > -5.5 && k < -3.5) || k < -9.5;
    return select(g.shadow_vp * vec4<f32>(v.pos, 1.0), vec4<f32>(2.0, 2.0, 2.0, 1.0), skip);
}

// Road surface + markings (kind -1). uv = [d / half_width, s metres].
// The carriageway is split into three equal lanes: separators at |x| = 1/3.
fn road_shade(in: VOut, time: f32, sun: vec3<f32>, vis: f32) -> vec3<f32> {
    let x = in.uv.x;
    let s = in.uv.y;
    let ax = abs(x);
    let n0 = normalize(in.normal);
    let v = normalize(g.cam_pos.xyz - in.world);
    let snow_t = clamp(g.extra_c.y, 0.0, 1.0);
    let wet_amt = clamp(g.sun_col.w, 0.0, 1.0) * (1.0 - snow_t);

    // Detail textures: noise for large wear/puddles, micro twice for aggregate grain.
    let nz = noise_sample(vec2<f32>(x * 1.75, s * 0.075));
    let nz2 = noise_sample(vec2<f32>(x * 0.55, s * 0.031));
    let mf = micro_sample(vec2<f32>(x * 5.2, s * 2.15));
    let mg = micro_sample(vec2<f32>(x * 16.0, s * 6.7));
    let ma = mat_sample(0, vec2<f32>(x * 2.2, s * 0.24));
    let mb = mat_sample(0, vec2<f32>(x * 5.3 + 0.37, s * 0.58 + 0.11));
    let mat_a = ma.a * 0.62 + mb.a * 0.38;
    let mat_r = ma.b * 0.62 + mb.b * 0.38;
    let n_large = spread(nz2.r * 0.6 + nz.g * 0.4, 2.2);
    let n_mid = spread(mf.b * 0.55 + mg.b * 0.45, 2.2);
    let n_fine = spread(mg.a * 0.6 + mf.a * 0.4, 2.0);
    let grain = clamp(0.5 + ((mf.b - 0.5) * 0.9 + (mg.b - 0.5) * 0.6), 0.0, 1.0);

    // asphalt: dark binder, sun-bleached patches, aggregate flecks, cracks and tar seams
    var col = g.road_c.rgb * (0.66 + 0.58 * grain + 0.12 * (n_large - 0.5));
    col *= 0.84 + 0.32 * mat_a;
    let blotch = smoothstep(0.54, 0.74, n_large);
    col *= 1.0 - 0.12 * blotch;
    let fleck = smoothstep(0.62, 0.86, spread(mg.r * 0.5 + mg.b * 0.5, 2.6)) * (1.0 - smoothstep(0.55, 0.85, n_fine));
    col += vec3<f32>(0.34, 0.33, 0.31) * fleck * 0.085;
    let crack = (1.0 - smoothstep(0.012, 0.035, abs(nz2.b - 0.5))) * smoothstep(0.42, 0.72, nz.a) * (0.35 + 0.65 * n_large);
    col *= 1.0 - crack * 0.30;
    let seam = 1.0 - smoothstep(0.0, 0.010, abs(x) * (0.6 + 0.4 * nz.g));
    col *= 1.0 - seam * 0.24;

    // wheel tracks: two polished bands per lane, slight oil strip along lane centres
    let lx = fract(x * 1.5 + 0.5) - 0.5;
    let wear_l = exp(-pow((lx - 0.30) / 0.075, 2.0));
    let wear_r = exp(-pow((lx + 0.30) / 0.075, 2.0));
    let wear = clamp(wear_l + wear_r, 0.0, 1.0);
    let oil = exp(-pow(lx / 0.06, 2.0));
    col *= 1.0 - wear * 0.13 * (0.55 + 0.45 * grain) - oil * 0.07 * (0.5 + 0.5 * grain);
    let micro_rough = mix(0.74 + 0.52 * mat_r, 0.78, wear);

    // snow cover on winter themes: white blanket with dark wheel tracks and lane centres
    if (snow_t > 0.01) {
        let drift = spread(n_large * 0.6 + n_mid * 0.4, 2.1);
        let snow_night = mix(1.0, 0.76, g.sky_zen.w);
        let snow_col = mix(vec3<f32>(0.55, 0.62, 0.74), vec3<f32>(0.86, 0.90, 0.97), drift) * (0.90 + 0.14 * grain) * snow_night;
        let s_cover = clamp(0.92 - wear * 0.86 - oil * 0.30 + (n_mid - 0.5) * 0.16, 0.0, 1.0) * snow_t;
        col = mix(col, snow_col, s_cover * 0.92);
    }

    // puddles and a wet film only on wet themes
    let pud = spread(nz2.g * 0.55 + nz.r * 0.45, 1.7);
    let puddle = smoothstep(mix(0.90, 0.64, wet_amt), mix(1.06, 0.96, wet_amt), pud) * smoothstep(0.0, 0.30, wet_amt);
    let wet_film = wet_amt * (0.10 + 0.20 * n_mid) * micro_rough;
    let wet = clamp(wet_film + puddle * 0.70 * wet_amt, 0.0, 1.0);

    // micro normal: rough aggregate + real asphalt grain, animated rain ripples inside puddles
    let dxy = (vec2<f32>(mf.r, mf.g) * 2.0 - 1.0) * 0.36
        + (vec2<f32>(mg.r, mg.g) * 2.0 - 1.0) * 0.26
        + (vec2<f32>(ma.r, ma.g) * 2.0 - 1.0) * 0.50
        + (vec2<f32>(mb.r, mb.g) * 2.0 - 1.0) * 0.30;
    let flat = clamp(puddle * 0.85 + wet_film * 0.4, 0.0, 1.0);
    var rip = vec2<f32>(0.0);
    if (puddle > 0.02) {
        let r1 = micro_sample(vec2<f32>(x * 6.5 + time * 0.21, s * 1.7 - time * 0.13));
        let r2 = noise_sample(vec2<f32>(x * 2.1 - time * 0.07, s * 0.62 + time * 0.05));
        let ring = sin(s * 1.3 + x * 7.0 + time * 1.7) * 0.5;
        rip = ((vec2<f32>(r1.r, r1.g) * 2.0 - 1.0) * 0.7 + (vec2<f32>(r2.r, r2.g) * 2.0 - 1.0) * 0.5 + vec2<f32>(ring, ring * 0.6) * 0.35) * puddle;
    }
    let n = perturb(n0, dxy * (1.0 - flat * 0.55) + rip * 0.85, mix(0.32, 0.12, flat) * mix(1.0, 0.55, wear) * (1.0 - crack * 0.35));

    var rp = reflect(-v, n);
    rp.y = max(rp.y, 0.015);
    let fres = 0.04 + 0.96 * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 5.0);
    let sky_r = mix(sky_gradient(rp), env_sky(rp), 0.25);
    let refl_tint = mix(vec3<f32>(0.60), g.sky_hi.rgb * 0.62 + g.sky_lo.rgb * 0.30 + vec3<f32>(0.08, 0.08, 0.09), 0.35);
    col = mix(col, sky_r * refl_tint, clamp(fres * wet * 0.42, 0.0, 0.42));
    if (wet > 0.01) {
        let sd0 = max(dot(rp, sun), 0.0);
        col += sun_glow() * pow(sd0, 28.0) * wet * 0.30 * (0.35 + 0.65 * sun_pow()) * vis;
        col += vec3<f32>(1.0, 0.95, 0.88) * pow(sd0, 120.0) * puddle * 0.45 * (0.35 + 0.65 * sun_pow()) * vis;
    }
    col += sun_glow() * fleck * 0.04 * (1.0 - wet) * vis;

    // neon spill only on themes with a neon horizon band
    let nb = clamp(g.water_d.w, 0.0, 1.0);
    if (nb > 0.01) {
        let edge = smoothstep(0.70, 0.98, ax);
        let neon_mix = smoothstep(0.35, 0.65, nz2.a);
        let neon_c = mix(g.neon_a.rgb, g.neon_b.rgb, neon_mix);
        let spill = (edge * 0.75 + 0.25) * wet * wet_amt;
        col += neon_c * spill * nb * 0.075;
    }

    // markings: dashed lane separators at |x| = 1/3, solid edge lines, worn paint
    let aa = max(fwidth(ax), 0.0012);
    let dash_aa = clamp(fwidth(s) / 12.0, 0.002, 0.12);
    let dash = 1.0 - smoothstep(0.36 - dash_aa, 0.36 + dash_aa, fract(s / 12.0 + 0.02));
    let lane_line = (1.0 - smoothstep(0.009 - aa, 0.009 + aa, abs(ax - 0.33333))) * dash;
    let edge_line = 1.0 - smoothstep(0.011 - aa, 0.011 + aa, abs(ax - 0.895));
    let paint_wear = 0.72 + 0.28 * smoothstep(0.25, 0.68, n_fine * 0.6 + n_mid * 0.4) - crack * 0.15;
    let paint = vec3<f32>(0.84, 0.84, 0.80) * paint_wear;
    col = mix(col, paint, lane_line * 0.92);
    col = mix(col, paint * 1.03, edge_line * 0.95);

    // concrete shoulder / curb with expansion joints and grime
    if (ax > 0.918) {
        let cd = (ax - 0.918) / 0.082;
        let cg = spread(mg.a * 0.5 + mf.a * 0.5, 2.2) * 0.55 + n_fine * 0.45;
        var curb = vec3<f32>(0.29, 0.29, 0.275) * (0.76 + 0.34 * cg);
        let joint = 1.0 - smoothstep(0.015, 0.05, abs(fract(s / 2.5) - 0.5));
        curb *= 1.0 - joint * 0.35;
        let grime = smoothstep(0.70, 0.98, cd);
        curb = mix(curb, curb * 0.68, grime * 0.55);
        curb = mix(curb, curb * 0.72, smoothstep(0.75, 1.0, cd) * 0.35);
        // red/white rumble blocks along the outer shoulder, fading to average when sub-pixel
        let rp = s / 1.8;
        let rum = mix(step(0.5, fract(rp)), 0.5, clamp(fwidth(rp) * 1.5 - 0.35, 0.0, 1.0));
        let rum_c = mix(vec3<f32>(0.70, 0.075, 0.05), vec3<f32>(0.90, 0.90, 0.86), rum)
            * (0.78 + 0.30 * cg) * mix(0.58, 1.0, vis);
        let rum_w = smoothstep(0.05, 0.12, cd) * (1.0 - smoothstep(0.86, 0.96, cd));
        curb = mix(curb, rum_c, rum_w * 0.92);
        col = mix(col, curb, smoothstep(0.918, 0.923, ax));
    }

    // checkered finish line near the finish arch
    let fs = s - (g.extra_c.x - 2.0);
    if (fs > 0.0 && fs < 2.6 && ax < 0.90) {
        let chk = abs(fract(x * 16.0) - 0.5) + abs(fract(fs * 4.0) - 0.5);
        let w = clamp(fwidth(x * 16.0) + fwidth(fs * 4.0), 0.002, 0.8);
        let sq = smoothstep(0.5 - w * 0.5, 0.5 + w * 0.5, chk);
        // far away cells drop below the pixel grid: fade to mean grey instead of moire
        let mean_k = 0.55 * smoothstep(0.45, 0.95, w);
        let paint = mix(mix(vec3<f32>(0.035), vec3<f32>(0.62, 0.62, 0.59), sq), vec3<f32>(0.30, 0.30, 0.29), mean_k);
        col = mix(col, paint, 0.78);
    }
    return col;
}

// Ocean surface (kind -2). uv = world xz / 18.
fn sea_shade(in: VOut, time: f32, sun: vec3<f32>, vis: f32) -> vec3<f32> {
    let p = in.uv;
    let v = normalize(g.cam_pos.xyz - in.world);
    let w = noise_sample(p * 0.55 + vec2<f32>(time * 0.018, time * 0.007));
    let wb = noise_sample(p * 1.7 + vec2<f32>(-time * 0.021, time * 0.016));
    let m1 = micro_sample(p * 3.4 + vec2<f32>(time * 0.055, time * 0.021));
    let m2 = micro_sample(p * 9.5 + vec2<f32>(-time * 0.043, time * 0.058));
    let dn = (vec2<f32>(m1.r, m1.g) * 2.0 - 1.0) * 0.70 + (vec2<f32>(m2.r, m2.g) * 2.0 - 1.0) * 0.45;
    let n = normalize(vec3<f32>(dn.x * 0.55, 1.0, dn.y * 0.55));
    let wv = spread(w.r * 0.6 + wb.g * 0.4, 2.1);
    var r = reflect(-v, n);
    r.y = abs(r.y) + 0.02;
    let fres = 0.06 + 0.94 * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 5.0);
    let refl = sky_gradient(r);
    var col = mix(g.water_d.rgb, g.water_s.rgb, wv);
    col *= 0.82 + 0.34 * (m1.a * 0.5 + m2.b * 0.5);
    // coral reef shallows: turquoise bloom and foam flecks
    if (g.water_s.w > 0.01) {
        let reef = smoothstep(0.58, 0.86, spread(w.r, 2.2)) * g.water_s.w;
        col = mix(col, g.water_s.rgb * 1.5 + g.neon_b.rgb * 0.12, reef * 0.45);
        col += vec3<f32>(0.9, 0.95, 0.95) * smoothstep(0.62, 0.88, spread(wb.r, 2.2)) * reef * 0.35;
    }
    // breaking foam streaks
    let foam = smoothstep(0.84, 0.98, spread(m1.a * 0.6 + m2.a * 0.4, 2.1)) * smoothstep(0.55, 0.90, wv);
    col = mix(col, (g.sky_hi.rgb * 0.6 + vec3<f32>(0.5)) * 0.9, foam * 0.24);
    col = mix(col, refl * 1.02, clamp(fres * 0.94, 0.0, 1.0));
    // depth tint: richer teal in troughs, lighter crests catch more sky
    col = mix(col, col * (0.86 + 0.30 * wv) + g.water_s.rgb * 0.05 * wv, 0.35);
    let sparkle = smoothstep(0.84, 0.97, spread(m2.b, 2.2)) * smoothstep(0.60, 0.92, spread(wb.b, 2.0));
    let sun_vis = 0.35 + 0.65 * sun_pow();
    // wide sun road across the waves plus crisp glints
    let sun_road = pow(max(dot(r, sun), 0.0), 6.0);
    col += sun_glow() * sun_road * 0.42 * sun_vis * vis * (0.55 + 0.45 * fres);
    col += sun_glow() * sparkle * 0.62 * sun_vis * vis;
    col += sun_glow() * pow(max(dot(r, sun), 0.0), 140.0) * 3.0 * sun_vis * vis;
    // horizon haze blends the far water into the sky
    let far_haze = smoothstep(220.0, 650.0, length(g.cam_pos.xyz - in.world));
    col = mix(col, g.sky_hor.rgb * 1.25 + g.sky_lo.rgb * 0.2, far_haze * 0.45);
    // winter themes: cold steel sea instead of tropical turquoise
    let snow_t = clamp(g.extra_c.y, 0.0, 1.0);
    if (snow_t > 0.01) {
        let grey = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        col = mix(col, mix(vec3<f32>(grey), g.sky_hi.rgb * 0.80 + g.sky_hor.rgb * 0.22, 0.45) * 0.74, snow_t * 0.72);
    }
    return col;
}

// Building facade (kind -3). uv = metres along wall / metres above ground.
fn building_shade(in: VOut, sun: vec3<f32>, vis: f32) -> vec3<f32> {
    let wall = in.color.rgb;
    let n0 = normalize(in.normal);
    let v = normalize(g.cam_pos.xyz - in.world);
    let cell = vec2<f32>(3.0, 3.3);
    let c = in.uv / cell;
    let ci = floor(c);
    let cf = fract(c);
    let win = smoothstep(0.0, 0.05, cf.x - 0.16) * (1.0 - smoothstep(0.79, 0.84, cf.x))
        * smoothstep(0.0, 0.05, cf.y - 0.22) * (1.0 - smoothstep(0.74, 0.79, cf.y));
    let frame = clamp(smoothstep(0.0, 0.06, cf.x - 0.12) * (1.0 - smoothstep(0.84, 0.90, cf.x))
        * smoothstep(0.0, 0.06, cf.y - 0.18) * (1.0 - smoothstep(0.79, 0.85, cf.y)) - win, 0.0, 1.0);
    // window mullions, stone sill + shadow line, lintel band and floor seam
    let mull = max(
        1.0 - smoothstep(0.010, 0.028, abs(cf.x - 0.48)),
        1.0 - smoothstep(0.012, 0.030, abs(cf.y - 0.50))
    ) * win;
    let pane = clamp(win - mull, 0.0, 1.0);
    let sx = smoothstep(0.08, 0.12, cf.x) * (1.0 - smoothstep(0.86, 0.90, cf.x));
    let sill = (1.0 - smoothstep(0.0, 0.045, abs(cf.y - 0.195))) * sx;
    let sill_sh = (1.0 - smoothstep(0.0, 0.050, abs(cf.y - 0.135))) * sx;
    let lintel = (1.0 - smoothstep(0.0, 0.040, abs(cf.y - 0.82))) * sx;
    let floor_line = 1.0 - smoothstep(0.0, 0.035, min(cf.y, 1.0 - cf.y));
    let seed = vec2<f32>(in.color.r * 37.0, in.color.g * 59.0);
    let h = hash21(ci + seed + 0.5);
    let h2 = hash21(ci.yx * 1.7 + 3.1 + seed);
    let lit_k = step(mix(0.58, 0.26, night_k()), h);
    // concrete micro detail + rain streaks
    let mw = micro_sample(vec2<f32>(in.uv.x * 1.35, in.uv.y * 0.65));
    let mw2 = micro_sample(vec2<f32>(in.uv.x * 4.1, in.uv.y * 2.7));
    let mb = mat_sample(1, vec2<f32>(in.uv.x * 0.62, in.uv.y * 0.62));
    let mb2 = mat_sample(1, vec2<f32>(in.uv.x * 1.30 + 0.23, in.uv.y * 1.30 + 0.41));
    let mat_a = mb.a * 0.62 + mb2.a * 0.38;
    let mat_r = mb.b * 0.62 + mb2.b * 0.38;
    let nz = noise_sample(vec2<f32>(in.uv.x * 0.11, in.uv.y * 0.045));
    let streak = smoothstep(0.45, 0.85, spread(nz.g, 2.2)) * smoothstep(0.0, 0.6, cf.y) * (0.5 + 0.5 * smoothstep(0.35, 0.65, nz.r));
    let N = perturb(
        n0,
        (vec2<f32>(mw.r, mw.g) * 2.0 - 1.0) * 0.34
            + (vec2<f32>(mw2.r, mw2.g) * 2.0 - 1.0) * 0.22
            + (vec2<f32>(mb.r, mb.g) * 2.0 - 1.0) * 0.56
            + (vec2<f32>(mb2.r, mb2.g) * 2.0 - 1.0) * 0.24,
        0.34,
    );

    var wcol = g.sky_hor.rgb * 1.3 + vec3<f32>(0.28, 0.18, 0.02);
    if (h2 > 0.84) {
        wcol = g.neon_a.rgb * 1.2;
    } else if (h2 > 0.68) {
        wcol = g.neon_b.rgb * 1.15;
    }
    let dim = 0.45 + 0.65 * hash21(ci + 9.7 + seed);
    let l = normalize(sun + vec3<f32>(0.0, 0.22, 0.0));
    let ndl = max(dot(N, l), 0.0);
    let hemi = mix(g.sky_hi.rgb * 1.15 + g.sky_hor.rgb * 0.12 + vec3<f32>(0.05), g.sky_lo.rgb * 0.55 + g.sky_hi.rgb * 0.85 + g.sky_hor.rgb * 0.2, N.y * 0.5 + 0.5);
    let cav = mix(0.72, 1.10, mat_a * 0.56 + mw.a * 0.26 + mw2.a * 0.18);
    let grime = 1.0 - 0.26 * streak - 0.10 * (1.0 - spread(nz.b, 2.2));
    let wall_base = wall * (0.68 + 0.64 * mat_a) * (0.94 + 0.12 * spread(mw2.b, 2.2)) * grime;
    let wall_lit = wall_base * cav * (hemi * mix(0.62, 1.0, vis) + g.sun_col.rgb * ndl * vis * 0.56 * (0.35 + 0.65 * sun_pow()));
    let band = 0.84 + 0.16 * smoothstep(0.0, 0.12, cf.y);
    let rough_k = 0.70 + 0.60 * mat_r;

    let glass_base = g.sky_zen.rgb * 0.42 + g.sky_hi.rgb * 0.24 + vec3<f32>(0.01, 0.012, 0.025);
    let ndv = clamp(dot(N, v), 0.02, 1.0);
    let fres = 0.05 + 0.95 * pow(1.0 - ndv, 4.0);
    let glass = mix(glass_base, env_sky(reflect(-v, N)), clamp(0.28 + 0.62 * fres, 0.0, 0.9));
    let hvec = normalize(l + v);
    let glint = pow(max(dot(N, hvec), 0.0), 90.0) * vis * 0.85 * (0.35 + 0.65 * sun_pow());
    // interior spill glow at the bottom of each window
    let spill = smoothstep(0.0, 0.3, cf.y - 0.22) * 0.35 + 0.65;
    var col = wall_lit * band * (1.0 - win * 0.90) * (1.0 - frame * 0.55);
    col = mix(col, wall_lit * 1.16 * rough_k, sill * 0.55);
    col = mix(col, wall_lit * 1.08 * rough_k, lintel * 0.45);
    col *= 1.0 - sill_sh * 0.34 - floor_line * 0.12;
    col += glass * pane * 0.62 + wall_lit * mull * 0.30;
    col += (g.sun_col.rgb * glint * (pane * 0.85 + 0.15) + g.sky_hi.rgb * fres * 0.22 * pane) * (1.0 - lit_k * 0.5);
    col += wcol * pane * lit_k * dim * spill * 1.65;
    col *= 0.60 + 0.40 * smoothstep(0.0, 7.0, in.uv.y);
    return col;
}

// Retro neon billboard (kind -5). uv in [0,1]^2, normal faces the road.
fn billboard_shade(in: VOut, time: f32) -> vec3<f32> {
    let u = in.uv.x;
    let h = in.uv.y;
    let seed = hash21(floor(vec2<f32>(in.world.x * 0.07, in.world.z * 0.07)) + 7.0);
    var col_a = g.neon_a.rgb * 1.05;
    var col_b = g.sky_zen.rgb * 0.8 + g.neon_b.rgb * 0.28 + vec3<f32>(0.04, 0.02, 0.06);
    var accent = g.neon_b.rgb;
    if (seed > 0.72) {
        col_a = mix(g.neon_a.rgb, g.sky_hor.rgb, 0.55) * 1.1;
        col_b = g.sky_hi.rgb * 0.9 + vec3<f32>(0.04, 0.02, 0.03);
        accent = g.sun_col.rgb + vec3<f32>(0.12, 0.06, 0.0);
    } else if (seed > 0.42) {
        col_a = g.neon_b.rgb * 1.05;
        col_b = g.sky_lo.rgb * 0.5 + g.sky_zen.rgb * 0.8;
        accent = g.neon_a.rgb;
    }
    var col = mix(col_a, col_b, smoothstep(0.25, 0.95, h));
    // scanlines
    col *= 0.84 + 0.16 * step(0.5, fract(h * 42.0));
    // retro sun
    let d = length(vec2<f32>((u - 0.5) * 2.0, (h - 0.46) * 1.75));
    let sun_m = 1.0 - smoothstep(0.36, 0.385, d);
    let cut = mix(1.0, step(0.5, fract(h * 30.0)), smoothstep(0.46, 0.22, h));
    let sun_col = mix(g.sun_col.rgb * 1.15 + vec3<f32>(0.1, 0.12, 0.05), g.neon_a.rgb, smoothstep(0.62, 0.24, h));
    col = mix(col, sun_col * 1.35, sun_m * cut);
    // neon frame
    let bx = max(smoothstep(0.06, 0.025, u), smoothstep(0.94, 0.975, u));
    let by = max(smoothstep(0.10, 0.055, h), smoothstep(0.90, 0.945, h));
    let border = clamp(max(bx, by), 0.0, 1.0);
    col = mix(col, accent * 1.4, border * 0.95);
    // flicker
    col *= 0.92 + 0.08 * sin(time * 11.0 + u * 23.0) * sin(time * 5.3 + h * 17.0);
    return col * 1.45;
}

fn hemi_light_for(n: vec3<f32>) -> vec3<f32> {
    let low = g.sky_hi.rgb * 1.15 + g.sky_hor.rgb * 0.10 + vec3<f32>(0.05, 0.045, 0.04);
    let high = g.sky_lo.rgb * 0.48 + g.sky_hi.rgb * 0.85 + g.sky_hor.rgb * 0.14 + vec3<f32>(0.05, 0.08, 0.06);
    let raw = mix(low, high, clamp(n.y * 0.5 + 0.5, 0.0, 1.0));
    let lum = dot(raw, vec3<f32>(0.299, 0.587, 0.114));
    return mix(raw, vec3<f32>(lum) * 1.14, 0.52);
}

fn sun_direct() -> vec3<f32> {
    return g.sun_col.rgb * (0.35 + 0.65 * sun_pow());
}

// Natural terrain (kind -6): procedural grass / dry patches / sand / snow / soil.
fn terrain_shade(in: VOut, sun: vec3<f32>, vis: f32) -> vec3<f32> {
    let n0 = normalize(in.normal);
    let v = normalize(g.cam_pos.xyz - in.world);
    let l = normalize(sun + vec3<f32>(0.0, 0.25, 0.0));
    let p = in.world.xz;
    let base = in.color.rgb;
    let mx = max(base.r, max(base.g, base.b));
    let mn = min(base.r, min(base.g, base.b));
    let sat = (mx - mn) / max(mx, 1e-4);
    let lum = dot(base, vec3<f32>(0.299, 0.587, 0.114));

    let t0 = noise_sample(p * 0.021 + vec2<f32>(0.17, 0.43));
    let t1 = noise_sample(p * 0.118 + vec2<f32>(0.61, 0.29));
    let mm = micro_sample(p * 0.36);
    let mm2 = micro_sample(p * 1.27);
    let gr = mat_sample(2, p * 0.17 + vec2<f32>(0.13, 0.07));
    let gr2 = mat_sample(2, p * 0.61 + vec2<f32>(0.41, 0.29));
    let st = mat_sample(3, p * 0.23 + vec2<f32>(0.55, 0.31));
    let ground_a = gr.a * 0.55 + gr2.a * 0.45;
    let huge = spread(t0.r * 0.62 + t0.g * 0.38, 2.2);
    let med = spread(t1.r * 0.55 + t0.b * 0.45, 2.2);
    let fine = spread(t1.g * 0.60 + t1.b * 0.40, 1.9);
    let micro = spread(t1.a * 0.60 + t0.a * 0.40, 1.9);

    let snow_base = smoothstep(0.50, 0.66, lum) * (1.0 - smoothstep(0.02, 0.09, base.r - base.b)) * (1.0 - smoothstep(0.36, 0.55, sat));
    let snow_theme = clamp(g.extra_c.y, 0.0, 1.0);
    let flat_w = smoothstep(0.28, 0.68, n0.y);
    let snow_theme_w = snow_theme * clamp(flat_w * (0.66 + 0.55 * (huge - 0.5) + 0.30 * (med - 0.5)), 0.0, 1.0);
    let snow_w = clamp(snow_base + snow_theme_w * (1.0 - snow_base), 0.0, 1.0);
    let grass_w = (1.0 - snow_w) * smoothstep(0.015, 0.06, base.g - base.r) * smoothstep(0.03, 0.09, base.g - base.b);
    let sand_w = (1.0 - snow_w) * (1.0 - grass_w) * smoothstep(0.05, 0.14, base.r - base.b) * smoothstep(0.0, 0.35, base.r - base.g + 0.08);
    let soil_w = clamp(1.0 - snow_w - grass_w - sand_w, 0.0, 1.0);
    let dry = smoothstep(0.38, 0.62, huge + (med - 0.5) * 0.22);

    var albedo = base;
    // grass: lush green in hollows, sun-dried straw on crests, fine clumping
    let lush = base * vec3<f32>(0.86, 0.94, 0.80);
    let straw = mix(base * vec3<f32>(1.42, 1.18, 0.78), vec3<f32>(0.22, 0.185, 0.075), 0.46);
    let gcol = mix(lush, straw, dry * 0.78) * (0.68 + 0.48 * fine) * (0.80 + 0.32 * med) * (0.80 + 0.40 * ground_a);
    albedo = mix(albedo, gcol, grass_w);
    // snow: blue-white with soft drift variation
    let drift = smoothstep(0.30, 0.70, huge);
    let scol = mix(
        base * (0.66 + 0.13 * fine + 0.10 * drift) + vec3<f32>(0.012, 0.030, 0.060) * med,
        vec3<f32>(0.74, 0.79, 0.88) * (0.84 + 0.16 * fine + 0.10 * drift) + vec3<f32>(0.010, 0.020, 0.045) * med,
        snow_theme * 0.88
    );
    albedo = mix(albedo, scol, snow_w);
    // sand: fine grain and wind ripples
    let ripple = sin(p.x * 1.2 + p.y * 0.45 + med * 2.6) * 0.5 + 0.5;
    let sandc = base * (0.88 + 0.12 * fine + 0.08 * ripple) * (0.87 + 0.22 * med) * (0.92 + 0.16 * mm.a);
    albedo = mix(albedo, mix(sandc, sandc * vec3<f32>(1.08, 0.96, 0.82), dry * 0.4), sand_w);
    // soil / gravel / concrete shelf
    let soilc = mix(base * 1.12, base * 0.70, smoothstep(0.35, 0.75, med)) * (0.80 + 0.32 * fine) * (0.72 + 0.56 * ground_a);
    let pebble = smoothstep(0.70, 0.90, micro);
    let pebble_c = soilc + base * pebble * 0.38 + vec3<f32>(0.06, 0.055, 0.05) * pebble;
    albedo = mix(albedo, pebble_c, soil_w);

    // steep faces turn into exposed rock
    let slope = 1.0 - clamp(n0.y, 0.0, 1.0);
    let rockw = smoothstep(0.20, 0.52, slope) * (1.0 - snow_w * 0.55);
    let gray = dot(base, vec3<f32>(0.333));
    let rockc = mix(vec3<f32>(gray) * vec3<f32>(0.78, 0.74, 0.68), base * 0.78, 0.28) * (0.72 + 0.36 * fine) * (0.70 + 0.60 * st.a);
    albedo = mix(albedo, rockc, rockw);

    // detail normal: real ground/stone tiles + synthetic micro, softened on snow
    let dn = (vec2<f32>(mm.r, mm.g) * 2.0 - 1.0) * 0.36
        + (vec2<f32>(mm2.r, mm2.g) * 2.0 - 1.0) * 0.24
        + (vec2<f32>(gr.r, gr.g) * 2.0 - 1.0) * 0.44
        + (vec2<f32>(gr2.r, gr2.g) * 2.0 - 1.0) * 0.28
        + (vec2<f32>(st.r, st.g) * 2.0 - 1.0) * rockw * 0.40;
    let bump_k = (0.26 * (grass_w * 1.1 + soil_w + sand_w * 0.75 + rockw * 0.6) + 0.085 * snow_w) * (0.65 + 0.60 * fine);
    let n = perturb(n0, dn, bump_k);

    let nl = dot(n, l);
    let ndl = max(nl, 0.0);
    let wrap = clamp((nl + 0.18) / 1.18, 0.0, 1.0);
    let hemi = hemi_light_for(n);
    let sunc = sun_direct() * vis;
    let trans = (grass_w * 0.10 + snow_w * 0.04) * wrap;
    var col = albedo * (hemi * (0.86 + 0.10 * mm.a) * mix(0.36, 1.0, vis) + sunc * (ndl * 1.02 + trans));
    let h = normalize(l + v);
    let spec = pow(max(dot(n, h), 0.0), mix(18.0, 64.0, snow_w)) * (0.035 + 0.16 * snow_w + 0.03 * rockw + 0.02 * sand_w) * smoothstep(0.0, 0.12, ndl);
    col += sunc * spec;
    let glint = smoothstep(0.78, 0.94, spread(mm.b * 0.55 + mm2.b * 0.45, 2.0)) * snow_w;
    col += sunc * glint * ndl * 0.22;
    return col;
}

// Rock, cliffs, mountains (kind -7): strata, cracks and snow caps.
fn rock_shade(in: VOut, sun: vec3<f32>, vis: f32) -> vec3<f32> {
    let n0 = normalize(in.normal);
    let v = normalize(g.cam_pos.xyz - in.world);
    let l = normalize(sun + vec3<f32>(0.0, 0.25, 0.0));
    let p = in.world.xz;
    let y = in.world.y;
    let base = in.color.rgb;
    let rn = noise_sample(vec2<f32>(p.x * 0.045 + y * 0.02, p.y * 0.045 - y * 0.015));
    let rn2 = noise_sample(vec2<f32>(p.x * 0.19 + y * 0.11, p.y * 0.19 - y * 0.07));
    let rm = micro_sample(vec2<f32>(p.x * 0.42 + y * 0.23, p.y * 0.42 - y * 0.17));
    let rm2 = micro_sample(vec2<f32>(p.x * 1.30 + y * 0.90, p.y * 1.30 - y * 0.70));
    let mr = mat_sample(3, vec2<f32>(p.x * 0.15 + y * 0.09, p.y * 0.15 - y * 0.07));
    let mr2 = mat_sample(3, vec2<f32>(p.x * 0.47 - y * 0.15, p.y * 0.47 + y * 0.21));
    let rock_a = mr.a * 0.58 + mr2.a * 0.42;
    let rock_r = mr.b * 0.58 + mr2.b * 0.42;
    let large = spread(rn.r * 0.6 + rn.g * 0.4, 2.2);
    let med = spread(rn2.r, 2.3);
    let fine = spread(rn2.g * 0.6 + rm2.b * 0.4, 2.0);
    let strata = sin(y * 0.95 + large * 4.2 + p.y * 0.035) * 0.5 + 0.5;
    let crack = (1.0 - smoothstep(0.015, 0.06, abs(rn2.b - 0.5))) * smoothstep(0.40, 0.72, rn.a);
    let mx = max(base.r, max(base.g, base.b));
    let mn = min(base.r, min(base.g, base.b));
    let lum = dot(base, vec3<f32>(0.299, 0.587, 0.114));
    let sat = (mx - mn) / max(mx, 1e-4);
    let snow_w = smoothstep(0.50, 0.68, lum) * (1.0 - smoothstep(0.10, 0.26, sat));
    let cav = mix(0.72, 1.10, rock_a * 0.56 + rm.a * 0.26 + rm2.a * 0.18);
    var albedo = base * cav * (0.72 + 0.38 * rock_a) * (0.80 + 0.30 * med + 0.14 * (strata - 0.5) + 0.16 * (fine - 0.5));
    albedo *= 1.0 - crack * 0.34;
    albedo = mix(albedo, base * (0.68 + 0.12 * fine + 0.08 * med) * mix(0.84, 1.05, rm.a), snow_w);
    let dn = (vec2<f32>(rm.r, rm.g) * 2.0 - 1.0) * 0.34
        + (vec2<f32>(rm2.r, rm2.g) * 2.0 - 1.0) * 0.24
        + (vec2<f32>(mr.r, mr.g) * 2.0 - 1.0) * 0.56
        + (vec2<f32>(mr2.r, mr2.g) * 2.0 - 1.0) * 0.32;
    let n = perturb(n0, dn, mix(0.38, 0.07, snow_w) * (1.0 - crack * 0.35));
    let nl = dot(n, l);
    let ndl = max(nl, 0.0);
    let hemi = hemi_light_for(n);
    let sunc = sun_direct() * vis;
    var col = albedo * (hemi * 0.90 * mix(0.38, 1.0, vis) + sunc * ndl * 1.08);
    let h = normalize(l + v);
    let spec = pow(max(dot(n, h), 0.0), mix(24.0, 70.0, snow_w)) * (0.05 + 0.18 * snow_w) * (0.55 + 0.90 * (1.0 - rock_r)) * ndl;
    col += sunc * spec;
    col *= 0.86 + 0.14 * smoothstep(0.1, 0.7, ndl + strata * 0.25);
    return col;
}

// Foliage (kind -8): leaf clumps, wrapped diffuse, back-lit translucency, snow caps.
fn foliage_shade(in: VOut, sun: vec3<f32>, vis: f32) -> vec3<f32> {
    let n0 = normalize(in.normal);
    let v = normalize(g.cam_pos.xyz - in.world);
    let l = normalize(sun + vec3<f32>(0.0, 0.25, 0.0));
    let base = in.color.rgb;
    let mx = max(base.r, max(base.g, base.b));
    let mn = min(base.r, min(base.g, base.b));
    let lum = dot(base, vec3<f32>(0.299, 0.587, 0.114));
    let sat = (mx - mn) / max(mx, 1e-4);
    let snow_base = smoothstep(0.55, 0.72, lum) * (1.0 - smoothstep(0.08, 0.20, sat));
    let p = in.world.xz * 1.35 + vec2<f32>(in.world.y * 0.8, in.world.y * 0.55);
    let t0 = noise_sample(p * 0.38);
    let t1 = noise_sample(p * 1.42 + vec2<f32>(0.37, 0.23));
    let mf = micro_sample(p * 3.1);
    let l1 = spread(t0.r * 0.6 + t0.g * 0.4, 2.2);
    let l2 = spread(t1.g * 0.55 + t1.b * 0.45, 2.4);
    let leaf = l1 * 0.55 + l2 * 0.45;
    // winter themes: white snow clumps on the crown of conifers and bushes
    let snow_theme = clamp(g.extra_c.y, 0.0, 1.0);
    let crest = smoothstep(0.46, 0.82, l1 * 0.55 + l2 * 0.45);
    let snow_dust = snow_theme * crest * 0.90;
    let snow_w = clamp(snow_base + snow_dust, 0.0, 1.0);
    let leaf_mul = mix(0.66 + 0.68 * leaf, 0.95 + 0.10 * l1, snow_w) * mix(0.86, 1.08, mf.a);
    let albedo = mix(base * leaf_mul, vec3<f32>(0.74, 0.80, 0.90) * (0.90 + 0.14 * l1), clamp(snow_dust * 1.05, 0.0, 0.92));
    let dn = (vec2<f32>(mf.r, mf.g) * 2.0 - 1.0) * 0.70 + (vec2<f32>(t1.r, t1.a) - vec2<f32>(0.5)) * 0.80;
    let N = perturb(n0, dn, 0.42 * (1.0 - snow_w * 0.75));
    let nl = dot(N, l);
    let wrap = clamp((nl + 0.38) / 1.38, 0.0, 1.0);
    let ndl = max(nl, 0.0);
    let hemi = hemi_light_for(N);
    let sunc = sun_direct() * vis;
    let occ = mix(0.58, 1.0, clamp(N.y * 0.5 + 0.5, 0.0, 1.0)) * mix(0.80, 1.06, mf.a);
    var col = albedo * (hemi * mix(0.78, 0.94, snow_w) * occ * mix(0.65, 1.0, vis) + sunc * (wrap * 0.86 + ndl * 0.24));
    let back = pow(max(dot(-v, sun), 0.0), 3.0);
    col += albedo * sun_glow() * back * (0.22 + 0.20 * leaf) * (1.0 - snow_w * 0.6);
    let h = normalize(l + v);
    let spec = pow(max(dot(N, h), 0.0), 28.0) * (0.05 + 0.14 * snow_w) * wrap;
    col += sunc * spec;
    let glint = smoothstep(0.60, 0.88, l2) * snow_w;
    col += sunc * glint * 0.32 * max(nl + 0.25, 0.0);
    return col;
}

// Sculta props: PBR (kind -9), glass (kind -10), emissive (kind -11).
fn prop_pbr(in: VOut, vis: f32) -> vec3<f32> {
    let base = in.color.rgb;
    let metal = clamp(in.uv.x, 0.0, 1.0);
    let rough0 = clamp(in.uv.y, 0.04, 1.0);
    let sun = normalize(g.sun_dir.xyz);
    let l = normalize(sun + vec3<f32>(0.0, 0.22, 0.0));
    let v = normalize(g.cam_pos.xyz - in.world);
    let n0 = normalize(in.normal);
    let uvp = vec2<f32>(in.world.x + in.world.z * 0.62, in.world.y * 0.95 + in.world.z * 0.40);
    let mp = micro_sample(uvp * 0.85);
    let mp2 = micro_sample(uvp * 2.6);
    let rough = clamp(rough0 * (0.78 + 0.44 * mp.b), 0.04, 1.0);
    let dn = (vec2<f32>(mp.r, mp.g) * 2.0 - 1.0) * 0.60 + (vec2<f32>(mp2.r, mp2.g) * 2.0 - 1.0) * 0.45;
    let n = perturb(n0, dn, 0.28 * (1.0 - rough0 * 0.55));
    let ndl = max(dot(n, l), 0.0);
    let ndv = max(dot(n, v), 1e-3);
    let h = normalize(l + v);
    let ndh = max(dot(n, h), 0.0);
    let vdh = max(dot(v, h), 0.0);
    let sun_col = g.sun_col.rgb * 2.1 * (0.32 + 0.68 * sun_pow()) * vis;
    let hemi = hemi_light_for(n);
    let f0 = mix(vec3<f32>(0.04), base, metal);
    let cavity = mix(0.80, 1.06, mp.a * 0.6 + mp2.a * 0.4);
    let diffuse = base * (1.0 - metal) * cavity;
    var col = diffuse * (hemi * mix(0.65, 1.0, vis) + sun_col * ndl * 0.46);
    let a = max(rough * rough, 0.0025);
    let D = d_ggx(ndh, a);
    let G = g_schlick(ndv, ndl, rough);
    let F = f_schlick(vdh, f0);
    col += F * D * G / (4.0 * ndv + 1e-3) * sun_col * ndl * 0.85;
    let r = reflect(-v, n);
    let env = env_sky(r);
    let f_env = f_schlick(ndv, f0);
    let amb = g.sky_hi.rgb * 0.9 + g.sky_lo.rgb * 0.45 + vec3<f32>(0.02);
    let env_rough = mix(env, amb, clamp(rough * rough, 0.0, 1.0) * 0.8);
    let env_occ = mix(1.0, 0.42, clamp(n.y * -0.5 + 0.5, 0.0, 1.0));
    col += env_rough * f_env * env_occ * mix(1.05, 0.42, rough) * cavity;
    // grazing sky sheen (subtle, keeps flat walls readable)
    let rim = pow(1.0 - ndv, 3.5);
    col += mix(g.sky_hi.rgb, g.sky_lo.rgb, 0.4) * rim * 0.12 * (0.35 + 0.65 * max(n.y, 0.0)) * (0.4 + 0.6 * metal);
    // lightning flash brightens props briefly
    col += diffuse * vec3<f32>(0.65, 0.74, 0.95) * g.neon_a.w * 0.55;
    return min(col, vec3<f32>(6.0));
}

fn prop_glass(in: VOut) -> vec3<f32> {
    let base = in.color.rgb;
    let sun = normalize(g.sun_dir.xyz);
    let l = normalize(sun + vec3<f32>(0.0, 0.22, 0.0));
    let v = normalize(g.cam_pos.xyz - in.world);
    let n = normalize(in.normal);
    let ndv = clamp(dot(n, v), 0.0, 1.0);
    let fres = pow(1.0 - ndv, 3.0);
    let r = reflect(-v, n);
    let env = env_sky(r);
    let h = normalize(l + v);
    let spec = pow(max(dot(n, h), 0.0), 120.0);
    let ndl = max(dot(n, l), 0.0);
    var col = base * (hemi_light_for(n) * 0.45 + sun_direct() * ndl * 0.35);
    col += env * (0.24 + 0.82 * fres);
    col += mix(g.sun_col.rgb, vec3<f32>(1.0, 0.85, 0.7), 0.4) * spec * 1.5 * (0.35 + 0.65 * sun_pow());
    return min(col, vec3<f32>(6.0));
}

fn prop_emit(in: VOut) -> vec3<f32> {
    let base = in.color.rgb;
    let v = normalize(g.cam_pos.xyz - in.world);
    let n = normalize(in.normal);
    let ndv = clamp(dot(n, v), 0.0, 1.0);
    let pulse = 1.0 + 0.05 * sin(g.params.x * 2.3 + in.world.x * 0.7 + in.world.z * 0.5);
    var col = base * 2.2 * pulse;
    col += base * pow(1.0 - ndv, 2.0) * 0.35;
    return min(col, vec3<f32>(8.0));
}

// Sunset environment for paint / glass reflections: gradient, sun hotspot,
// neon city band on the horizon.
fn env_sky(r: vec3<f32>) -> vec3<f32> {
    let sun = normalize(g.sun_dir.xyz);
    let y = r.y;
    let hor = g.sky_hor.rgb * 1.42;
    let low = g.sky_lo.rgb * 1.37;
    let high = g.sky_hi.rgb * 1.6 + vec3<f32>(0.02);
    let zen = g.sky_zen.rgb * 1.6 + vec3<f32>(0.015);
    var c = mix(hor, low, smoothstep(-0.02, 0.12, y));
    c = mix(c, high, smoothstep(0.06, 0.34, y));
    c = mix(c, zen, smoothstep(0.28, 0.85, y));
    // neon city lights smeared along the horizon
    let az = atan2(r.x, r.z);
    let nb = g.water_d.w;
    if (nb > 0.01) {
        let band = exp(-pow((y - 0.035) / 0.06, 2.0));
        let neon = 0.5 + 0.5 * sin(az * 9.0 + 1.3);
        let neon2 = 0.5 + 0.5 * sin(az * 23.0 + 0.4);
        let city = mix(g.neon_a.rgb, g.neon_b.rgb, smoothstep(0.35, 0.65, neon));
        c += city * band * (0.22 + 0.55 * neon2) * nb;
    }
    // bright cloud streaks for paint to reflect
    let streak = smoothstep(0.55, 0.85, vnoise(vec2<f32>(az * 3.2, y * 9.0 + 4.0)));
    c += sun_glow() * streak * smoothstep(0.03, 0.16, y) * (1.0 - smoothstep(0.18, 0.42, y)) * 0.5 * clamp(g.sky_hi.w, 0.0, 1.0);
    // dark ground below the horizon
    let ground = g.road_c.rgb * 1.3 + vec3<f32>(0.02, 0.015, 0.03);
    c = mix(ground, c, smoothstep(-0.20, 0.0, y));
    // sun disc + halo
    let sd = max(dot(r, sun), 0.0);
    let glow = sun_glow();
    c += glow * pow(sd, 12.0) * 0.55 * (0.35 + 0.65 * sun_pow());
    c += mix(glow, vec3<f32>(1.0, 0.9, 0.75), 0.45) * smoothstep(0.9972, 0.9990, sd) * 4.0 * (0.35 + 0.65 * sun_pow());
    return c;
}

fn d_ggx(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return min(a2 / (3.14159 * d * d + 1e-5), 64.0);
}

fn g_schlick(ndv: f32, ndl: f32, rough: f32) -> f32 {
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let gv = ndv / (ndv * (1.0 - k) + k);
    let gl = ndl / (ndl * (1.0 - k) + k);
    return gv * gl;
}

fn f_schlick(cos_t: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - cos_t, 5.0);
}

@fragment
fn fs_world(in: VOut) -> @location(0) vec4<f32> {
    let time = g.params.x;
    let fog_start = g.params.y;
    let fog_end = g.params.z;
    let sun = normalize(g.sun_dir.xyz);
    let l = normalize(sun + vec3<f32>(0.0, 0.22, 0.0));
    let v = normalize(g.cam_pos.xyz - in.world);
    let n = normalize(in.normal);

    // soft blob shadow under cars (kind -4): no shadow lookup needed
    if (in.kind < -3.5 && in.kind > -4.5) {
        let d = length(in.uv);
        let a = in.color.a * (1.0 - smoothstep(0.35, 1.0, d));
        return vec4<f32>(0.012, 0.006, 0.03, a);
    }

    var lit = in.color.rgb;
    var special = true;
    var vis = 1.0;

    if (in.kind > -0.5) {
        special = false;
        vis = sun_shadow(in.world, n);
    } else if (in.kind > -1.5) {
        lit = road_shade(in, time, sun, sun_shadow(in.world, n));
    } else if (in.kind > -2.5) {
        // open water never receives cast shadows: skip the 9-tap PCF on the largest surface
        lit = sea_shade(in, time, sun, 1.0);
    } else if (in.kind > -3.5) {
        lit = building_shade(in, sun, sun_shadow(in.world, n));
    } else if (in.kind > -5.5) {
        lit = billboard_shade(in, time);
    } else if (in.kind > -6.5) {
        lit = terrain_shade(in, sun, sun_shadow(in.world, n));
    } else if (in.kind > -7.5) {
        lit = rock_shade(in, sun, sun_shadow(in.world, n));
    } else if (in.kind > -8.5) {
        lit = foliage_shade(in, sun, sun_shadow(in.world, n));
    } else if (in.kind > -9.5) {
        lit = prop_pbr(in, sun_shadow(in.world, n));
    } else if (in.kind > -10.5) {
        lit = prop_glass(in);
    } else {
        lit = prop_emit(in);
    }

    if (!special) {
        let emissive = clamp(in.kind, 0.0, 1.0);
        let dm = micro_sample(vec2<f32>(in.world.x + in.world.z, in.world.y) * 0.9);
        let base = in.color.rgb * mix(0.90, 1.06, dm.a);
        let ndl = max(dot(n, l), 0.0);
        let hemi = hemi_light_for(n);
        let nv = clamp(dot(n, v), 0.0, 1.0);
        let sun_col = sun_direct() * vis;
        lit = base * (hemi * mix(0.50, 1.0, vis) + sun_col * ndl);
        // soft neutral sky rim instead of the old neon-pink halo
        let rim = pow(1.0 - nv, 4.0) * 0.10 * max(n.y + 0.4, 0.0);
        lit += base * mix(g.sky_hor.rgb, g.sky_hi.rgb, 0.45) * rim;
        let h = normalize(l + v);
        let spec = pow(max(dot(n, h), 0.0), 28.0) * (0.05 + ndl * 0.22);
        lit += sun_col * spec * 0.42;
        lit += sky_gradient(reflect(-v, n)) * pow(1.0 - nv, 4.0) * 0.10;
        lit = min(lit, vec3<f32>(1.5));
        // emissive: static boost; kind > 1 marks LED rails (traveling glint + breathing).
        // uv.x carries arc-length s so the pulse runs along the road, not along world x+z.
        let led = clamp(in.kind - 1.0, 0.0, 1.0);
        let flow = led * pow(max(sin(time * 2.6 - in.uv.x * 0.42), 0.0), 14.0);
        let breathe = led * 0.14 * sin(time * 1.7 + in.uv.x * 0.09);
        let emit_k = 1.85 + breathe + flow * 0.8;
        lit = mix(lit, base * emit_k, emissive);
        // lightning brightens the scene briefly
        lit += base * vec3<f32>(0.65, 0.74, 0.95) * g.neon_a.w * 0.55;
    }

    let dist = length(in.world - g.cam_pos.xyz);
    let fog = clamp((dist - fog_start) / max(fog_end - fog_start, 1.0), 0.0, 1.0);
    let fog_t = fog * fog * (3.0 - 2.0 * fog);
    let to_sun = pow(max(dot(-v, sun), 0.0), 2.0);
    var fog_col = mix(g.fog_color.rgb, sun_glow(), to_sun * 0.35);
    fog_col += vec3<f32>(0.45, 0.52, 0.68) * g.neon_a.w * 0.35;
    var col = mix(lit, fog_col, fog_t);
    col += g.tint.rgb * g.tint.a * 0.25;
    return vec4<f32>(col, 1.0);
}

// ============================================================================
// Cars: PBR-ish shading with normal + roughness/metal detail maps, clearcoat.
// ============================================================================

@group(1) @binding(0) var car_tex: texture_2d<f32>;
@group(1) @binding(1) var car_detail: texture_2d<f32>;
@group(1) @binding(2) var car_samp: sampler;

struct Transform {
    model: mat4x4<f32>,
    extra: vec4<f32>,
};
@group(2) @binding(0) var<uniform> xf: Transform;

@vertex
fn vs_shadow_model(v: VIn) -> @builtin(position) vec4<f32> {
    return g.shadow_vp * (xf.model * vec4<f32>(v.pos, 1.0));
}

struct MOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) mat: vec4<u32>,
    @location(5) local: vec3<f32>,
}

@vertex
fn vs_model(v: VIn) -> MOut {
    let bits = bitcast<u32>(v.kind);
    var o: MOut;
    let wp = xf.model * vec4<f32>(v.pos, 1.0);
    o.clip = g.view_proj * wp;
    o.world = wp.xyz;
    o.normal = (xf.model * vec4<f32>(v.normal, 0.0)).xyz;
    o.color = v.color;
    o.uv = v.uv;
    o.mat = vec4<u32>(bits & 15u, (bits >> 4u) & 255u, (bits >> 12u) & 255u, (bits >> 20u) & 255u);
    o.local = v.pos;
    return o;
}

// Car lamp shading: soft lens artwork / gradient instead of a flat bright quad.
// Keeps the emitter hue, caps radiance so bloom produces a halo (not a white
// clipped box) and feathers grazing lens edges.
fn car_emissive(base: vec3<f32>, local: vec3<f32>, ndv: f32, has_tex: bool, rough: f32, hd: f32) -> vec3<f32> {
    let lum = max(dot(base, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0);
    let mx = max(base.r, max(base.g, base.b));
    let mn = min(base.r, min(base.g, base.b));
    let sat = (mx - mn) / max(mx, 1e-4);

    // glTF car-local frame: +Z is the nose, -Z the tail.
    let rear = smoothstep(0.60, 1.15, -local.z);
    let front = smoothstep(0.60, 1.15, local.z);
    let neutral = 1.0 - smoothstep(0.10, 0.32, sat);

    let head_tint = vec3<f32>(1.0, 0.80, 0.55);
    let tail_tint = vec3<f32>(1.0, 0.050, 0.028);
    var tint = base / max(mx, 1e-4);
    tint = mix(tint, head_tint, neutral * front);
    tint = mix(tint, tail_tint, neutral * rear);
    tint = select(tint, mix(head_tint, tail_tint, rear), mx < 0.01);

    // Texture lens artwork shapes the glow with smooth AA edges.
    let lens = select(1.0, smoothstep(0.008, 0.40, lum), has_tex);
    let detail = select(0.74, 0.40 + 0.72 * smoothstep(0.015, 0.70, lum), has_tex);

    // Feather grazing lens edges; the core stays saturated and readable.
    let ndv_k = clamp(ndv, 0.0, 1.0);
    let glass = mix(0.46, 1.0, smoothstep(0.02, 0.70, ndv_k));

    // Subtle LED rib structure along the lamp height, faded when sub-pixel.
    let phase = local.y * 34.0 + local.x * 2.2;
    let cell = fract(phase);
    let seam = 1.0 - smoothstep(0.0, 0.16, min(cell, 1.0 - cell));
    let fw = fwidth(phase);
    let rib_amt = (1.0 - smoothstep(0.25, 0.75, fw)) * mix(0.07, 0.13, hd);
    let ribs = 1.0 - seam * rib_amt;

    let pulse = 0.96 + 0.04 * sin(g.params.x * 2.2 + local.x * 1.7 + local.z * 1.1);
    // Roughness slightly softens the emitter (diffuser lens vs clear bulb).
    let diffuse_k = mix(1.0, 0.82, clamp(rough, 0.0, 1.0));
    let peak = mix(1.62, 1.92, hd) * diffuse_k;
    var e = tint * (lens * detail * glass * ribs * pulse * peak);
    // Centre-weighted sheen in the same hue (depth, never a white core).
    e += tint * lens * (0.08 + 0.06 * hd) * peak * smoothstep(0.45, 1.0, ndv_k);
    return min(e, vec3<f32>(mix(2.0, 2.35, hd)));
}

@fragment
fn fs_model(in: MOut) -> @location(0) vec4<f32> {
    let hd = hd_k();
    let n_geo = normalize(in.normal);
    let vis = sun_shadow(in.world, n_geo);
    let flags = in.mat.x;
    let metal_f = f32(in.mat.y) / 255.0;
    let rough_f = f32(in.mat.z) / 255.0;
    let em_f = f32(in.mat.w) / 255.0;
    let has_tex = (flags & 1u) != 0u;
    let has_detail = (flags & 2u) != 0u;
    let clearcoat = (flags & 4u) != 0u;
    let is_wheel = xf.extra.a < 0.0;
    let is_em = em_f > 0.01;

    let uv = in.uv;
    var base = in.color.rgb;
    if (has_tex) {
        base = textureSample(car_tex, car_samp, uv).rgb * in.color.rgb;
    }
    // Body paint override (linear albedo, keeps texture shading / livery chroma).
    if (clearcoat && xf.extra.a > 0.0 && !is_em) {
        let k = clamp(xf.extra.a, 0.0, 1.0);
        let paint = xf.extra.rgb;
        let lum = max(dot(base, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0);
        if (has_tex) {
            // Neutral paint areas take the new colour; bright/dark texture
            // shading and saturated livery decals stay intact.
            let chroma = length(base - vec3<f32>(lum));
            let paint_area = 1.0 - smoothstep(0.07, 0.26, chroma);
            let shade = clamp(0.52 + lum * 1.05, 0.30, 1.25);
            base = mix(base, paint * shade, paint_area * k);
        } else {
            // Flat stock paint panels: pure linear repaint, slightly toned to
            // avoid over-bright diffuse on white/light paints.
            base = mix(base, paint * 0.90, k);
        }
    }
    // Wheel finish override: tint bright rim pixels, keep dark tyres.
    if (is_wheel && xf.extra.a < 0.0 && !is_em && rough_f >= 0.35) {
        let k = clamp(-xf.extra.a, 0.0, 1.0);
        let lum = dot(base, vec3<f32>(0.2126, 0.7152, 0.0722));
        let is_rim = select(0.0, 1.0, lum > 0.035);
        let rim_col = xf.extra.rgb * clamp(lum * 1.15, 0.10, 1.10);
        base = mix(base, rim_col, k * is_rim);
    }
    var metal = metal_f;
    var rough = clamp(rough_f, 0.045, 1.0);
    var n_ts = vec2<f32>(0.0);
    var cavity = 1.0;
    if (has_detail) {
        let duv = vec2<f32>(uv.x * 0.5, uv.y);
        let d1 = textureSample(car_detail, car_samp, duv);
        let d2 = textureSample(car_detail, car_samp, duv + vec2<f32>(0.5, 0.0));
        n_ts = d1.rg * 2.0 - 1.0;
        rough = clamp(rough * max(d1.b, 0.25), 0.045, 1.0);
        metal = clamp(metal * d2.r, 0.0, 1.0);
        cavity = 0.84 + 0.18 * smoothstep(0.10, 0.92, d1.b);
    }

    var N = n_geo;
    if (has_detail) {
        // cotangent frame from screen-space derivatives (no tangent attribute in vcar)
        let dp1 = dpdx(in.world);
        let dp2 = dpdy(in.world);
        let duv1 = dpdx(uv);
        let duv2 = dpdy(uv);
        let dp2perp = cross(dp2, n_geo);
        let dp1perp = cross(n_geo, dp1);
        let T = dp2perp * duv1.x + dp1perp * duv2.x;
        let B = dp2perp * duv1.y + dp1perp * duv2.y;
        let invmax = inverseSqrt(max(max(dot(T, T), dot(B, B)), 1e-12));
        let nt = normalize(vec3<f32>(n_ts.x * 0.85, -n_ts.y * 0.85, 1.0));
        N = normalize(T * (nt.x * invmax) + B * (nt.y * invmax) + n_geo * nt.z);
    }

    let sun = normalize(g.sun_dir.xyz);
    let l = normalize(sun + vec3<f32>(0.0, 0.22, 0.0));
    let v = normalize(g.cam_pos.xyz - in.world);
    let ndl_raw = dot(N, l);
    let ndl = max(ndl_raw, 0.0);
    let ndv = max(dot(N, v), 1e-3);
    let h = normalize(l + v);
    let ndh = max(dot(N, h), 0.0);
    let vdh = max(dot(v, h), 0.0);

    let sun_col = g.sun_col.rgb * 2.2 * (0.32 + 0.68 * sun_pow()) * vis;
    // Neutralised hemisphere keeps factory/paint colours faithful (no blue/pink cast).
    let hemi = hemi_light_for(N);

    // Analytic contact/ambient occlusion: ground proximity, underside and panel cavity.
    var ao = cavity;
    if (!is_wheel) {
        ao *= mix(0.60, 1.0, smoothstep(0.02, 0.55, in.local.y));
    }
    ao *= mix(0.70, 1.0, clamp(N.y * 0.5 + 0.55, 0.0, 1.0));

    let f0 = mix(vec3<f32>(0.04), base, metal);
    let diffuse = base * (1.0 - metal);

    // direct sun (Lambert + GGX specular)
    var col = diffuse * (hemi * mix(0.52, 1.0, vis) * ao + sun_col * ndl * 0.40 * mix(0.78, 1.0, ao));
    let a = max(rough * rough, 0.002);
    let D = d_ggx(ndh, a);
    let G = g_schlick(ndv, ndl, rough);
    let F = f_schlick(vdh, f0);
    let spec = F * D * G / (4.0 * ndv + 1e-3) * sun_col * ndl * mix(0.82, 0.92, hd);
    col += min(spec, vec3<f32>(3.5));

    // environment reflections (roughness-perturbed direction + ambient)
    let r = reflect(-v, N);
    let rough2 = clamp(rough * rough, 0.0, 1.0);
    let r_env = normalize(mix(r, N, rough2 * 0.42));
    let env = env_sky(r_env);
    let f_env = f_schlick(ndv, f0);
    let amb_avg = g.sky_hi.rgb * 1.05 + g.sky_lo.rgb * 0.42 + g.sky_hor.rgb * 0.16 + vec3<f32>(0.02);
    let env_rough = mix(env, amb_avg, rough2 * 0.72);
    let env_occl = mix(1.0, 0.42, clamp(N.y * -0.5 + 0.5, 0.0, 1.0));
    col += env_rough * f_env * env_occl * ao * mix(1.05, 0.48, rough);

    // clearcoat paint layer (Fresnel-weighted, energy restrained)
    if (clearcoat && !is_em) {
        let coat = 1.0 - metal * 0.65;
        let f_cc = 0.04 + 0.96 * pow(1.0 - ndv, 5.0);
        let env_cc = env_sky(normalize(mix(r, N, rough2 * 0.12)));
        col += env_cc * f_cc * 0.62 * coat * ao;
        let cc_pow = mix(150.0, 280.0, hd);
        col += sun_col * pow(ndh, cc_pow) * mix(0.95, 1.25, hd) * coat * ndl * ao;
        // clearcoat slightly attenuates the base layer at grazing angles
        col *= 1.0 - 0.22 * f_cc * coat;
    }

    // restrained neutral rim/bounce fill (no neon/rim wash on factory paint)
    let rim = pow(1.0 - ndv, 3.5);
    let rim_raw = mix(g.sky_hor.rgb, g.sky_hi.rgb, 0.5);
    let rim_lum = dot(rim_raw, vec3<f32>(0.299, 0.587, 0.114));
    let rim_fill = mix(rim_raw, vec3<f32>(rim_lum), 0.62);
    col += rim_fill * rim * (0.09 + 0.20 * max(N.y, 0.0)) * ao;
    let back = max(dot(N, normalize(vec3<f32>(-l.x, 0.15, -l.z))), 0.0);
    col += (sun_glow() * 0.18 + rim_fill * 0.35) * back * rim * 0.10;
    col += sun_glow() * pow(max(dot(r, sun), 0.0), 8.0) * 0.08 * (0.4 + 0.6 * metal) * (0.35 + 0.65 * sun_pow());

    // glassy / emissive materials baked per vertex
    if (is_em) {
        let e = clamp(em_f / 0.85, 0.0, 1.0);
        let glow = car_emissive(base, in.local, dot(N, v), has_tex, rough_f, hd);
        col = mix(col, glow, e);
    }

    let dist = length(in.world - g.cam_pos.xyz);
    let fog = clamp((dist - g.params.y) / max(g.params.z - g.params.y, 1.0), 0.0, 1.0);
    let f = fog * fog * (3.0 - 2.0 * fog);
    let to_sun = pow(max(dot(-v, sun), 0.0), 2.0);
    let fog_col = mix(g.fog_color.rgb, sun_glow(), to_sun * 0.35);
    var outc = mix(col, fog_col, f);
    outc += g.tint.rgb * g.tint.a * 0.25;
    outc += base * vec3<f32>(0.5, 0.58, 0.75) * g.neon_a.w * 0.35 * (1.0 - select(0.0, 1.0, is_em));
    return vec4<f32>(outc, 1.0);
}

@fragment
fn fs_glass(in: MOut) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let v = normalize(g.cam_pos.xyz - in.world);
    let sun = normalize(g.sun_dir.xyz);
    let nv = clamp(dot(n, v), 0.0, 1.0);
    let fres = pow(1.0 - nv, 3.0);
    let r = reflect(-v, n);
    let env = env_sky(r);
    let h = normalize(sun + v);
    let spec = pow(max(dot(n, h), 0.0), 180.0);
    var col = g.sky_zen.rgb * 0.55 + g.sky_hi.rgb * 0.18 + vec3<f32>(0.01, 0.02, 0.04) + env * (0.34 + 0.75 * fres);
    col += mix(g.sun_col.rgb, vec3<f32>(1.0, 0.85, 0.7), 0.4) * spec * 0.65;
    let dist = length(in.world - g.cam_pos.xyz);
    let fog = clamp((dist - g.params.y) / max(g.params.z - g.params.y, 1.0), 0.0, 1.0);
    let f = fog * fog * (3.0 - 2.0 * fog);
    col = mix(col, g.fog_color.rgb, f);
    col += g.tint.rgb * g.tint.a * 0.25;
    let alpha = mix(0.58, 0.94, fres);
    return vec4<f32>(col, alpha);
}

// ============================================================================
// Post-processing: bloom (threshold + separable gaussian) + ACES + grade.
// ============================================================================

struct PostU {
    dir: vec4<f32>, // xy = texel step, z = threshold, w = encode sRGB flag
    fx: vec4<f32>,  // x = speed 0..1, y = nitro 0..1
    sun: vec4<f32>, // xy = sun screen uv, z = visibility, w = time
};
@group(1) @binding(0) var post_tex0: texture_2d<f32>;
@group(1) @binding(1) var post_tex1: texture_2d<f32>;
@group(1) @binding(2) var post_samp: sampler;
@group(1) @binding(3) var<uniform> pu: PostU;

struct POut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_post(@builtin(vertex_index) i: u32) -> POut {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = pts[i];
    var o: POut;
    o.clip = vec4<f32>(p, 0.0, 1.0);
    o.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return o;
}

@fragment
fn fs_bright(in: POut) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(post_tex0));
    var c = vec3<f32>(0.0);
    c += textureSample(post_tex0, post_samp, in.uv + px * vec2<f32>(-0.5, -0.5)).rgb;
    c += textureSample(post_tex0, post_samp, in.uv + px * vec2<f32>(0.5, -0.5)).rgb;
    c += textureSample(post_tex0, post_samp, in.uv + px * vec2<f32>(-0.5, 0.5)).rgb;
    c += textureSample(post_tex0, post_samp, in.uv + px * vec2<f32>(0.5, 0.5)).rgb;
    c *= 0.25;
    let l = max(max(c.r, c.g), c.b);
    let t = pu.dir.z;
    let knee = 0.35;
    let soft = clamp(l - t + knee, 0.0, 2.0 * knee);
    let contrib = max(l - t, soft * soft / (4.0 * knee + 1e-4));
    let k = contrib / max(l, 1e-4);
    return vec4<f32>(c * k, 1.0);
}

@fragment
fn fs_blur(in: POut) -> @location(0) vec4<f32> {
    let d = pu.dir.xy;
    let hd = clamp(g.extra_c.w, 0.0, 1.0);
    if (hd > 0.5) {
        // 9-tap gaussian (sigma ~ 2.2 texels): smoother, wider halo without ghosting.
        var c = textureSample(post_tex0, post_samp, in.uv).rgb * 0.272;
        c += (textureSample(post_tex0, post_samp, in.uv + d * 1.5).rgb + textureSample(post_tex0, post_samp, in.uv - d * 1.5).rgb) * 0.216;
        c += (textureSample(post_tex0, post_samp, in.uv + d * 3.0).rgb + textureSample(post_tex0, post_samp, in.uv - d * 3.0).rgb) * 0.108;
        c += (textureSample(post_tex0, post_samp, in.uv + d * 4.5).rgb + textureSample(post_tex0, post_samp, in.uv - d * 4.5).rgb) * 0.0338;
        c += (textureSample(post_tex0, post_samp, in.uv + d * 6.0).rgb + textureSample(post_tex0, post_samp, in.uv - d * 6.0).rgb) * 0.0065;
        return vec4<f32>(c, 1.0);
    }
    var c = textureSample(post_tex0, post_samp, in.uv).rgb * 0.227027;
    c += (textureSample(post_tex0, post_samp, in.uv + d * 1.3846).rgb + textureSample(post_tex0, post_samp, in.uv - d * 1.3846).rgb) * 0.316216;
    c += (textureSample(post_tex0, post_samp, in.uv + d * 3.2308).rgb + textureSample(post_tex0, post_samp, in.uv - d * 3.2308).rgb) * 0.070270;
    return vec4<f32>(c, 1.0);
}

fn aces(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_post(in: POut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let d = uv - vec2<f32>(0.5);
    let speed = clamp(pu.fx.x, 0.0, 1.2);
    let nitro = clamp(pu.fx.y, 0.0, 1.0);
    let hd = clamp(pu.fx.z, 0.0, 1.0);
    // radial speed smear toward the edges (stronger on nitro)
    let edge = smoothstep(0.18, 0.72, length(d));
    let smear = (speed * speed * 0.014 + nitro * 0.020) * edge;
    var col = vec3<f32>(0.0);
    if (smear > 0.0006) {
        col = textureSample(post_tex0, post_samp, uv).rgb * 0.44;
        col += textureSample(post_tex0, post_samp, uv - d * smear).rgb * 0.32;
        col += textureSample(post_tex0, post_samp, uv - d * smear * 2.4).rgb * 0.24;
    } else {
        // mild chromatic aberration toward the edges
        let ca = 0.0022 + nitro * 0.003;
        let cr = textureSample(post_tex0, post_samp, uv + d * ca).r;
        let cg = textureSample(post_tex0, post_samp, uv).g;
        let cb = textureSample(post_tex0, post_samp, uv - d * ca).b;
        col = vec3<f32>(cr, cg, cb);
    }
    let bloom = textureSample(post_tex1, post_samp, uv).rgb;
    col += bloom * pu.dir.y * mix(1.0, 1.12, hd) * vec3<f32>(1.06, 0.98, 0.92);
    // wide anamorphic glint from the brightest parts of the bloom buffer
    if (pu.sun.z > 0.001) {
        let bxs = 0.006 + 0.012 * nitro;
        let streak = textureSample(post_tex1, post_samp, uv + vec2<f32>(bxs, 0.0)).rgb
            + textureSample(post_tex1, post_samp, uv - vec2<f32>(bxs, 0.0)).rgb
            + textureSample(post_tex1, post_samp, uv + vec2<f32>(bxs * 2.6, 0.0)).rgb
            + textureSample(post_tex1, post_samp, uv - vec2<f32>(bxs * 2.6, 0.0)).rgb;
        col += streak * 0.25 * vec3<f32>(0.80, 0.88, 1.10) * pu.sun.z * (0.25 + 0.4 * nitro);
        // volumetric sun shafts: scatter the quarter-res bright buffer toward the sun
        let to_sun = pu.sun.xy - uv;
        var rays = vec3<f32>(0.0);
        var wsum = 0.0;
        for (var i = 0; i < 6; i = i + 1) {
            let k = f32(i) / 5.0;
            let w = 1.0 - k * 0.8;
            rays += textureSample(post_tex1, post_samp, uv + to_sun * (k * 0.62)).rgb * w;
            wsum += w;
        }
        rays = rays / wsum;
        let fall = exp(-dot(to_sun, to_sun) * 1.35);
        col += rays * vec3<f32>(1.25, 1.02, 0.78) * pu.sun.z * (0.16 + 0.42 * fall);
    }

    // exposure + filmic curve
    col = aces(col * pu.fx.w);
    // gentle S-curve and restrained grade: natural saturation, neutral shadows, warm highlights
    col = mix(col, col * col * (vec3<f32>(3.0) - 2.0 * col), mix(0.36, 0.30, hd));
    let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
    col = mix(vec3<f32>(luma), col, mix(1.15, 1.10, hd));
    col += vec3<f32>(0.004, 0.006, 0.010) * (1.0 - smoothstep(0.0, 0.38, luma));
    col = mix(col, col * vec3<f32>(1.035, 1.0, 0.965), smoothstep(0.45, 0.95, luma));
    // vignette
    let vig = 1.0 - dot(d, d) * 0.64;
    col *= clamp(vig, 0.66, 1.0);
    if (pu.dir.w > 0.5) {
        col = pow(max(col, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    }
    // ---- weather overlay (screen-space, stateless): rain streaks and drifting snow
    let snow_a = clamp(g.extra_c.y, 0.0, 1.0);
    let rain_a = clamp(g.extra_c.z, 0.0, 1.0);
    let aspect = g.cam_right.w;
    if (rain_a > 0.01) {
        let t = pu.sun.w;
        var rsum = 0.0;
        for (var i = 0; i < 3; i = i + 1) {
            let fi = f32(i);
            let p = vec2<f32>(uv.x * aspect + uv.y * (0.14 + 0.05 * fi), uv.y);
            let col_x = p.x * (74.0 + fi * 31.0) + fi * 13.7;
            let ci = floor(col_x);
            let h = hash21(vec2<f32>(ci, fi * 7.1));
            let lane = fract(col_x) - 0.5;
            let speed = 3.4 + h * 2.4 + fi * 0.5;
            let yy = fract(p.y * (7.5 + fi * 3.0) - t * speed + h * 5.0);
            let streak = smoothstep(0.52, 0.98, yy) * (1.0 - smoothstep(0.04, 0.15, abs(lane)));
            rsum += streak * (0.45 + 0.55 * h);
        }
        col += vec3<f32>(0.62, 0.70, 0.84) * rsum * 0.165 * rain_a;
    }
    if (snow_a > 0.01) {
        let t = pu.sun.w;
        var ssum = 0.0;
        for (var i = 0; i < 2; i = i + 1) {
            let fi = f32(i);
            let sc = 1.0 + fi * 0.55;
            let p = vec2<f32>(uv.x * aspect * 36.0 * sc, uv.y * 36.0 * sc);
            let q = p - vec2<f32>(sin(t * 0.8 + fi * 2.1) * 0.35 + t * 0.20 * (0.5 + fi), t * (0.42 + fi * 0.26));
            let cell = floor(q);
            let h = hash21(cell + fi * 19.3);
            let h2 = hash21(cell * 0.37 + 5.1 + fi);
            let local = fract(q) - 0.5;
            let off = vec2<f32>((h - 0.5) * 0.5, (h2 - 0.5) * 0.5) + vec2<f32>(sin(t * (1.3 + h * 1.1) + h * 30.0) * 0.16, 0.0);
            let dd = length(local - off);
            let sz = 0.042 + 0.038 * h2;
            let flake = (1.0 - smoothstep(sz * 0.35, sz, dd)) * step(0.66, h2);
            ssum += flake * (0.55 + 0.45 * h);
        }
        col = mix(col, vec3<f32>(0.93, 0.96, 1.0), clamp(ssum, 0.0, 1.0) * 0.62 * snow_a);
    }
    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}

// FXAA 3.11 (compact) on the gamma-encoded frame + film grain / dither.
fn fxaa_luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

@fragment
fn fs_fxaa(in: POut) -> @location(0) vec4<f32> {
    let px = pu.dir.xy;
    let uv = in.uv;
    let cM = textureSampleLevel(post_tex0, post_samp, uv, 0.0).rgb;
    let lM = fxaa_luma(cM);
    let cNW = textureSampleLevel(post_tex0, post_samp, uv + vec2<f32>(-1.0, -1.0) * px, 0.0).rgb;
    let cNE = textureSampleLevel(post_tex0, post_samp, uv + vec2<f32>(1.0, -1.0) * px, 0.0).rgb;
    let cSW = textureSampleLevel(post_tex0, post_samp, uv + vec2<f32>(-1.0, 1.0) * px, 0.0).rgb;
    let cSE = textureSampleLevel(post_tex0, post_samp, uv + vec2<f32>(1.0, 1.0) * px, 0.0).rgb;
    let lNW = fxaa_luma(cNW);
    let lNE = fxaa_luma(cNE);
    let lSW = fxaa_luma(cSW);
    let lSE = fxaa_luma(cSE);
    let lMin = min(lM, min(min(lNW, lNE), min(lSW, lSE)));
    let lMax = max(lM, max(max(lNW, lNE), max(lSW, lSE)));
    var col = cM;
    let range = lMax - lMin;
    if (range >= max(0.0312, lMax * 0.125)) {
        let dir0 = vec2<f32>(
            -((lNW + lNE) - (lSW + lSE)),
            ((lNW + lSW) - (lNE + lSE)),
        );
        let dir_reduce = max((lNW + lNE + lSW + lSE) * 0.03125, 0.0078125);
        let rcp = 1.0 / (min(abs(dir0.x), abs(dir0.y)) + dir_reduce);
        let dir = clamp(dir0 * rcp, vec2<f32>(-8.0), vec2<f32>(8.0)) * px;
        let a0 = textureSampleLevel(post_tex0, post_samp, uv + dir * (1.0 / 3.0 - 0.5), 0.0).rgb;
        let a1 = textureSampleLevel(post_tex0, post_samp, uv + dir * (2.0 / 3.0 - 0.5), 0.0).rgb;
        let rgbA = 0.5 * (a0 + a1);
        let b0 = textureSampleLevel(post_tex0, post_samp, uv + dir * -0.5, 0.0).rgb;
        let b1 = textureSampleLevel(post_tex0, post_samp, uv + dir * 0.5, 0.0).rgb;
        let rgbB = rgbA * 0.5 + 0.25 * (b0 + b1);
        let lB = fxaa_luma(rgbB);
        col = select(rgbB, rgbA, lB < lMin || lB > lMax);
    }
    // HD: light unsharp mask on the resolved frame (rust-free crispness, no ringing)
    let hd = clamp(g.extra_c.w, 0.0, 1.0);
    if (hd > 0.5) {
        let blur = (
            textureSampleLevel(post_tex0, post_samp, uv + vec2<f32>(px.x, 0.0), 0.0).rgb
            + textureSampleLevel(post_tex0, post_samp, uv - vec2<f32>(px.x, 0.0), 0.0).rgb
            + textureSampleLevel(post_tex0, post_samp, uv + vec2<f32>(0.0, px.y), 0.0).rgb
            + textureSampleLevel(post_tex0, post_samp, uv - vec2<f32>(0.0, px.y), 0.0).rgb
        ) * 0.25;
        col = max(col + (col - blur) * 0.16, vec3<f32>(0.0));
    }
    // fine film grain + dither against 8-bit banding
    let t = g.params.x;
    let gr = hash21(uv * vec2<f32>(1733.0, 977.0) + fract(t) * 37.0) - 0.5;
    col += gr * mix(0.006, 0.0035, hd);
    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}


// ============================================================================
// Sprites: soft camera-facing particles (tire smoke, dust, sparks, embers).
// Premultiplied alpha: color.a > 0 → alpha-blended smoke, color.a == 0 → additive.
// ============================================================================

struct SpriteIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) seed: vec2<f32>, // x = seed, y = wisp amount 0..1
};

struct SpriteOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) seed: vec2<f32>,
    @location(3) world: vec3<f32>,
};

@vertex
fn vs_sprite(v: SpriteIn) -> SpriteOut {
    var o: SpriteOut;
    o.clip = g.view_proj * vec4<f32>(v.pos, 1.0);
    o.uv = v.uv;
    o.color = v.color;
    o.seed = v.seed;
    o.world = v.pos;
    return o;
}

@fragment
fn fs_sprite(in: SpriteOut) -> @location(0) vec4<f32> {
    let p = in.uv * 2.0 - vec2<f32>(1.0);
    let d = length(p);
    if (d >= 1.0) {
        discard;
    }
    var a = pow(max(1.0 - d, 0.0), 1.7);
    if (in.seed.y > 0.01) {
        let n = vnoise(p * 2.3 + vec2<f32>(in.seed.x, in.seed.x * 1.7 + g.params.x * 0.22));
        let n2 = vnoise(p * 5.1 + vec2<f32>(in.seed.x * 2.1, -g.params.x * 0.35));
        let w = clamp(0.32 + n * 0.85 + (n2 - 0.5) * 0.35, 0.0, 1.0);
        a *= mix(1.0, w, in.seed.y);
    }
    let dist = length(in.world - g.cam_pos.xyz);
    let fog = clamp((dist - g.params.y) / max(g.params.z - g.params.y, 1.0), 0.0, 1.0);
    let ff = 1.0 - fog * fog * (3.0 - 2.0 * fog) * 0.9;
    let c = in.color;
    let af = a * ff;
    let cov = select(c.a, 1.0, c.a <= 0.001);
    return vec4<f32>(c.rgb * (af * cov), c.a * af);
}
