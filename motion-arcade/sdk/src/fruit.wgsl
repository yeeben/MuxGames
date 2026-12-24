// The fruit, the spike ball and the heart. Cell 2k is fruit k whole and cell
// 2k + 1 is the same one cut in half, seen from the cut side; k is its place
// in `fruit::Kind`. In here 1.0 is a fruit's radius, and a cell shows 1.4.

const APPLE = 0;
const ORANGE = 1;
const PEAR = 2;
const LEMON = 3;
const MELON = 4;
const BANANA = 5;
const STRAWBERRY = 6;
const PEACH = 7;
const KIWI = 8;
const PLUM = 9;
const PINEAPPLE = 10;

const SKIN = 1.0;
const STEM = 2.0;
const LEAF = 3.0;
const SPIKE = 4.0;

// Leans a fruit towards you a little, so that you see the top of it.
fn lean(kind: i32, p: vec3f) -> vec3f {
    if kind == APPLE || kind == PEACH || kind == PLUM || kind == ORANGE {
        return turn_x(p, 0.42);
    }
    if kind == STRAWBERRY || kind == PINEAPPLE || kind == PEAR {
        return turn_x(p, 0.16);
    }
    return p;
}

fn crease(p: vec3f, deep: f32) -> f32 {
    let front = smoothstep(-0.2, 0.5, p.z + 0.4 * p.y);
    return deep * front * exp(-abs(p.x - 0.1 * p.y) * 14.0);
}

// The body of a fruit alone, without stem or leaves.
fn body(kind: i32, p: vec3f) -> f32 {
    let r = length(p.xz);
    switch kind {
        case APPLE: {
            let wide = r * (1.0 - 0.13 * p.y);
            let lumps = 0.02 * cos(atan2(p.x, p.z) * 5.0) * smoothstep(0.1, -0.9, p.y);
            return (length(vec2f(wide - 0.32, p.y * 0.98 + 0.02)) - 0.6 - lumps) * 0.85;
        }
        case ORANGE: {
            return length(p * vec3f(1.0, 1.05, 1.0)) - 0.94 + 0.03 * exp(-r * 9.0) * step(0.0, p.y);
        }
        case PEAR: {
            let low = egg(p - vec3f(0.0, -0.3, 0.0), vec3f(0.69, 0.66, 0.69));
            let high = egg(p - vec3f(0.03, 0.46, 0.0), vec3f(0.36, 0.44, 0.36));
            return join(low, high, 0.55);
        }
        case LEMON: {
            let nub = egg(vec3f(abs(p.x) - 0.88, p.y, p.z), vec3f(0.22, 0.17, 0.17));
            return join(egg(p, vec3f(0.93, 0.7, 0.7)), nub, 0.28);
        }
        case MELON: {
            return egg(p, vec3f(1.12, 1.0, 1.0));
        }
        case BANANA: {
            let q = p.xy - vec2f(0.0, 0.62);
            let a = clamp(atan2(q.x, -q.y), -1.12, 1.12);
            let spine = 0.93 * vec2f(sin(a), -cos(a));
            let out = vec3f(q - spine, p.z);
            let k = abs(a) / 1.12;
            var thick = mix(0.27, 0.12, smoothstep(0.35, 1.0, k));
            if a < 0.0 {
                thick = mix(thick, 0.065, smoothstep(0.86, 1.0, k));
            }
            // Five soft ridges run along it.
            let round = atan2(out.z, dot(out.xy, normalize(spine)));
            return (length(out) - thick * (1.0 + 0.055 * cos(round * 5.0))) * 0.9;
        }
        case STRAWBERRY: {
            let top = egg(p - vec3f(0.0, 0.18, 0.0), vec3f(0.72, 0.52, 0.66));
            let tip = ball(p - vec3f(0.0, -0.6, 0.0), 0.24);
            return join(top, tip, 0.85);
        }
        case PEACH: {
            return (length(p * vec3f(1.0, 1.05, 1.0)) - 0.93 + crease(p, 0.1) + 0.12 * exp(-r * 5.0) * smoothstep(0.0, 0.5, p.y)) * 0.85;
        }
        case KIWI: {
            return egg(p, vec3f(0.98, 0.82, 0.82));
        }
        case PLUM: {
            return (egg(p, vec3f(0.86, 0.94, 0.86)) + crease(p, 0.05) + 0.08 * exp(-r * 6.0) * smoothstep(0.0, 0.5, p.y)) * 0.9;
        }
        case PINEAPPLE: {
            return egg(p - vec3f(0.0, -0.22, 0.0), vec3f(0.68, 0.84, 0.68));
        }
        default: {
            return 1.0;
        }
    }
}

