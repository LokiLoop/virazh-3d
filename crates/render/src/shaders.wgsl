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
};

@group(0) @binding(0) var<uniform> g: Globals;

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

// Shared sunset sky gradient (sky dome, sea reflection, car paint reflections).
fn sky_gradient(dir: vec3<f32>) -> vec3<f32> {
    let sun = normalize(g.sun_dir.xyz);
    let y = dir.y;
    let zen = vec3<f32>(0.022, 0.016, 0.095);
    let high = vec3<f32>(0.15, 0.05, 0.30);
    let low = vec3<f32>(0.62, 0.14, 0.36);
    let hor = vec3<f32>(1.0, 0.43, 0.21);
    var col = mix(hor, low, smoothstep(0.0, 0.10, y));
    col = mix(col, high, smoothstep(0.06, 0.28, y));
    col = mix(col, zen, smoothstep(0.22, 0.72, y));
    let hd = normalize(vec2<f32>(dir.x, dir.z) + vec2<f32>(0.00001, 0.0));
    let hs = normalize(vec2<f32>(sun.x, sun.z) + vec2<f32>(0.00001, 0.0));
    let az = max(dot(hd, hs), 0.0);
    let warm = pow(az, 5.0) * (1.0 - smoothstep(0.0, 0.32, abs(y)));
    col += vec3<f32>(1.0, 0.38, 0.10) * warm * 0.32;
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

    // ---- stars (above the horizon glow)
    let star_y = smoothstep(0.16, 0.5, y);
    if (star_y > 0.001) {
        let sp = dir.xz / (y + 0.35) * 150.0;
        let cell = floor(sp);
        let h = hash21(cell);
        let star = smoothstep(0.9965, 1.0, h);
        let tw = 0.55 + 0.45 * sin(time * 2.6 + h * 91.0);
        col += vec3<f32>(0.85, 0.82, 1.0) * star * tw * star_y * 0.9;
    }

    // ---- layered clouds lit from below by the sun
    if (y > 0.012) {
        let p = dir.xz / (y + 0.17);
        let c1 = fbm4(p * vec2<f32>(0.85, 1.7) + vec2<f32>(time * 0.010, 0.0));
        let c2 = fbm4(p * vec2<f32>(2.2, 3.4) + vec2<f32>(time * 0.016, 5.0));
        let dens = c1 * 0.70 + c2 * 0.36;
        let body = smoothstep(0.50, 0.74, dens);
        let fade = smoothstep(0.012, 0.10, y) * (1.0 - smoothstep(0.40, 0.82, y));
        let m = body * fade;
        let hd = normalize(vec2<f32>(dir.x, dir.z) + vec2<f32>(0.00001, 0.0));
        let hs = normalize(vec2<f32>(sun.x, sun.z) + vec2<f32>(0.00001, 0.0));
        let az = max(dot(hd, hs), 0.0);
        let under = smoothstep(0.04, 0.24, y);
        let dark = vec3<f32>(0.13, 0.055, 0.22);
        let lit = mix(vec3<f32>(1.0, 0.34, 0.36), vec3<f32>(1.0, 0.72, 0.42), pow(az, 3.0));
        let edge = 1.0 - smoothstep(0.50, 0.92, c2);
        let ccol = mix(dark, lit, clamp(pow(az, 2.2) * 0.95 + edge * 0.35, 0.0, 1.0) * (1.0 - under * 0.55));
        col = mix(col, ccol, m * 0.88);
    }

    // ---- horizon haze
    col += vec3<f32>(1.0, 0.45, 0.2) * exp(-abs(y) * 26.0) * 0.22;

    // ---- synthwave sun with horizontal slits
    let sd = dot(dir, sun);
    if (sd > 0.90) {
        let rr = acos(clamp(sd, -1.0, 1.0));
        let disc = 1.0 - smoothstep(0.060, 0.066, rr);
        let sun_col = mix(vec3<f32>(1.0, 0.16, 0.40), vec3<f32>(1.0, 0.86, 0.34), smoothstep(0.0, 0.12, y - (sun.y - 0.055)));
        let gap = step(0.38, fract((y - sun.y) * 78.0));
        let slit = mix(1.0, gap, smoothstep(sun.y + 0.015, sun.y - 0.015, y));
        col = mix(col, sun_col, disc * slit);
    }
    let glow = pow(max(sd, 0.0), 8.0) * 0.28 + pow(max(sd, 0.0), 32.0) * 0.35 + pow(max(sd, 0.0), 140.0) * 0.55;
    col += vec3<f32>(1.0, 0.46, 0.2) * glow;

    // ---- sea below the horizon (far background only)
    if (y < 0.0) {
        let sea = mix(vec3<f32>(0.20, 0.08, 0.24), vec3<f32>(0.035, 0.05, 0.13), smoothstep(0.0, -0.10, y));
        let path = exp(-abs(dir.x - sun.x * 0.9) * 13.0);
        let shimmer = 0.6 + 0.4 * sin(y * 520.0 + time * 2.4 + dir.x * 37.0);
        var sc = sea + vec3<f32>(1.0, 0.45, 0.24) * path * shimmer * smoothstep(0.0, -0.02, y) * 0.75;
        col = mix(col, sc, smoothstep(-0.002, -0.012, y));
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
    var col = vec3<f32>(0.052, 0.050, 0.082) * (0.74 + 0.48 * grain);

    // wheel-wear bands inside each of the three lanes
    let lx = (fract(x * 1.5 + 0.5) - 0.5) / 1.5;
    let wear = exp(-pow((abs(lx) - 0.15) / 0.05, 2.0));
    let oil = exp(-pow(lx / 0.055, 2.0));
    col *= 1.0 - wear * 0.16 * (0.6 + 0.4 * grain) - oil * 0.10;

    // sun-facing wet sheen + sunset glare streak
    let r = reflect(-v, n);
    let fres = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 5.0);
    let sky_r = sky_gradient(vec3<f32>(r.x, abs(r.y), r.z));
    let wet = (0.30 + 0.70 * grain) * (1.0 - wear * 0.4);
    col = mix(col, sky_r * vec3<f32>(0.42, 0.38, 0.48), fres * 0.20 * wet);
    col += vec3<f32>(1.0, 0.52, 0.28) * pow(max(dot(r, sun), 0.0), 32.0) * 0.30 * wet;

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
        let curb = mix(vec3<f32>(0.94, 0.91, 0.88), vec3<f32>(0.86, 0.13, 0.17), blk);
        col = mix(col, curb * (0.72 + 0.34 * grain), 0.88);
    }

    // checkered finish line near the finish arch (track length = 2400)
    let fs = s - (2400.0 - 2.0);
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
    var col = mix(vec3<f32>(0.025, 0.075, 0.16), vec3<f32>(0.06, 0.15, 0.29), w);
    col = mix(col, refl * 0.82, clamp(fres * 0.85, 0.0, 1.0));
    let sparkle = smoothstep(0.70, 0.93, w) * smoothstep(0.55, 0.88, w3);
    col += vec3<f32>(0.9, 0.55, 0.36) * sparkle * 0.35;
    col += vec3<f32>(1.0, 0.52, 0.28) * pow(max(dot(r, sun), 0.0), 80.0) * 1.5;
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
    let lit_k = step(0.40, h);
    var wcol = vec3<f32>(1.0, 0.76, 0.42);
    if (h2 > 0.84) {
        wcol = vec3<f32>(1.0, 0.36, 0.70);
    } else if (h2 > 0.68) {
        wcol = vec3<f32>(0.35, 0.86, 1.0);
    }
    let dim = 0.45 + 0.55 * hash21(ci + 9.7 + seed);
    let l = normalize(sun + vec3<f32>(0.0, 0.22, 0.0));
    let ndl = max(dot(n, l), 0.0);
    let hemi = mix(vec3<f32>(0.24, 0.15, 0.34), vec3<f32>(0.48, 0.36, 0.66), n.y * 0.5 + 0.5);
    let wall_lit = wall * (hemi + vec3<f32>(1.0, 0.56, 0.38) * ndl * 0.55);
    // horizontal floor bands for a bit of structure
    let band = 0.88 + 0.12 * smoothstep(0.0, 0.12, cf.y);
    let glass = vec3<f32>(0.045, 0.055, 0.13);
    var col = wall_lit * band * (1.0 - win * 0.9) + glass * win * 0.5;
    col += wcol * win * lit_k * dim * 1.45;
    // darker ground floors
    col *= 0.62 + 0.38 * smoothstep(0.0, 7.0, in.uv.y);
    return col;
}

