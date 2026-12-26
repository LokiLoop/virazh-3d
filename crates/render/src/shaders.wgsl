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
};

@group(0) @binding(0) var<uniform> g: Globals;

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
    col += sun_glow() * warm * 0.30 * (0.35 + 0.65 * clamp(sun_pow(), 0.0, 1.2));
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

    // ---- layered clouds lit from below by the sun
    if (y > 0.012) {
        let cov = clamp(g.sky_hi.w, 0.0, 1.0);
        let p = dir.xz / (y + 0.17);
        let c1 = fbm4(p * vec2<f32>(0.85, 1.7) + vec2<f32>(time * 0.010, 0.0));
        let c2 = fbm4(p * vec2<f32>(2.2, 3.4) + vec2<f32>(time * 0.016, 5.0));
        let dens = c1 * 0.70 + c2 * 0.36;
        let body = smoothstep(mix(0.74, 0.50, cov), mix(0.90, 0.80, cov), dens);
        let fade = smoothstep(0.012, 0.10, y) * (1.0 - smoothstep(0.40, 0.82, y));
        let m = body * fade * smoothstep(0.0, 0.2, cov) * (0.35 + 0.65 * cov);
        let hd = normalize(vec2<f32>(dir.x, dir.z) + vec2<f32>(0.00001, 0.0));
        let hs = normalize(vec2<f32>(sun.x, sun.z) + vec2<f32>(0.00001, 0.0));
        let az = max(dot(hd, hs), 0.0);
        let under = smoothstep(0.04, 0.24, y);
        let dark = g.sky_hi.rgb * 0.62 + g.sky_zen.rgb * 0.25;
        let lit = mix(g.sky_lo.rgb * 1.30, g.sky_hor.rgb * 1.06, pow(az, 3.0));
        let edge = 1.0 - smoothstep(0.50, 0.92, c2);
        let ccol = mix(dark, lit, clamp(pow(az, 2.2) * 0.95 + edge * 0.35, 0.0, 1.0) * (1.0 - under * 0.55));
        col = mix(col, ccol, m * 0.82);
    }

    // ---- horizon haze
    col += sun_glow() * exp(-abs(y) * 30.0) * 0.11;

    // ---- aurora curtains on dark skies
    let aur = g.sky_hor.w;
    if (aur > 0.01 && y > 0.02) {
        let az = atan2(dir.x, dir.z);
        let wob = sin(az * 3.0 + time * 0.22) * 0.045;
        let b1 = exp(-pow((y - 0.17 - wob) / 0.075, 2.0));
        let b2 = exp(-pow((y - 0.30 + wob * 0.7) / 0.055, 2.0));
        let cur = 0.55 + 0.45 * sin(az * 9.0 + sin(az * 4.0) * 2.0 + time * 0.35);
        let rays = 0.55 + 0.45 * sin(az * 41.0 + time * 0.6);
        let ac = mix(g.neon_a.rgb, g.neon_b.rgb, clamp(0.5 + 0.5 * sin(az * 2.0 + y * 10.0), 0.0, 1.0));
        let mask = smoothstep(0.02, 0.09, y) * (1.0 - smoothstep(0.48, 0.78, y));
        col += ac * (b1 * cur + b2 * rays * 0.55) * aur * 0.62 * mask;
    }

    // ---- synthwave sun with slits + small real sun on non-synth themes
    let sd = dot(dir, sun);
    let synth = clamp(g.sky_lo.w, 0.0, 1.0);
    if (sd > 0.90) {
        let rr = acos(clamp(sd, -1.0, 1.0));
        let disc_s = (1.0 - smoothstep(0.060, 0.066, rr)) * smoothstep(0.0, 0.2, synth);
        let sun_pair = mix(g.neon_a.rgb * 1.12, g.sun_col.rgb * 1.35, smoothstep(0.0, 0.12, y - (sun.y - 0.055)));
        let gap = step(0.38, fract((y - sun.y) * 78.0));
        let slit = mix(1.0, gap, smoothstep(sun.y + 0.015, sun.y - 0.015, y) * synth);
        let disc_r = (1.0 - smoothstep(0.020, 0.027, rr)) * (1.0 - 0.85 * synth);
        col = mix(col, sun_pair * 1.15, disc_s * slit);
        col = mix(col, g.sun_col.rgb * 1.9, disc_r * (0.3 + 0.7 * sun_pow()));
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

// Road surface + markings (kind -1). uv = [d / half_width, s metres].
fn road_shade(in: VOut, time: f32, sun: vec3<f32>) -> vec3<f32> {
    let x = in.uv.x;
    let s = in.uv.y;
    let ax = abs(x);
    let n = normalize(in.normal);
    let v = normalize(g.cam_pos.xyz - in.world);

    let n1 = vnoise(vec2<f32>(x * 34.0, s * 2.3));
    let n2 = vnoise(vec2<f32>(x * 120.0, s * 8.5));
    let n3 = vnoise(vec2<f32>(x * 310.0, s * 21.0));
    let grain = n1 * 0.42 + n2 * 0.36 + n3 * 0.22;
    let wet_amt = clamp(g.sun_col.w, 0.0, 1.0);
    var col = g.road_c.rgb * (0.72 + 0.50 * grain);

    // wheel-wear bands inside each of the three lanes
    let lx = (fract(x * 1.5 + 0.5) - 0.5) / 1.5;
    let wear = exp(-pow((abs(lx) - 0.15) / 0.05, 2.0));
    let oil = exp(-pow(lx / 0.055, 2.0));
    col *= 1.0 - wear * 0.16 * (0.6 + 0.4 * grain) - oil * 0.10;

    // puddles / wet film mask
    let pud = vnoise(vec2<f32>(x * 4.2, s * 0.55)) * 0.62 + vnoise(vec2<f32>(x * 11.0, s * 1.55)) * 0.38;
    let puddle = smoothstep(mix(0.74, 0.54, wet_amt), mix(0.92, 0.76, wet_amt), pud);
    let wet = (0.20 + 0.80 * puddle) * (0.55 + 0.45 * grain) * mix(0.45, 1.0, wet_amt);

    // perturbed reflection of the sunset sky
    let rp = reflect(-v, normalize(n + vec3<f32>((n2 - 0.5) * 0.05, 0.0, (n1 - 0.5) * 0.05)));
    let fres = 0.06 + 0.94 * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 4.0);
    let sky_r = mix(sky_gradient(vec3<f32>(rp.x, abs(rp.y), rp.z)), env_sky(rp), 0.45);
    let refl_tint = mix(vec3<f32>(0.55), g.sky_lo.rgb + vec3<f32>(0.25, 0.16, 0.18), 0.55);
    col = mix(col, sky_r * refl_tint, clamp(fres * wet * 0.42, 0.0, 0.58));

    // neon edge glow smeared by the wet road
    let edge = smoothstep(0.50, 0.92, ax);
    let neon_mix = smoothstep(0.25, 0.75, vnoise(vec2<f32>(s * 0.055, 3.7)));
    let neon_c = mix(g.neon_a.rgb, g.neon_b.rgb, neon_mix);
    col += neon_c * edge * wet * 0.14;

    // sun glare streak + micro sparkle
    let sd = max(dot(rp, sun), 0.0);
    let glare = sun_glow();
    col += glare * pow(sd, 24.0) * wet * 0.50 * (0.35 + 0.65 * sun_pow());
    col += mix(glare, vec3<f32>(1.0, 0.8, 0.7), 0.35) * pow(sd, 110.0) * puddle * 0.85 * (0.35 + 0.65 * sun_pow());
    let sparkle = smoothstep(0.88, 0.99, vnoise(vec2<f32>(x * 420.0, s * 190.0))) * puddle;
    col += mix(glare, vec3<f32>(1.0, 1.0, 1.0), 0.3) * sparkle * 0.20;

    // markings
    let aa = max(fwidth(ax), 0.0015);
    let dash = step(fract(s / 10.0), 0.42);
    let lane_line = (1.0 - smoothstep(0.022 - aa, 0.022 + aa, abs(ax - 0.345))) * dash;
    let edge_line = smoothstep(0.858 - aa, 0.858 + aa, ax) * (1.0 - smoothstep(0.892 - aa, 0.892 + aa, ax));
    col = mix(col, vec3<f32>(0.97, 0.93, 0.84) * (0.78 + 0.22 * grain), lane_line * 0.92);
    col = mix(col, vec3<f32>(0.98, 0.95, 0.90) * (0.80 + 0.20 * grain), edge_line * 0.95);

    // curb: white / red alternating blocks
    if (ax > 0.925) {
        let blk = step(0.5, fract(s * 0.25));
        let curb = mix(vec3<f32>(0.92, 0.90, 0.88), clamp(g.neon_a.rgb * 0.9 + vec3<f32>(0.08, 0.02, 0.02), vec3<f32>(0.0), vec3<f32>(1.0)), blk);
        col = mix(col, curb * (0.72 + 0.34 * grain), 0.88);
    }

    // checkered finish line near the finish arch
    let fs = s - (g.extra_c.x - 2.0);
    if (fs > 0.0 && fs < 3.0 && ax < 0.92) {
        let chk = abs(fract(x * 6.0) - 0.5) + abs(fract(fs * 1.5) - 0.5);
        let sq = step(0.5, chk);
        col = mix(vec3<f32>(0.03), vec3<f32>(0.95, 0.94, 0.92), sq);
    }
    return col;
}