fn leaf(p: vec3f, base: vec3f, angle: f32, long: f32, wide: f32) -> f32 {
    var q = turn_z(p - base, angle);
    q.x -= long;
    q.y -= -0.22 * q.x * q.x / long;
    let fold = abs(q.z) * 0.3;
    return egg(vec3f(q.x, q.y - fold, q.z), vec3f(long, 0.035, wide)) * 0.6;
}

fn extras(kind: i32, p: vec3f) -> vec2f {
    var hit = vec2f(9.0, 0.0);
    switch kind {
        case APPLE: {
            hit = vec2f(limb(p, vec3f(0.0, 0.3, 0.0), vec3f(0.1, 1.02, 0.02), 0.035, 0.055), STEM);
            hit = nearer(hit, vec2f(leaf(turn_y(p, 0.35), vec3f(0.05, 0.72, 0.05), 0.42, 0.3, 0.16), LEAF));
        }
        case ORANGE: {
            hit = vec2f(drum(p - vec3f(0.0, 0.88, 0.0), 0.085, 0.03, 0.02), STEM);
            hit = nearer(hit, vec2f(leaf(turn_y(p, 0.5), vec3f(0.02, 0.9, 0.0), 0.25, 0.3, 0.15), LEAF));
        }
        case PEAR: {
            hit = vec2f(limb(p, vec3f(0.02, 0.8, 0.0), vec3f(0.14, 1.2, 0.03), 0.032, 0.05), STEM);
        }
        case PEACH: {
            hit = vec2f(limb(p, vec3f(0.0, 0.5, 0.0), vec3f(0.06, 0.98, 0.0), 0.04, 0.05), STEM);
            hit = nearer(hit, vec2f(leaf(turn_y(p, 0.4), vec3f(0.04, 0.78, 0.0), 0.3, 0.34, 0.13), LEAF));
        }
        case PLUM: {
            hit = vec2f(limb(p, vec3f(0.0, 0.5, 0.0), vec3f(0.14, 1.12, 0.0), 0.03, 0.04), STEM);
        }
        case STRAWBERRY: {
            for (var i = 0; i < 7; i++) {
                let a = f32(i) * 0.8976 + 0.3;
                let q = turn_y(p - vec3f(0.0, 0.62, 0.0), a);
                hit = nearer(hit, vec2f(leaf(q, vec3f(0.0, 0.05, 0.0), -0.3, 0.26, 0.11), LEAF));
            }
            hit = nearer(hit, vec2f(limb(p, vec3f(0.0, 0.6, 0.0), vec3f(0.05, 0.98, 0.0), 0.035, 0.045), LEAF));
        }
        case PINEAPPLE: {
            for (var i = 0; i < 11; i++) {
                let ring = f32(i / 4);
                let a = f32(i) * 1.7 + 0.4;
                let q = turn_y(p - vec3f(0.0, 0.52, 0.0), a);
                let out = 0.5 - 0.17 * ring;
                let tall = 0.42 + 0.15 * ring;
                // A blade that curves outwards, in two pieces.
                let knee = vec3f(out * 0.35, tall * 0.62, 0.0);
                let tip = vec3f(out * 0.95, tall, 0.0);
                let flat = vec3f(q.x, q.y, q.z * 0.55);
                let blade = join(limb(flat, vec3f(0.03, 0.0, 0.0), knee, 0.075, 0.055), limb(flat, knee, tip, 0.055, 0.006), 0.05);
                hit = nearer(hit, vec2f(blade * 0.8, LEAF));
            }
        }
        default: {}
    }
    return hit;
}

fn heart_shape(p: vec3f) -> f32 {
    let q = vec3f(abs(p.x), p.y, p.z);
    let lobe = egg(turn_z(q - vec3f(0.36, 0.1, 0.0), -0.66), vec3f(0.52, 0.88, 0.46));
    return lobe * 0.9;
}

