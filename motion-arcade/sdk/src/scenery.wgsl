// What a sheet made with `Art::scene` can also build with, after
// `prelude.wgsl`: a camera to look through, lamps, a mirror bounce for wet
// and polished things, planks and heaps. As well as `map` and `paint`, the
// sheet's own shader has:
//
//   // The light its lamps throw on a surface, on top of the sun.
//   fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f
//   // What is seen past everything: the sky, or nothing. For what a polished
//   // surface reflects, `at` is (9, 9).
//   fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f
//
// and its `picture` is mostly a call to `seen`.

// How a scene is seen and lit.
struct Stage {
    eye: vec3f,
    at: vec3f,
    // The slope of the view from the middle to the top edge.
    wide: f32,
    sun: vec3f,
    sun_color: vec3f,
    sky: vec3f,
    ground: vec3f,
    // Shadow edges: larger is sharper. How far light and sight reach.
    sharp: f32,
    far: f32,
    // The colour things fade to with distance, and how quickly.
    haze: vec3f,
    thick: f32,
}

fn look_along(s: Stage, at: vec2f) -> vec3f {
    let ahead = normalize(s.at - s.eye);
    let right = normalize(cross(ahead, vec3f(0.0, 1.0, 0.0)));
    let up = cross(right, ahead);
    return normalize(ahead + (right * at.x + up * at.y) * s.wide);
}

// The light coming back along one ray, and how solid what it hit is. In a
// `Paint` here, `mask` is how much of a mirror a surface is, and a gloss over
// 1 is how brightly it glows by itself.
fn lit_at(cell: i32, s: Stage, eye: vec3f, way: vec3f, hit: vec2f) -> vec4f {
    let p = eye + way * hit.x;
    let n = normal_at(cell, p, 0.0008 + 0.0006 * hit.x);
    let look = paint(cell, hit.y, p, n);
    let sun = normalize(s.sun);
    let light = shadow(cell, p + n * (0.004 + 0.001 * hit.x), sun, s.far * 0.5, s.sharp);
    let open = openness(cell, p, n, 0.35);
    var gloss = look.gloss;
    var glow = 0.0;
    if gloss > 1.0 {
        glow = gloss - 1.0;
        gloss = 0.3;
    }
    var c = light_on(Paint(look.color, gloss, 0.0), n, -way, sun, s.sun_color * light, s.sky, s.ground, open);
    c += look.color * glow;
    c += lamps(cell, p, n, -way, look.color, gloss) * (0.4 + 0.6 * open);
    c = mix(c, s.haze, 1.0 - exp(-hit.x * s.thick));
    return vec4f(c, look.mask);
}

fn seen(cell: i32, s: Stage, at: vec2f) -> vec4f {
    let way = look_along(s, at);
    let hit = march(cell, s.eye, way, s.far);
    if hit.y < 0.0 {
        let back = behind(cell, way, at);
        return vec4f(exposed(back.rgb), back.a);
    }
    let first = lit_at(cell, s, s.eye, way, hit);
    var c = first.rgb;
    if first.a > 0.01 {
        let p = s.eye + way * hit.x;
        let n = normal_at(cell, p, 0.001);
        let off = reflect(way, n);
        let next = march(cell, p + n * 0.01, off, s.far);
        var seen_there = behind(cell, off, vec2f(9.0)).rgb;
        if next.y >= 0.0 {
            seen_there = lit_at(cell, s, p + n * 0.01, off, next).rgb;
        }
        let edge = pow(1.0 - max(dot(n, -way), 0.0), 4.0);
        c = mix(c, seen_there, clamp(first.a + (1.0 - first.a) * edge * step(0.05, first.a), 0.0, 1.0));
    }
    return vec4f(exposed(c), 1.0);
}

// A lamp at `at` that reaches about `reach`, on a surface at `p`.
fn lamp(p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32, at: vec3f, light: vec3f, reach: f32) -> vec3f {
    let to = at - p;
    let d = length(to);
    let way = to / max(d, 0.001);
    let fall = 1.0 / (1.0 + (d * d) / (reach * reach));
    let shine = pow(max(dot(n, normalize(way + eye)), 0.0), mix(8.0, 120.0, gloss * gloss)) * gloss * 1.6;
    return light * fall * (color * max(dot(n, way), 0.0) + shine);
}

// Planks along x, each `wide` across: (which board, how near its edge, along).
fn planks(p: vec2f, wide: f32, long: f32) -> vec3f {
    let row = floor(p.y / wide);
    let x = p.x + hash1(row) * long;
    let board = row * 17.0 + floor(x / long);
    let edge = min(abs(fract(p.y / wide) - 0.5), 1.0);
    let end = abs(fract(x / long) - 0.5);
    let gap = max(smoothstep(0.47, 0.5, edge), smoothstep(0.5 - 0.012 / long, 0.5, end));
    return vec3f(hash1(board), gap, x);
}

fn wood(p: vec2f, dark: vec3f, light: vec3f) -> vec3f {
    return mix(light, dark, grain_of(p));
}

// Round things heaped in a tray, `half` across each way, in two layers: how
// far the nearest is, and a number of its own.
fn heap(p: vec3f, half: vec2f, r: f32) -> vec2f {
    var best = vec2f(9.0, 0.0);
    for (var layer = 0; layer < 2; layer++) {
        let q = p - vec3f(f32(layer) * r, r * (0.8 + 1.45 * f32(layer)), f32(layer) * r);
        let most = floor(half / (2.0 * r) - 0.4 * f32(layer));
        let id = clamp(round(q.xz / (2.0 * r)), -most, most);
        for (var i = 0; i < 4; i++) {
            let c = clamp(id + vec2f(f32(i % 2), f32(i / 2)) * sign(q.xz - id * 2.0 * r + 0.0001), -most, most);
            let wobble = vec3f(hash2(c + 3.1), hash2(c + 7.7), hash2(c + 1.3)) - 0.5;
            let d = length(q - vec3f(c.x * 2.0 * r, 0.0, c.y * 2.0 * r) - wobble * r * 0.5) - r;
            if d < best.x {
                best = vec2f(d, hash2(c + 11.0 * f32(layer)));
            }
        }
    }
    return best;
}

// Soap film: the colours that slide over a bubble.
fn film(k: f32) -> vec3f {
    return 0.5 + 0.5 * cos(6.2831853 * (vec3f(1.0, 1.25, 1.55) * k + vec3f(0.0, 0.33, 0.62)));
}