// Ocean surface (kind -2). uv = world xz / 18.
fn sea_shade(in: VOut, time: f32, sun: vec3<f32>) -> vec3<f32> {
    let p = in.uv;
    let v = normalize(g.cam_pos.xyz - in.world);
    let w1 = vnoise(p * 2.1 + vec2<f32>(time * 0.22, time * 0.09));
    let w2 = vnoise(p * 5.6 + vec2<f32>(-time * 0.16, time * 0.21));
    let w3 = vnoise(p * 13.0 + vec2<f32>(time * 0.32, -time * 0.24));
    let w = w1 * 0.55 + w2 * 0.30 + w3 * 0.15;
    let r = reflect(-v, vec3<f32>(0.0, 1.0, 0.0));
    let fres = 0.12 + 0.88 * pow(1.0 - clamp(v.y, 0.0, 1.0), 4.0);
    let refl = sky_gradient(vec3<f32>(r.x, max(r.y, 0.02), r.z));
    var col = mix(g.water_d.rgb, g.water_s.rgb, w);
    // coral reef shallows: turquoise bloom and foam flecks
    if (g.water_s.w > 0.01) {
        let reef = smoothstep(0.60, 0.85, w1) * g.water_s.w;
        col = mix(col, g.water_s.rgb * 1.5 + g.neon_b.rgb * 0.12, reef * 0.45);
        col += vec3<f32>(0.9, 0.95, 0.95) * smoothstep(0.84, 0.96, w2) * reef * 0.35;
    }
    col = mix(col, refl * 0.90, clamp(fres * 0.9, 0.0, 1.0));
    let sparkle = smoothstep(0.70, 0.93, w) * smoothstep(0.55, 0.88, w3);
    col += sun_glow() * sparkle * 0.55 * (0.35 + 0.65 * sun_pow());
    col += sun_glow() * pow(max(dot(r, sun), 0.0), 70.0) * 1.9 * (0.3 + 0.7 * sun_pow());
    return col;
}