fn spikes(p: vec3f) -> vec2f {
    var hit = vec2f(ball(p, 0.66), SKIN);
    // Points round the ball: a ring facing you and two smaller ones.
    for (var i = 0; i < 17; i++) {
        var way = vec3f(0.0, 0.0, 1.0);
        if i < 9 {
            let a = f32(i) * 0.6981;
            way = vec3f(cos(a), sin(a), 0.05);
        } else if i < 15 {
            let a = f32(i) * 1.0472 + 0.3;
            way = vec3f(cos(a) * 0.72, sin(a) * 0.72, 0.7);
        } else if i == 16 {
            way = vec3f(0.12, 0.1, 1.0);
        } else {
            continue;
        }
        way = normalize(way);
        hit = nearer(hit, vec2f(limb(p, way * 0.55, way * 1.16, 0.17, 0.0) * 0.9, SPIKE));
        // The collar each one is screwed into.
        hit = nearer(hit, vec2f(limb(p, way * 0.6, way * 0.7, 0.2, 0.19), STEM));
    }
    return hit;
}

fn map(cell: i32, at: vec3f) -> vec2f {
    let kind = cell / 2;
    let p = at * 1.4;
    var hit = vec2f(9.0, 0.0);
    if cell == 23 {
        hit = vec2f(heart_shape(p * 0.86) / 0.86, SKIN);
    } else if cell == 22 {
        hit = spikes(p);
    } else if cell % 2 == 1 {
        // Half a fruit, its cut side towards you, with the wet of the flesh
        // standing up a little.
        let wet = 0.012 * bumps2(p.xy * 9.0) + 0.006 * bumps2(p.xy * 26.0);
        hit = vec2f(carve(body(kind, p), -(p.z - 0.08 + wet), 0.09), SKIN);
    } else {
        let q = lean(kind, p);
        var d = body(kind, q);
        if d < 0.12 {
            if kind == ORANGE || kind == LEMON {
                d += 0.011 * smoothstep(0.35, 0.75, bumps3(q * 17.0)) + 0.004 * bumps3(q * 40.0);
            } else if kind == STRAWBERRY {
                let seed = strawberry_seed(q);
                d += 0.035 * smoothstep(0.3, 0.12, seed.x) - 0.026 * smoothstep(0.16, 0.05, seed.x);
            } else if kind == PINEAPPLE {
                let eye = pineapple_eye(q);
                d += 0.075 * smoothstep(0.32, 0.5, eye.x) - 0.03 * smoothstep(0.12, 0.0, eye.y);
            } else if kind == KIWI {
                d += 0.012 * bumps3(q * vec3f(22.0, 60.0, 60.0));
            }
        }
        hit = vec2f(d * 0.85, SKIN);
        hit = nearer(hit, extras(kind, q));
    }
    return vec2f(hit.x / 1.4, hit.y);
}

// How far this is from the middle of the nearest seed (or eye), with the
// rows of them winding round the fruit: longest side, and round.
fn strawberry_seed(p: vec3f) -> vec2f {
    let y = p.y * 5.2;
    let row = floor(y);
    let x = atan2(p.x, p.z) / 6.2831853 * 11.0 + 0.5 * (row - 2.0 * floor(row / 2.0));
    let c = vec2f(fract(x) - 0.5, (fract(y) - 0.5) * 0.7);
    let narrow = clamp(length(p.xz) / 0.6, 0.25, 1.2);
    return vec2f(length(c * vec2f(narrow * 1.5, 0.85)), 0.0);
}

fn pineapple_eye(p: vec3f) -> vec2f {
    let a = atan2(p.x, p.z) / 6.2831853 * 9.0;
    let y = (p.y + 0.22) * 3.1;
    let one = fract(a + y * 0.5) - 0.5;
    let two = fract(a - y * 0.5) - 0.5;
    return vec2f(max(abs(one), abs(two)), length(vec2f(one, two)));
}

