// Catch: a jam kitchen. Picture 1 is the copper pan that follows each palm.

const COPPER = 1.0;
const JAM = 2.0;
const HANDLE = 3.0;
const SHELF = 4.0;
const GLASS = 5.0;
const LID = 6.0;
const LABEL = 7.0;
const TILE = 8.0;
const IRON = 9.0;
const HERB = 10.0;
const SPOON = 11.0;
const RIVET = 12.0;

fn pan(p: vec3f) -> vec2f {
    let q = turn_x(p - vec3f(0.0, -0.12, 0.0), 0.42);
    let wall = 0.62 + 0.1 * smoothstep(-0.4, 0.4, q.y);
    var body = max(length(q.xz) - wall, abs(q.y) - 0.36);
    body = max(body, -max(length(q.xz) - wall + 0.035, -q.y - 0.31));
    body = min(body, ring(q - vec3f(0.0, 0.36, 0.0), 0.715, 0.028));
    var hit = vec2f(body * 0.9, COPPER);
    // Jam, with bubbles bursting in it.
    var top = q.y - 0.14;
    for (var i = 0; i < 9; i++) {
        let a = f32(i) * 2.4;
        let r = 0.5 * sqrt((f32(i) + 0.5) / 9.0);
        top = join(top, length((q - vec3f(cos(a) * r, 0.13, sin(a) * r)) * vec3f(1.0, 1.2, 1.0)) - 0.05 - 0.05 * hash1(f32(i)), 0.04);
    }
    hit = nearer(hit, vec2f(max(max(top, length(q.xz) - wall + 0.03), -q.y - 0.3) * 0.8, JAM));
    let s = vec3f(abs(q.x), q.y, q.z);
    let grip = max(abs(length(s.xy - vec2f(0.76, 0.2)) - 0.12) , abs(s.z) - 0.02);
    hit = nearer(hit, vec2f(max(length(vec2f(length(s.xy - vec2f(0.74, 0.18)) - 0.14, s.z)) - 0.032, 0.7 - s.x), HANDLE));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.7, 0.2, 0.06), 0.022), RIVET));
    return nearer(hit, vec2f(limb(q, vec3f(0.1, 0.1, -0.1), vec3f(0.42, 0.98, -0.42), 0.035, 0.03), SPOON));
}

fn jar(p: vec3f, r: f32, tall: f32) -> vec2f {
    var hit = vec2f(drum(p, r, tall, r * 0.35), GLASS);
    hit = nearer(hit, vec2f(drum(p - vec3f(0.0, tall + 0.012, 0.0), r * 0.86, 0.02, 0.006), LID));
    // A gingham hat, tied on.
    let a = atan2(p.z, p.x);
    let q = p - vec3f(0.0, tall + 0.035, 0.0);
    let skirt = r * (0.93 + 0.07 * sin(a * 9.0)) + 0.9 * max(-q.y, 0.0);
    hit = nearer(hit, vec2f(max(length(q.xz) - skirt, max(q.y - 0.012, -q.y - 0.055)) * 0.5, LID));
    return nearer(hit, vec2f(max(drum(p + vec3f(0.0, tall * 0.1, 0.0), r + 0.002, tall * 0.42, 0.002), -p.z), LABEL));
}

fn map(cell: i32, p: vec3f) -> vec2f {
    if cell == 1 {
        return pan(p);
    }
    // A shelf along the top with jars on it, and a worktop along the bottom.
    var hit = vec2f(block(p - vec3f(0.0, 1.5, 1.15), vec3f(3.0, 0.02, 0.16), 0.006), SHELF);
    hit = nearer(hit, vec2f(block(p - vec3f(0.0, 0.2, 1.7), vec3f(3.0, 0.035, 0.45), 0.012), SHELF));
    if p.y > 1.3 {
        let n = clamp(round(p.x / 0.27), -6.0, 6.0);
        let j = p - vec3f(n * 0.27 + 0.05 * (hash1(n + 4.0) - 0.5), 1.0, 1.15);
        let tall = 0.085 + 0.03 * hash1(n + 9.0);
        if abs(n) > 1.5 {
            hit = nearer(hit, jar(j - vec3f(0.0, 0.52 + tall, 0.0), 0.08, tall));
        }
        hit.x = min(hit.x, 0.2);
    }
    // Things hanging from the shelf on hooks: ladles and bunches of herbs.
    for (var i = 0; i < 6; i++) {
        let x = array(-1.36, -1.12, -0.9, 0.92, 1.14, 1.37)[i];
        let q = p - vec3f(x, 1.46, 1.24);
        if i % 3 == 1 {
            hit = nearer(hit, vec2f(limb(q, vec3f(0.0), vec3f(0.0, -0.28, 0.0), 0.007, 0.01), COPPER));
            let b = q - vec3f(0.0, -0.31, 0.04);
            hit = nearer(hit, vec2f(max(abs(ball(b, 0.062)) - 0.004, b.y - 0.012), COPPER));
        } else {
            var leaves = 9.0;
            for (var k = 0; k < 7; k++) {
                let a = f32(k) * 2.4;
                let way = normalize(vec3f(cos(a) * 0.35, -1.0, sin(a) * 0.35));
                let along = clamp(dot(q, way), 0.0, 0.26);
                leaves = min(leaves, length(q - way * along) - 0.006 - 0.022 * abs(sin(along * 46.0 + a)) * step(0.05, along));
            }
            hit = nearer(hit, vec2f(leaves * 0.6, HERB));
        }
    }
    // On the worktop.
    for (var i = 0; i < 5; i++) {
        let at = LOW_JARS[i];
        hit = nearer(hit, jar(p - at, array(0.1, 0.085, 0.1, 0.075, 0.08)[i], at.y - 0.235));
    }
    let b = p - vec3f(0.62, 0.3, 1.78);
    hit = nearer(hit, vec2f(max(abs(length((b - vec3f(0.0, 0.09, 0.0)) * vec3f(1.0, 1.15, 1.0)) - 0.15) - 0.008, b.y - 0.04), TILE));
    let pile = heap(b - vec3f(0.0, -0.06, 0.0), vec2f(0.12, 0.12), 0.034);
    return nearer(hit, vec2f(max(pile.x, length(b.xz) - 0.15) * 0.9, JAM));
}