// Retro neon billboard (kind -5). uv in [0,1]^2, normal faces the road.
fn billboard_shade(in: VOut, time: f32) -> vec3<f32> {
    let u = in.uv.x;
    let h = in.uv.y;
    var col = mix(vec3<f32>(1.0, 0.16, 0.50), vec3<f32>(0.14, 0.04, 0.34), smoothstep(0.25, 0.95, h));
    // scanlines
    col *= 0.86 + 0.14 * step(0.5, fract(h * 42.0));
    // retro sun
    let d = length(vec2<f32>((u - 0.5) * 2.0, (h - 0.46) * 1.75));
    let sun_m = 1.0 - smoothstep(0.36, 0.385, d);
    let cut = mix(1.0, step(0.5, fract(h * 30.0)), smoothstep(0.46, 0.22, h));
    let sun_col = mix(vec3<f32>(1.0, 0.93, 0.52), vec3<f32>(1.0, 0.24, 0.44), smoothstep(0.62, 0.24, h));
    col = mix(col, sun_col, sun_m * cut);
    // neon frame
    let bx = max(smoothstep(0.06, 0.025, u), smoothstep(0.94, 0.975, u));
    let by = max(smoothstep(0.10, 0.055, h), smoothstep(0.90, 0.945, h));
    let border = clamp(max(bx, by), 0.0, 1.0);
    col = mix(col, vec3<f32>(0.22, 0.95, 1.0), border * 0.95);
    // flicker
    col *= 0.93 + 0.07 * sin(time * 11.0 + u * 23.0) * sin(time * 5.3 + h * 17.0);
    return col * 1.25;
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
        let emissive = in.kind;
        let base = in.color.rgb;
        let ndl = max(dot(n, l), 0.0);
        let hemi = mix(vec3<f32>(0.24, 0.15, 0.30), vec3<f32>(0.36, 0.31, 0.56), n.y * 0.5 + 0.5);
        let rim = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 3.0) * 0.32 * max(n.y + 0.45, 0.0);
        let sun_col = vec3<f32>(1.0, 0.68, 0.46);
        lit = base * (hemi + sun_col * ndl * 0.92 + vec3<f32>(0.38, 0.16, 0.34) * rim);
        let h = normalize(l + v);
        let spec = pow(max(dot(n, h), 0.0), 28.0) * ndl * 0.22;
        lit += sun_col * spec;
        lit = min(lit, vec3<f32>(1.25));
        lit = mix(lit, base * 1.5, clamp(emissive, 0.0, 1.0));
    }

    let dist = length(in.world - g.cam_pos.xyz);
    let fog = clamp((dist - fog_start) / max(fog_end - fog_start, 1.0), 0.0, 1.0);
    let fog_t = fog * fog * (3.0 - 2.0 * fog);
    let to_sun = pow(max(dot(-v, sun), 0.0), 2.0);
    let fog_col = mix(g.fog_color.rgb, vec3<f32>(1.0, 0.52, 0.28), to_sun * 0.35);
    var col = mix(lit, fog_col, fog_t);
    col += g.tint.rgb * g.tint.a * 0.25;
    return vec4<f32>(col, 1.0);
}