fn whole(kind: i32, what: f32, p: vec3f) -> Paint {
    if what == STEM {
        return plain(mix(hex(0x5A3A1Eu), hex(0x8A6A3Au), bumps3(p * 14.0)), 0.15);
    }
    if what == LEAF {
        let vein = smoothstep(0.02, 0.0, abs(p.z) - 0.004);
        var c = mix(hex(0x1F6B2Cu), hex(0x5DB43Fu), cloud3(p * 5.0));
        if kind == PINEAPPLE {
            c = mix(hex(0x2A6B33u), hex(0x8CC152u), smoothstep(0.5, 1.2, p.y) * 0.8);
        }
        return plain(mix(c, hex(0x9AD05Eu), vein * 0.5), 0.45);
    }
    let fine = bumps3(p * 34.0);
    let soft = cloud3(p * 2.4);
    let round = atan2(p.x, p.z);
    switch kind {
        case APPLE: {
            let streaks = bumps2(vec2f(round * 13.0, p.y * 1.6)) * 0.6 + bumps2(vec2f(round * 30.0, p.y * 2.0)) * 0.4;
            let top = smoothstep(0.38, 0.62, p.y + 0.35 * (streaks - 0.5)) * smoothstep(0.75, 0.1, length(p.xz));
            var c = mix(hex(0xB90F1Eu), hex(0xF0402Eu), streaks * 0.85);
            c = mix(c, hex(0xE9C04Au), top * 0.85);
            c = mix(c, hex(0xF7C98Au), smoothstep(0.82, 0.9, fine) * 0.5);
            return plain(c, 0.86);
        }
        case ORANGE: {
            return plain(mix(hex(0xF36A08u), hex(0xFFA21Fu), 0.35 * fine + 0.65 * soft), 0.6);
        }
        case PEAR: {
            var c = mix(hex(0x9CBF2Eu), hex(0xD9DC57u), soft);
            c = mix(c, hex(0xD97B3Au), smoothstep(0.25, 0.75, p.x * 0.7 - p.y * 0.35 + 0.35 * soft) * 0.55);
            c = mix(c, hex(0x7A6A2Bu), smoothstep(0.74, 0.86, fine) * 0.6);
            return plain(c, 0.6);
        }
        case LEMON: {
            let green = smoothstep(0.75, 1.05, abs(p.x)) * 0.35;
            return plain(mix(mix(hex(0xFFC90Eu), hex(0xFFE43Au), 0.4 * fine + 0.6 * soft), hex(0xA9C22Fu), green), 0.68);
        }
        case MELON: {
            // Stripes run from end to end, with ragged edges.
            let a = atan2(p.y, p.z) + 0.25 * (cloud2(vec2f(p.x * 3.0, atan2(p.y, p.z) * 2.0)) - 0.5) + 0.16 * (bumps2(vec2f(p.x * 11.0, atan2(p.y, p.z) * 7.0)) - 0.5);
            let stripe = smoothstep(-0.25, 0.35, sin(a * 9.0));
            var c = mix(hex(0x8CC95Bu), hex(0x14522Au), stripe);
            c *= 0.85 + 0.3 * fine;
            return plain(c, 0.7);
        }
        case BANANA: {
            let end = smoothstep(0.82, 0.96, abs(p.x) + 0.2 * (soft - 0.5));
            var c = mix(hex(0xFFD21Fu), hex(0xFFE765u), soft);
            c = mix(c, hex(0x9DB53Au), smoothstep(-0.55, -0.85, p.x) * 0.55);
            c = mix(c, hex(0x4B3318u), end * step(0.0, p.x) + 0.7 * smoothstep(0.88, 0.98, -p.x));
            c = mix(c, hex(0x7A4E1Cu), smoothstep(0.76, 0.86, bumps3(p * vec3f(9.0, 16.0, 16.0))) * 0.65);
            return plain(c, 0.5);
        }
        case STRAWBERRY: {
            let seed = strawberry_seed(p);
            var c = mix(hex(0xC80A24u), hex(0xF3283Au), soft);
            c = mix(c, hex(0xFFB59Au), smoothstep(0.42, 0.66, p.y) * 0.5);
            c = mix(c, hex(0xFFD86Bu), smoothstep(0.16, 0.1, seed.x));
            return plain(c, 0.88);
        }
        case PEACH: {
            var c = mix(hex(0xFFB65Cu), hex(0xF26A4Bu), smoothstep(0.3, 0.75, soft * 0.8 + 0.35 * p.x + 0.25));
            c = mix(c, hex(0xC93A3Au), smoothstep(0.62, 0.95, soft + 0.3 * p.x) * 0.6);
            return plain(c * (0.92 + 0.16 * fine), 0.24);
        }
        case KIWI: {
            let hair = bumps3(p * vec3f(16.0, 70.0, 70.0));
            return plain(mix(hex(0x5E4320u), hex(0xA88650u), 0.65 * hair + 0.35 * soft), 0.16);
        }
        case PLUM: {
            let c = mix(hex(0x431058u), hex(0x8A2A7Fu), soft);
            // The pale dust that a ripe plum wears.
            return plain(mix(c, hex(0x9A8FC9u), 0.4 * smoothstep(0.45, 0.8, cloud3(p * 4.0 + 7.0))), 0.62);
        }
        case PINEAPPLE: {
            let eye = pineapple_eye(p);
            var c = mix(hex(0xF2A81Cu), hex(0xC9701Au), smoothstep(0.2, 0.46, eye.x));
            c = mix(c, hex(0x6B8A2Eu), smoothstep(0.38, 0.5, eye.x) * 0.75);
            c = mix(c, hex(0x5A3514u), smoothstep(0.14, 0.02, eye.y));
            return plain(c, 0.45);
        }
        default: {
            return plain(vec3f(0.5), 0.2);
        }
    }
}