// Building facade (kind -3). uv = metres along wall / metres above ground.
fn building_shade(in: VOut, sun: vec3<f32>) -> vec3<f32> {
    let wall = in.color.rgb;
    let n = normalize(in.normal);
    let cell = vec2<f32>(3.0, 3.3);
    let c = in.uv / cell;
    let ci = floor(c);
    let cf = fract(c);
    let win = smoothstep(0.0, 0.05, cf.x - 0.16) * (1.0 - smoothstep(0.79, 0.84, cf.x))
        * smoothstep(0.0, 0.05, cf.y - 0.22) * (1.0 - smoothstep(0.74, 0.79, cf.y));
    let seed = vec2<f32>(in.color.r * 37.0, in.color.g * 59.0);
    let h = hash21(ci + seed + 0.5);
    let h2 = hash21(ci.yx * 1.7 + 3.1 + seed);
    let lit_k = step(mix(0.58, 0.26, night_k()), h);
    var wcol = g.sky_hor.rgb * 1.3 + vec3<f32>(0.28, 0.18, 0.02);
    if (h2 > 0.84) {
        wcol = g.neon_a.rgb * 1.2;
    } else if (h2 > 0.68) {
        wcol = g.neon_b.rgb * 1.15;
    }
    let dim = 0.45 + 0.65 * hash21(ci + 9.7 + seed);
    let l = normalize(sun + vec3<f32>(0.0, 0.22, 0.0));
    let ndl = max(dot(n, l), 0.0);
    let hemi = mix(g.sky_hi.rgb * 1.15 + g.sky_hor.rgb * 0.12 + vec3<f32>(0.05), g.sky_lo.rgb * 0.55 + g.sky_hi.rgb * 0.85 + g.sky_hor.rgb * 0.2, n.y * 0.5 + 0.5);
    let wall_lit = wall * (hemi + g.sun_col.rgb * ndl * 0.52 * (0.35 + 0.65 * sun_pow()));
    let band = 0.86 + 0.14 * smoothstep(0.0, 0.12, cf.y);
    let glass = g.sky_zen.rgb * 0.45 + g.sky_hi.rgb * 0.25 + vec3<f32>(0.01, 0.012, 0.025);
    // interior spill glow at the bottom of each window
    let spill = smoothstep(0.0, 0.3, cf.y - 0.22) * 0.35 + 0.65;
    var col = wall_lit * band * (1.0 - win * 0.88) + glass * win * 0.55;
    col += wcol * win * lit_k * dim * spill * 1.55;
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

@fragment
fn fs_world(in: VOut) -> @location(0) vec4<f32> {
    let time = g.params.x;
    let fog_start = g.params.y;
    let fog_end = g.params.z;
    let sun = normalize(g.sun_dir.xyz);
    let l = normalize(sun + vec3<f32>(0.0, 0.22, 0.0));
    let v = normalize(g.cam_pos.xyz - in.world);
    let n = normalize(in.normal);

    // soft blob shadow under cars (kind -4)
    if (in.kind < -3.5 && in.kind > -4.5) {
        let d = length(in.uv);
        let a = in.color.a * (1.0 - smoothstep(0.35, 1.0, d));
        return vec4<f32>(0.012, 0.006, 0.03, a);
    }

    var lit = in.color.rgb;
    var special = true;

    if (in.kind > -0.5) {
        special = false;
    } else if (in.kind > -1.5) {
        lit = road_shade(in, time, sun);
    } else if (in.kind > -2.5) {
        lit = sea_shade(in, time, sun);
    } else if (in.kind > -3.5) {
        lit = building_shade(in, sun);
    } else {
        lit = billboard_shade(in, time);
    }

    if (!special) {
        let emissive = clamp(in.kind, 0.0, 1.0);
        let base = in.color.rgb;
        let ndl = max(dot(n, l), 0.0);
        let hemi_low = g.sky_hi.rgb * 1.15 + g.sky_hor.rgb * 0.10 + vec3<f32>(0.05, 0.045, 0.04);
        let hemi_high = g.sky_lo.rgb * 0.48 + g.sky_hi.rgb * 0.85 + g.sky_hor.rgb * 0.14 + vec3<f32>(0.05, 0.08, 0.06);
        let hemi = mix(hemi_low, hemi_high, n.y * 0.5 + 0.5);
        let nv = clamp(dot(n, v), 0.0, 1.0);
        let rim = pow(1.0 - nv, 3.0) * 0.40 * max(n.y + 0.45, 0.0);
        let sun_col = g.sun_col.rgb * (0.35 + 0.65 * sun_pow());
        let rim_col = mix(g.sky_hor.rgb, g.neon_a.rgb, 0.25);
        lit = base * (hemi + sun_col * ndl * 1.02 + rim_col * rim);
        let h = normalize(l + v);
        let spec = pow(max(dot(n, h), 0.0), 32.0) * (0.15 + ndl * 0.55);
        lit += sun_col * spec * 0.55;
        // cheap sky reflection on trims/rails
        lit += sky_gradient(reflect(-v, n)) * pow(1.0 - nv, 4.0) * 0.25;
        lit = min(lit, vec3<f32>(1.5));
        lit = mix(lit, base * 1.85, emissive);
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

struct MOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) mat: vec4<u32>,
};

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
    return o;
}