@group(1) @binding(0) var car_tex: texture_2d<f32>;
@group(1) @binding(1) var car_samp: sampler;

struct Transform {
    model: mat4x4<f32>,
    extra: vec4<f32>,
};
@group(2) @binding(0) var<uniform> xf: Transform;

// Rough environment for car paint / glass reflections.
fn env_sky(r: vec3<f32>) -> vec3<f32> {
    let sun = normalize(g.sun_dir.xyz);
    let y = clamp(r.y, -0.25, 1.0);
    let hor = vec3<f32>(1.0, 0.45, 0.22);
    let low = vec3<f32>(0.62, 0.15, 0.37);
    let high = vec3<f32>(0.15, 0.055, 0.31);
    let zen = vec3<f32>(0.025, 0.02, 0.10);
    var c = mix(hor, low, smoothstep(0.0, 0.14, y));
    c = mix(c, high, smoothstep(0.08, 0.36, y));
    c = mix(c, zen, smoothstep(0.30, 0.85, y));
    let ground = vec3<f32>(0.055, 0.045, 0.095);
    c = mix(ground, c, smoothstep(-0.14, 0.02, y));
    let sd = max(dot(r, sun), 0.0);
    c += vec3<f32>(1.0, 0.58, 0.34) * pow(sd, 26.0) * 0.75;
    return c;
}

