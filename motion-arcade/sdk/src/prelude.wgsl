// What every sheet of pictures can build with (see `art.rs`): shapes given by
// the distance to their surface, noise, and light. A sheet's own shader
// follows this and has `map`, `paint` and `picture`.

// ---- Colours ----

// An sRGB hex colour as linear light.
fn hex(c: u32) -> vec3f {
    let s = vec3f(f32((c >> 16u) & 255u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.0;
    return select(pow((s + 0.055) / 1.055, vec3f(2.4)), s / 12.92, s <= vec3f(0.04045));
}

// What a surface is like: its colour, how glossy it is from 0 to 1, and how
// much of it takes the colour that a game tints the picture with.
struct Paint {
    color: vec3f,
    gloss: f32,
    mask: f32,
}

fn plain(color: vec3f, gloss: f32) -> Paint {
    return Paint(color, gloss, 0.0);
}

// ---- Moving things about ----

fn turn(p: vec2f, angle: f32) -> vec2f {
    let c = cos(angle);
    let s = sin(angle);
    return vec2f(p.x * c + p.y * s, p.y * c - p.x * s);
}

fn turn_x(p: vec3f, angle: f32) -> vec3f {
    let q = turn(p.yz, angle);
    return vec3f(p.x, q.x, q.y);
}

fn turn_y(p: vec3f, angle: f32) -> vec3f {
    let q = turn(p.xz, angle);
    return vec3f(q.x, p.y, q.y);
}

fn turn_z(p: vec3f, angle: f32) -> vec3f {
    return vec3f(turn(p.xy, angle), p.z);
}

// ---- Shapes ----

fn ball(p: vec3f, r: f32) -> f32 {
    return length(p) - r;
}

fn egg(p: vec3f, r: vec3f) -> f32 {
    let k = length(p / r);
    return k * (k - 1.0) / max(length(p / (r * r)), 0.0001);
}

fn block(p: vec3f, half: vec3f, r: f32) -> f32 {
    let q = abs(p) - half + r;
    return length(max(q, vec3f(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - r;
}

// A line from `a` to `b` with round ends, `ra` thick at one and `rb` at the other.
fn limb(p: vec3f, a: vec3f, b: vec3f, ra: f32, rb: f32) -> f32 {
    let along = b - a;
    let k = clamp(dot(p - a, along) / max(dot(along, along), 0.00001), 0.0, 1.0);
    return length(p - a - along * k) - mix(ra, rb, k);
}

// A ring lying flat, round the y axis.
fn ring(p: vec3f, r: f32, thick: f32) -> f32 {
    return length(vec2f(length(p.xz) - r, p.y)) - thick;
}

// A drum standing on the y axis, `h` from its middle to its ends.
fn drum(p: vec3f, r: f32, h: f32, soft: f32) -> f32 {
    let q = vec2f(length(p.xz) - r, abs(p.y) - h) + soft;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - soft;
}

// A cone standing on the y axis from a radius of `low` at -h to `high` at h.
fn cone(p: vec3f, low: f32, high: f32, h: f32, soft: f32) -> f32 {
    let r = mix(low, high, clamp((p.y + h) / (2.0 * h), 0.0, 1.0));
    let slope = (low - high) / (2.0 * h);
    let side = (length(p.xz) - r) / sqrt(1.0 + slope * slope);
    let q = vec2f(side, abs(p.y) - h) + soft;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - soft;
}

// Two shapes run together over a distance of `k`, and one cut out of another.
fn join(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

fn carve(a: f32, b: f32, k: f32) -> f32 {
    return -join(-a, b, k);
}

// The nearer of two (distance, what it is made of).
fn nearer(a: vec2f, b: vec2f) -> vec2f {
    return select(b, a, a.x < b.x);
}

// ---- Noise ----

fn hash1(n: f32) -> f32 {
    return fract(sin(n * 127.1) * 43758.547);
}

fn hash2(p: vec2f) -> f32 {
    var q = fract(p * vec2f(0.1031, 0.1030));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.y);
}

fn hash3(p: vec3f) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

// Smooth bumps, 0 to 1, about one to each unit.
fn bumps2(p: vec2f) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2f(1.0, 0.0)), s.x), mix(hash2(i + vec2f(0.0, 1.0)), hash2(i + vec2f(1.0, 1.0)), s.x), s.y);
}

fn bumps3(p: vec3f) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    let low = mix(mix(hash3(i), hash3(i + vec3f(1.0, 0.0, 0.0)), s.x), mix(hash3(i + vec3f(0.0, 1.0, 0.0)), hash3(i + vec3f(1.0, 1.0, 0.0)), s.x), s.y);
    let high = mix(mix(hash3(i + vec3f(0.0, 0.0, 1.0)), hash3(i + vec3f(1.0, 0.0, 1.0)), s.x), mix(hash3(i + vec3f(0.0, 1.0, 1.0)), hash3(i + vec3f(1.0, 1.0, 1.0)), s.x), s.y);
    return mix(low, high, s.z);
}