const LOW_JARS = array(vec3f(-1.18, 0.36, 1.62), vec3f(-0.93, 0.33, 1.78), vec3f(1.2, 0.36, 1.6), vec3f(0.97, 0.32, 1.8), vec3f(-1.33, 0.33, 1.86));

// The jar `p` is on: how far from its middle, across and up, how tall it is,
// and its number.
fn jar_of(p: vec3f) -> vec4f {
    if p.y > 1.3 {
        let n = clamp(round(p.x / 0.27), -6.0, 6.0);
        let tall = 0.085 + 0.03 * hash1(n + 9.0);
        return vec4f(p.x - n * 0.27 - 0.05 * (hash1(n + 4.0) - 0.5), p.y - 1.52 - tall, tall, abs(n));
    }
    var best = vec4f(9.0);
    var near = 9.0;
    for (var i = 0; i < 5; i++) {
        let q = p - LOW_JARS[i];
        if length(q.xz) < near {
            near = length(q.xz);
            best = vec4f(q.x, q.y, LOW_JARS[i].y - 0.235, f32(i));
        }
    }
    return best;
}

fn jam_in(id: f32) -> vec3f {
    return array(hex(0xB3122Bu), hex(0xE88A1Au), hex(0x5B1E5Eu), hex(0xD6A21Eu))[i32(id) % 4];
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            let dents = 0.88 + 0.16 * bumps3(p * 13.0);
            // Drawn shapes cannot be mirrors, so the pan has its reflections
            // painted on: bright from the window, dark from the floor.
            let sheen = 0.5 + 0.5 * sin(n.x * 7.0 + 1.2 + 2.0 * n.y + 0.8 * bumps3(p * 9.0));
            let metal = mix(hex(0x8E3512u), hex(0xF7A873u), sheen * sheen * 0.8 + 0.2 * smoothstep(0.0, 0.8, n.y));
            return Paint(select(hex(0xD9713Bu), metal, cell == 1) * dents, 0.9, select(0.22, 0.0, cell == 1));
        }
        case 2: {
            return plain(mix(hex(0x8E0B1Cu), hex(0xE5263Cu), bumps3(p * 7.0)), 0.95);
        }
        case 3, 12: {
            return plain(hex(0xE0B15Au), 0.85);
        }
        case 4: {
            return plain(wood(vec2f(p.z * 2.0 + p.y, p.x * 0.6), hex(0x8A5528u), hex(0xD9A263u)), 0.35);
        }
        case 5: {
            return Paint(jam_in(jar_of(p).w) * (0.7 + 0.5 * bumps3(p * 40.0)), 0.95, 0.1);
        }
        case 6: {
            let a = step(0.5, fract(p.x * 32.0)) + step(0.5, fract(p.z * 32.0 + p.y * 32.0));
            return plain(mix(hex(0xFBF6EAu), hex(0xD63A3Au), a * 0.5), 0.05);
        }
        case 7: {
            // Paper with a border, and what is in the jar drawn on it.
            let j = jar_of(p);
            let at = vec2f(j.x, j.y + 0.1 * j.z);
            let edge = abs(at.y) / (0.42 * j.z);
            var c = mix(hex(0xF8EED6u), hex(0xC23A34u), step(0.76, edge) * step(edge, 0.88));
            c = mix(c, jam_in(j.w), step(length(at + vec2f(0.0, 0.004)), 0.019));
            c = mix(c, hex(0x4E8A34u), step(length((at - vec2f(0.007, 0.018)) * vec2f(1.0, 2.0)), 0.009));
            return plain(c, 0.05);
        }
        case 8: {
            return plain(mix(hex(0xF4F1E6u), hex(0x3C78A8u), step(0.7, fract(p.y * 13.0))), 0.8);
        }
        case 10: {
            return plain(mix(hex(0x3F6B2Au), hex(0x8FA84Au), bumps3(p * 30.0)), 0.1);
        }
        default: {
            return plain(wood(p.xy * 2.0, hex(0xA06A38u), hex(0xE0B27Au)), 0.3);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    return lamp(p, n, eye, color, gloss, vec3f(-0.6, 1.2, 2.4), hex(0xFFD29Au) * 1.1, 0.8);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    if at.x < 8.0 {
        return vec4f(0.0);
    }
    return vec4f(mix(hex(0x6A4028u), hex(0xFFE6BCu), smoothstep(-0.3, 0.8, way.y)), 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    return seen(cell, Stage(vec3f(0.0, 1.05, 3.3), vec3f(0.0, 0.88, 0.0), 0.44, vec3f(-0.6, 0.8, 0.9), hex(0xFFE2B8u) * 1.5, hex(0xBFD2E6u) * 0.55, hex(0xA87850u) * 0.4, 7.0, 8.0, vec3f(0.0), 0.0), at);
}