// A seed: how much of this place on the cut side is it.
fn pip(p: vec2f, at: vec2f, angle: f32, size: vec2f) -> f32 {
    let q = turn(p - at, angle) / size;
    return smoothstep(1.1, 0.85, length(q * vec2f(1.0 + 0.35 * q.y, 1.0)));
}

// Segments like an orange's: 0 on the skin between two, 1 inside.
fn segments(p: vec2f, count: f32) -> f32 {
    let a = atan2(p.y, p.x) / 6.2831853 * 11.0 + 0.25;
    let side = abs(fract(a) - 0.5) * 2.0;
    return smoothstep(1.0, 0.94 - 0.05 / max(length(p), 0.1), side);
}

fn cut_side(kind: i32, p: vec3f) -> Paint {
    let q = p.xy;
    // How far in from the skin this is.
    let deep = -body(kind, vec3f(q, 0.0));
    let r = length(q);
    let fibre = bumps2(vec2f(atan2(q.y, q.x) * 16.0, r * 5.0));
    let soft = cloud2(q * 4.0);
    let skin = whole(kind, SKIN, vec3f(q, 0.3)).color;
    var c = vec3f(1.0);
    var gloss = 0.6;
    switch kind {
        case APPLE: {
            c = mix(hex(0xFBE9B7u), hex(0xFFF8E0u), soft);
            c = mix(c, hex(0xDCE39Au), smoothstep(0.16, 0.04, deep) * 0.6);
            let core = length(vec2f(abs(q.x) - 0.12, q.y) * vec2f(1.0, 0.8));
            c = mix(c, hex(0xE4D595u), smoothstep(0.035, 0.0, abs(core - 0.24)) * 0.7);
            let seeds = pip(vec2f(abs(q.x), q.y), vec2f(0.13, 0.0), 0.35, vec2f(0.055, 0.12));
            c = mix(c, hex(0x3A1F10u), seeds);
            gloss = 0.5;
        }
        case ORANGE, LEMON: {
            let round = select(q, q * vec2f(0.76, 1.03), kind == LEMON);
            let inner = select(hex(0xFF8A12u), hex(0xFFD92Eu), kind == LEMON);
            let bright = select(hex(0xFFC04Au), hex(0xFFF07Au), kind == LEMON);
            let inside = segments(round, 10.0) * smoothstep(0.05, 0.11, deep) * smoothstep(0.05, 0.13, length(round));
            let drops = bumps2(vec2f(atan2(round.y, round.x) * 22.0, length(round) * 6.0));
            c = mix(hex(0xFFF3D8u), mix(inner, bright, drops), inside);
            gloss = mix(0.3, 0.95, inside);
        }
        case PEAR: {
            c = mix(hex(0xF3EFC0u), hex(0xFFFCE6u), soft);
            let heart = length((q - vec2f(0.0, -0.28)) * vec2f(1.0, 0.75));
            c = mix(c, hex(0xDDD48Fu), smoothstep(0.04, 0.0, abs(heart - 0.22)) * 0.6);
            c = mix(c, hex(0x3A1F10u), pip(vec2f(abs(q.x), q.y), vec2f(0.1, -0.28), 0.3, vec2f(0.05, 0.11)));
        }
        case MELON: {
            c = mix(hex(0xE41B3Cu), hex(0xFF4A58u), 0.6 * soft + 0.4 * fibre);
            c = mix(c, hex(0xFF8A86u), smoothstep(0.3, 0.12, deep) * 0.6);
            c = mix(c, hex(0xF4F7D8u), smoothstep(0.17, 0.12, deep));
            c = mix(c, hex(0x9FD07Cu), smoothstep(0.1, 0.06, deep));
            var seeds = 0.0;
            for (var i = 0; i < 16; i++) {
                let a = f32(i) * 0.3927 + 0.12 * hash1(f32(i));
                let far = select(0.62, 0.36, i % 2 == 0);
                let spot = vec2f(cos(a) * far * 1.1, sin(a) * far);
                seeds = max(seeds, pip(q, spot, 1.5708 - a, vec2f(0.036, 0.07)));
            }
            c = mix(c, hex(0x1A0D0Bu), seeds);
            gloss = 0.85;
        }
        case BANANA: {
            c = mix(hex(0xFFEDB0u), hex(0xFFF9DEu), soft);
            c = mix(c, hex(0xE8CF86u), smoothstep(0.02, 0.0, abs(deep - 0.2)) * 0.5);
            c = mix(c, hex(0x7A5A2Au), smoothstep(0.62, 0.8, bumps2(vec2f(q.x * 15.0, q.y * 15.0))) * smoothstep(0.17, 0.23, deep));
            gloss = 0.35;
        }
        case STRAWBERRY: {
            c = mix(hex(0xF0314Bu), hex(0xFFD9D2u), smoothstep(0.1, 0.42, deep) * (0.7 + 0.3 * fibre));
            c = mix(c, hex(0xFFF4EEu), smoothstep(0.24, 0.05, length((q - vec2f(0.0, 0.1)) * vec2f(1.6, 0.8))));
            gloss = 0.85;
        }
        case PEACH: {
            c = mix(hex(0xFFB03Bu), hex(0xFFD27Au), 0.5 * soft + 0.5 * fibre);
            c = mix(c, hex(0xE0543Au), smoothstep(0.62, 0.4, r) * 0.75);
            let stone = length(q * vec2f(1.2, 1.0));
            c = mix(c, mix(hex(0x5B2C16u), hex(0x9A5A30u), cloud2(q * vec2f(20.0, 9.0))), smoothstep(0.38, 0.35, stone));
            gloss = 0.7;
        }
        case KIWI: {
            let far = length(q * vec2f(0.84, 1.0));
            let rays = bumps2(vec2f(atan2(q.y, q.x) * 14.0, 1.0));
            c = mix(hex(0x5C9A1Fu), hex(0xA6D13Au), rays * 0.7 + 0.3 * soft);
            c = mix(c, hex(0xC9E58Au), smoothstep(0.5, 0.26, far) * 0.6);
            c = mix(c, hex(0xF5F6D8u), smoothstep(0.27, 0.2, far));
            var seeds = 0.0;
            for (var i = 0; i < 26; i++) {
                let a = f32(i) * 0.24166;
                let out = 0.36 + 0.08 * hash1(f32(i) + 0.3);
                seeds = max(seeds, pip(q * vec2f(0.84, 1.0), vec2f(cos(a), sin(a)) * out, 1.5708 - a, vec2f(0.018, 0.04)));
            }
            c = mix(c, hex(0x15110Du), seeds);
            gloss = 0.9;
        }
        case PLUM: {
            c = mix(hex(0xE9A41Fu), hex(0xF8D25Au), 0.5 * soft + 0.5 * fibre);
            c = mix(c, hex(0xB5284Au), smoothstep(0.2, 0.04, deep) * 0.8);
            c = mix(c, mix(hex(0x6B3C1Au), hex(0xA87038u), soft), smoothstep(0.34, 0.31, length(q * vec2f(1.3, 1.0))));
            gloss = 0.8;
        }
        default: {
            c = mix(hex(0xFFD23Cu), hex(0xFFF0A0u), 0.65 * fibre + 0.35 * soft);
            c = mix(c, hex(0xFFF7CFu), smoothstep(0.26, 0.18, length((q - vec2f(0.0, -0.22)) * vec2f(1.2, 1.0))));
            gloss = 0.8;
        }
    }
    let rim = smoothstep(0.075, 0.045, deep);
    return plain(mix(c, skin, rim), gloss);
}

fn paint(cell: i32, what: f32, at: vec3f, n: vec3f) -> Paint {
    let p = at * 1.4;
    let kind = cell / 2;
    if cell == 23 {
        return Paint(vec3f(0.92), 0.92, 1.0);
    }
    if cell == 22 {
        if what == SPIKE {
            let far = length(p);
            return plain(mix(hex(0x6B0F12u), hex(0xFF3A22u), smoothstep(0.72, 1.05, far)), 0.8);
        }
        if what == STEM {
            return plain(hex(0x3A3D46u), 0.8);
        }
        return plain(mix(hex(0x14161Bu), hex(0x2B2F38u), cloud3(p * 5.0)), 0.85);
    }
    if cell % 2 == 1 {
        return cut_side(kind, p);
    }
    return whole(kind, what, lean(kind, p));
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    return vec4f(0.0);
}