@fragment
fn fs_model(in: MOut) -> @location(0) vec4<f32> {
    let flags = in.mat.x;
    let metal_f = f32(in.mat.y) / 255.0;
    let rough_f = f32(in.mat.z) / 255.0;
    let em_f = f32(in.mat.w) / 255.0;
    let has_tex = (flags & 1u) != 0u;
    let has_detail = (flags & 2u) != 0u;
    let clearcoat = (flags & 4u) != 0u;

    let uv = in.uv;
    var base = in.color.rgb;
    if (has_tex) {
        base = textureSample(car_tex, car_samp, uv).rgb * in.color.rgb;
    }
    var metal = metal_f;
    var rough = clamp(rough_f, 0.05, 1.0);
    var n_ts = vec2<f32>(0.0);
    if (has_detail) {
        let duv = vec2<f32>(uv.x * 0.5, uv.y);
        let d1 = textureSample(car_detail, car_samp, duv);
        let d2 = textureSample(car_detail, car_samp, duv + vec2<f32>(0.5, 0.0));
        n_ts = d1.rg * 2.0 - 1.0;
        rough = clamp(rough * d1.b, 0.05, 1.0);
        metal = clamp(metal * d2.r, 0.0, 1.0);
    }

    let n_geo = normalize(in.normal);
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
        let nt = normalize(vec3<f32>(n_ts.x * 1.35, -n_ts.y * 1.35, 1.0));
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

    let sun_col = g.sun_col.rgb * 2.5 * (0.32 + 0.68 * sun_pow());
    let hemi_low = g.sky_hi.rgb * 1.15 + g.sky_hor.rgb * 0.10 + vec3<f32>(0.035, 0.03, 0.03);
    let hemi_high = g.sky_lo.rgb * 0.45 + g.sky_hi.rgb * 0.85 + g.sky_hor.rgb * 0.14 + vec3<f32>(0.04, 0.06, 0.05);
    let hemi = mix(hemi_low, hemi_high, N.y * 0.5 + 0.5);
    let f0 = mix(vec3<f32>(0.04), base, metal);
    let diffuse = base * (1.0 - metal);

    // direct sun (Lambert + GGX specular)
    var col = diffuse * (hemi + sun_col * ndl * 0.42);
    let a = max(rough * rough, 0.0025);
    let D = d_ggx(ndh, a);
    let G = g_schlick(ndv, ndl, rough);
    let F = f_schlick(vdh, f0);
    col += F * D * G / (4.0 * ndv + 1e-3) * sun_col * ndl * 0.9;

    // environment reflections (sharp when smooth, blurred toward ambient when rough)
    let r = reflect(-v, N);
    let env = env_sky(r);
    let f_env = f_schlick(ndv, f0);
    let amb_avg = g.sky_hi.rgb * 1.2 + g.sky_lo.rgb * 0.55 + vec3<f32>(0.03);
    let env_rough = mix(env, amb_avg, clamp(rough * rough, 0.0, 1.0) * 0.75);
    let env_occl = mix(1.0, 0.45, clamp(N.y * -0.5 + 0.5, 0.0, 1.0));
    col += env_rough * f_env * env_occl * mix(1.25, 0.55, rough);

    // clearcoat paint layer
    if (clearcoat) {
        let coat_mask = (1.0 - metal) * smoothstep(0.0, 0.35, ndv);
        let f_cc = 0.04 + 0.96 * pow(1.0 - ndv, 5.0);
        col += env_sky(r) * f_cc * 1.15 * coat_mask;
        col += sun_col * pow(ndh, 180.0) * 1.6 * coat_mask;
    }

    // rim fill: sky light grazing the roof edges + back bounce
    let rim = pow(1.0 - ndv, 3.0);
    let rim_fill = g.sky_lo.rgb * 0.75 + g.neon_b.rgb * 0.35 + vec3<f32>(0.12, 0.10, 0.20);
    col += rim_fill * rim * (0.25 + 0.5 * max(N.y, 0.0)) * 0.55;
    let back = max(dot(N, normalize(vec3<f32>(-l.x, 0.15, -l.z))), 0.0);
    col += (g.neon_a.rgb * 0.55 + g.sky_hor.rgb * 0.5) * back * rim * 0.35;

    // thin bright edge where paint catches the sun from behind
    col += sun_glow() * pow(max(dot(r, sun), 0.0), 8.0) * 0.30 * (0.4 + 0.6 * metal) * (0.35 + 0.65 * sun_pow());

    // glassy / emissive materials baked per vertex
    if (em_f > 0.01) {
        let e = em_f / 0.85;
        col = mix(col, base * 2.4 + vec3<f32>(0.25, 0.16, 0.08) * e, clamp(e, 0.0, 1.0));
    }

    let dist = length(in.world - g.cam_pos.xyz);
    let fog = clamp((dist - g.params.y) / max(g.params.z - g.params.y, 1.0), 0.0, 1.0);
    let f = fog * fog * (3.0 - 2.0 * fog);
    let to_sun = pow(max(dot(-v, sun), 0.0), 2.0);
    let fog_col = mix(g.fog_color.rgb, sun_glow(), to_sun * 0.35);
    var outc = mix(col, fog_col, f);
    outc += g.tint.rgb * g.tint.a * 0.25;
    outc += base * vec3<f32>(0.5, 0.58, 0.75) * g.neon_a.w * 0.35;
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
    let spec = pow(max(dot(n, h), 0.0), 120.0);
    var col = g.sky_zen.rgb * 0.55 + g.sky_hi.rgb * 0.18 + vec3<f32>(0.01, 0.02, 0.04) + env * (0.34 + 0.75 * fres);
    col += mix(g.sun_col.rgb, vec3<f32>(1.0, 0.85, 0.7), 0.4) * spec * 1.4;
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
    let k = max(l - t, 0.0) / max(l, 1e-4);
    return vec4<f32>(c * k, 1.0);
}

@fragment
fn fs_blur(in: POut) -> @location(0) vec4<f32> {
    let d = pu.dir.xy;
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
    col += bloom * pu.dir.y;

    // exposure + filmic curve
    col = aces(col * 0.88);
    // gentle S-curve + grade: violet shadows, warm highlights, saturation boost
    col = mix(col, col * col * (vec3<f32>(3.0) - 2.0 * col), 0.32);
    let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
    col = mix(vec3<f32>(luma), col, 1.34);
    col += vec3<f32>(0.016, 0.004, 0.036) * (1.0 - smoothstep(0.0, 0.42, luma));
    col = mix(col, col * vec3<f32>(1.05, 1.0, 0.95), smoothstep(0.42, 0.95, luma));
    // vignette
    let vig = 1.0 - dot(d, d) * 0.80;
    col *= clamp(vig, 0.56, 1.0);
    // film grain
    let t = g.params.x;
    let gr = hash21(uv * vec2<f32>(1733.0, 977.0) + fract(t) * 37.0) - 0.5;
    col += gr * 0.016;
    if (pu.dir.w > 0.5) {
        col = pow(max(col, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    }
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