@vertex
fn vs_model(v: VIn) -> VOut {
    var o: VOut;
    let wp = xf.model * vec4<f32>(v.pos, 1.0);
    o.clip = g.view_proj * wp;
    o.world = wp.xyz;
    o.normal = (xf.model * vec4<f32>(v.normal, 0.0)).xyz;
    o.color = v.color;
    o.uv = v.uv;
    o.kind = v.kind;
    return o;
}

@fragment
fn fs_model(in: VOut) -> @location(0) vec4<f32> {
    let textured = step(5.0, in.kind);
    let em = clamp(in.kind - 10.0 * textured, 0.0, 1.0);
    let tex = textureSample(car_tex, car_samp, in.uv).rgb;
    let base = mix(in.color.rgb, tex * in.color.rgb, textured);

    let n = normalize(in.normal);
    let sun = normalize(g.sun_dir.xyz);
    let l = normalize(sun + vec3<f32>(0.0, 0.22, 0.0));
    let v = normalize(g.cam_pos.xyz - in.world);
    let ndl = max(dot(n, l), 0.0);
    let hemi = mix(vec3<f32>(0.20, 0.14, 0.25), vec3<f32>(0.35, 0.31, 0.54), n.y * 0.5 + 0.5);
    let sun_col = vec3<f32>(1.0, 0.70, 0.46);
    let luma = dot(base, vec3<f32>(0.299, 0.587, 0.114));
    let gloss = 0.22 + 0.78 * smoothstep(0.015, 0.32, luma);

    var lit = base * (hemi + sun_col * ndl * 0.88);
    let nv = clamp(dot(n, v), 0.0, 1.0);
    let fres = pow(1.0 - nv, 4.0);
    let r = reflect(-v, n);
    let env = env_sky(r);
    lit += env * fres * 0.62 * gloss;
    lit += base * env * 0.08;
    let h = normalize(l + v);
    lit += sun_col * pow(max(dot(n, h), 0.0), 64.0) * 0.75 * gloss;
    lit += vec3<f32>(1.0, 0.78, 0.52) * pow(max(dot(r, sun), 0.0), 190.0) * 1.7 * gloss;

    lit = mix(lit, base * 1.75, em);
    lit = min(lit, vec3<f32>(1.85));

    let dist = length(in.world - g.cam_pos.xyz);
    let fog = clamp((dist - g.params.y) / max(g.params.z - g.params.y, 1.0), 0.0, 1.0);
    let f = fog * fog * (3.0 - 2.0 * fog);
    let to_sun = pow(max(dot(-v, sun), 0.0), 2.0);
    let fog_col = mix(g.fog_color.rgb, vec3<f32>(1.0, 0.52, 0.28), to_sun * 0.35);
    var col = mix(lit, fog_col, f);
    col += g.tint.rgb * g.tint.a * 0.25;
    return vec4<f32>(col, 1.0);
}

@fragment
fn fs_glass(in: VOut) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let v = normalize(g.cam_pos.xyz - in.world);
    let sun = normalize(g.sun_dir.xyz);
    let nv = clamp(dot(n, v), 0.0, 1.0);
    let fres = pow(1.0 - nv, 3.0);
    let r = reflect(-v, n);
    let env = env_sky(r);
    let h = normalize(sun + v);
    let spec = pow(max(dot(n, h), 0.0), 90.0);
    var col = vec3<f32>(0.02, 0.035, 0.075) + env * (0.30 + 0.70 * fres);
    col += vec3<f32>(1.0, 0.8, 0.6) * spec * 0.9;
    let dist = length(in.world - g.cam_pos.xyz);
    let fog = clamp((dist - g.params.y) / max(g.params.z - g.params.y, 1.0), 0.0, 1.0);
    let f = fog * fog * (3.0 - 2.0 * fog);
    col = mix(col, g.fog_color.rgb, f);
    col += g.tint.rgb * g.tint.a * 0.25;
    let alpha = mix(0.52, 0.93, fres);
    return vec4<f32>(col, alpha);
}