// Bumps of several sizes on top of one another, 0 to 1.
fn cloud2(p: vec2f) -> f32 {
    var q = p;
    var sum = 0.0;
    var size = 0.5;
    for (var i = 0; i < 5; i++) {
        sum += size * bumps2(q);
        q = turn(q, 0.6) * 2.03 + 17.0;
        size *= 0.5;
    }
    return sum / 0.97;
}

fn cloud3(p: vec3f) -> f32 {
    var q = p;
    var sum = 0.0;
    var size = 0.5;
    for (var i = 0; i < 4; i++) {
        sum += size * bumps3(q);
        q = q * 2.03 + 17.0;
        size *= 0.5;
    }
    return sum / 0.94;
}

// How far `p` is from the nearest of a scatter of points, one to each unit
// square, and a number of that point's own.
fn cells2(p: vec2f) -> vec2f {
    let i = floor(p);
    var best = vec2f(9.0, 0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = i + vec2f(f32(x), f32(y));
            let at = c + 0.2 + 0.6 * vec2f(hash2(c), hash2(c + 71.7));
            let d = length(p - at);
            if d < best.x {
                best = vec2f(d, hash2(c + 13.3));
            }
        }
    }
    return best;
}

// Wood with its grain along y: 0 in the light part and 1 in the dark.
fn grain_of(p: vec2f) -> f32 {
    let wave = cloud2(vec2f(p.x * 3.0, p.y * 0.35));
    let lines = 0.5 + 0.5 * sin((p.x + wave * 0.5) * 46.0);
    return clamp(0.55 * lines * bumps2(vec2f(p.x * 9.0, p.y * 0.8)) + 0.5 * bumps2(vec2f(p.x * 70.0, p.y * 2.5)), 0.0, 1.0);
}

// ---- Seeing: these all look at the sheet's own `map`. ----

fn normal_at(cell: i32, p: vec3f, e: f32) -> vec3f {
    let k = vec2f(1.0, -1.0);
    return normalize(k.xyy * map(cell, p + k.xyy * e).x + k.yyx * map(cell, p + k.yyx * e).x + k.yxy * map(cell, p + k.yxy * e).x + k.xxx * map(cell, p + k.xxx * e).x);
}

// Follows a ray from `from` along `way`: how far it goes and what it hits.
// Past `most` it has hit nothing, and what it hit is -1.
fn march(cell: i32, start: vec3f, way: vec3f, most: f32) -> vec2f {
    var t = 0.0;
    for (var i = 0; i < 160; i++) {
        let hit = map(cell, start + way * t);
        if abs(hit.x) < 0.0004 * (1.0 + t) {
            return vec2f(t, hit.y);
        }
        t += hit.x * 0.9;
        if t > most {
            break;
        }
    }
    return vec2f(most, -1.0);
}

// How much of a lamp in the direction `way` reaches `p`, from 0 to 1. The
// smaller `sharp` is, the softer the shadow's edge.
fn shadow(cell: i32, p: vec3f, way: vec3f, most: f32, sharp: f32) -> f32 {
    var light = 1.0;
    var t = 0.02;
    for (var i = 0; i < 48; i++) {
        let d = map(cell, p + way * t).x;
        light = min(light, sharp * d / t);
        t += clamp(d, 0.012, 0.35);
        if light < 0.004 || t > most {
            break;
        }
    }
    light = clamp(light, 0.0, 1.0);
    return light * light * (3.0 - 2.0 * light);
}

// How open the surface at `p` is to the sky, from 0 in a crack to 1.
fn openness(cell: i32, p: vec3f, n: vec3f, reach: f32) -> f32 {
    var shut = 0.0;
    var size = 1.0;
    for (var i = 1; i <= 5; i++) {
        let h = reach * f32(i) / 5.0;
        shut += (h - map(cell, p + n * h).x) * size;
        size *= 0.75;
    }
    return clamp(1.0 - 1.1 * shut / reach, 0.0, 1.0);
}

// Light on a surface: `sun` is the colour of the lamp in the direction `way`,
// already dimmed by any shadow; `sky` and `ground` are the colours of the
// light from above and below.
fn light_on(paint: Paint, n: vec3f, eye: vec3f, way: vec3f, sun: vec3f, sky: vec3f, ground: vec3f, open: f32) -> vec3f {
    let facing = max(dot(n, way), 0.0);
    let around = mix(ground, sky, 0.5 + 0.5 * n.y) * open;
    var c = paint.color * (sun * facing + around);
    let half = normalize(way + eye);
    let sharp = mix(6.0, 180.0, paint.gloss * paint.gloss);
    let shine = pow(max(dot(n, half), 0.0), sharp) * (sharp + 8.0) / 60.0;
    let edge = pow(1.0 - max(dot(n, eye), 0.0), 5.0);
    c += sun * shine * facing * paint.gloss * 0.35;
    c += sky * (0.04 + 0.6 * edge) * paint.gloss * open;
    return c;
}

// Squeezes bright light into what a screen can show, keeping its colour.
fn exposed(c: vec3f) -> vec3f {
    let x = max(c, vec3f(0.0));
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.0), vec3f(1.0));
}
