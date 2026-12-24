// Pose Match: a sculpture gallery after hours. The statue shows the pose and
// the camera picture hangs on the wall in a gilded frame.

const WALL = 1.0;
const PANEL = 2.0;
const FLOOR = 3.0;
const GILT = 4.0;
const GLASS = 5.0;
const PLINTH = 6.0;
const BRASS = 7.0;
const ROPE = 8.0;
const VASE = 9.0;
const LAMP = 10.0;
const LEAFY = 11.0;

// The middle of the frame's opening, and half its size.
const HANG = vec3f(-0.7, 1.6, -0.9);
const OPENING = vec2f(1.42, 0.8875);
const STATUE = vec3f(1.56, 0.0, 0.05);

fn posed() -> Kid {
    // Flamingo: arms out, one knee up.
    var k = standing(STATUE + vec3f(0.0, 1.32, 0.0), 0.74, 0);
    k.turn = 0.12;
    k.mouth = 0.02;
    k.hand_l = vec3f(-0.72, 0.5, 0.05);
    k.elbow_l = vec3f(-0.48, 0.45, 0.0);
    k.hand_r = vec3f(0.72, 0.5, 0.05);
    k.elbow_r = vec3f(0.48, 0.45, 0.0);
    k.foot_l = vec3f(-0.07, -0.88, 0.05);
    k.knee_l = vec3f(-0.09, -0.45, 0.03);
    k.foot_r = vec3f(0.14, -0.46, 0.08);
    k.knee_r = vec3f(0.34, -0.2, 0.28);
    return k;
}

fn map(cell: i32, p: vec3f) -> vec2f {
    var hit = vec2f(p.z + 1.0, WALL);
    hit = nearer(hit, vec2f(p.y, FLOOR));
    // Wainscot with raised panels, and a moulding along it.
    hit = nearer(hit, vec2f(max(p.z + 0.96, p.y - 0.46), PANEL));
    let w = vec3f((fract(p.x / 0.72) - 0.5) * 0.72, p.y - 0.24, p.z + 0.945);
    hit = nearer(hit, vec2f(block(w, vec3f(0.29, 0.13, 0.02), 0.012), PANEL));
    hit = nearer(hit, vec2f(limb(p - vec3f(0.0, 0.48, -0.94), vec3f(-5.0, 0.0, 0.0), vec3f(5.0, 0.0, 0.0), 0.035, 0.035), PANEL));
    hit = nearer(hit, vec2f(block(p - vec3f(0.0, 0.05, -0.93), vec3f(5.0, 0.055, 0.04), 0.015), PANEL));
    // The frame: a rounded moulding with leaves carved in it.
    let f = p - HANG;
    let out = abs(f.xy) - OPENING;
    let near = length(max(out, vec2f(0.0))) + min(max(out.x, out.y), 0.0);
    let along = select(f.x, f.y, out.x > out.y);
    if near > -0.03 && near < 0.35 && abs(f.z) < 0.35 {
        var rail = length(vec2f(near - 0.1, f.z + 0.04)) - 0.095;
        rail = join(rail, length(vec2f(near - 0.015, f.z - 0.0)) - 0.022 - 0.008 * abs(sin(along * 34.0)), 0.01);
        rail = join(rail, length(vec2f(near - 0.19, f.z + 0.0)) - 0.03 - 0.012 * abs(sin(along * 17.0)), 0.012);
        rail -= 0.018 * pow(abs(sin(along * 12.0)), 0.6) * smoothstep(0.07, 0.0, abs(near - 0.1));
        // Scrolls at the corners.
        let c = vec3f(abs(f.xy) - OPENING - 0.1, f.z - 0.03);
        rail = join(rail, ball(c, 0.085), 0.03);
        rail = join(rail, ring(turn_x(c - vec3f(-0.12, 0.05, 0.0), 1.5708), 0.055, 0.024), 0.015);
        rail = join(rail, ring(turn_x(c - vec3f(0.05, -0.12, 0.0), 1.5708), 0.055, 0.024), 0.015);
        hit = nearer(hit, vec2f(rail * 0.7, GILT));
    } else if near >= 0.0 {
        hit.x = min(hit.x, max(near - 0.25, abs(f.z) - 0.25) + 0.06);
    }
    if near < 0.02 {
        hit = nearer(hit, vec2f(f.z + 0.03, GLASS));
    }
    // The statue, and what it stands on.
    let s = p - STATUE;
    hit = nearer(hit, vec2f(kid(p, posed()).x, PLINTH));
    hit = nearer(hit, vec2f(drum(s - vec3f(0.0, 0.58, 0.0), 0.36, 0.035, 0.015), PLINTH));
    hit = nearer(hit, vec2f(block(s - vec3f(0.0, 0.31, 0.0), vec3f(0.37, 0.25, 0.37), 0.015), PLINTH));
    hit = nearer(hit, vec2f(block(s - vec3f(0.0, 0.04, 0.0), vec3f(0.45, 0.05, 0.45), 0.02), PLINTH));
    hit = nearer(hit, vec2f(block(s - vec3f(0.0, 0.42, 0.375), vec3f(0.3, 0.085, 0.01), 0.008), BRASS));
    // A wreath, slipped over one ear.
    let k = posed();
    let head = turn_y(p - (k.at + vec3f(0.0, 0.92, 0.0) * k.size), k.turn) - vec3f(0.0, 0.115, 0.0);
    let tip = turn_z(turn_x(head, -0.25), 0.16);
    let a = atan2(tip.z, tip.x);
    hit = nearer(hit, vec2f((length(vec2f(length(tip.xz) - 0.215, tip.y)) - 0.012 - 0.03 * abs(sin(a * 11.0))) * 0.6, BRASS));
    // A velvet rope on brass posts.
    for (var i = 0; i < 4; i++) {
        let q = p - vec3f(-2.35 + 1.02 * f32(i), 0.0, 1.12);
        var post = min(limb(q, vec3f(0.0), vec3f(0.0, 0.52, 0.0), 0.02, 0.02), drum(q, 0.12, 0.018, 0.01));
        post = min(post, ball(q - vec3f(0.0, 0.56, 0.0), 0.045));
        hit = nearer(hit, vec2f(post, BRASS));
        if i < 3 {
            let x = clamp(q.x, 0.0, 1.02);
            let y = 0.47 - 0.17 * (1.0 - pow(abs(x / 1.02 * 2.0 - 1.0), 2.0));
            hit = nearer(hit, vec2f((length(q - vec3f(x, y, 0.0)) - 0.032) * 0.8, ROPE));
        }
    }
    return hit;
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            // Damask: a pattern in the same green, only shinier.
            let u = vec2f(p.x * 2.6, p.y * 2.0);
            let q = vec2f(abs(fract(u.x + 0.5 * floor(u.y)) - 0.5), fract(u.y) - 0.5);
            let leaf = min(abs(length(q - vec2f(0.0, 0.05)) - 0.2) - 0.035, length(vec2f(q.x * 1.8, q.y + 0.18)) - 0.11);
            let k = smoothstep(0.012, -0.012, min(leaf, abs(q.x - 0.32 - 0.1 * sin(q.y * 6.28)) - 0.02));
            return plain(mix(hex(0x0F3B36u), hex(0x1E5A4Eu), k) * (0.9 + 0.15 * bumps2(p.xy * 90.0)), 0.12 + 0.3 * k);
        }
        case 2: {
            return plain(hex(0xEDE3CEu), 0.35);
        }
        case 3: {
            // Herringbone, polished.
            let u = p.xz * 3.4;
            let col = floor(u.x);
            let q = vec2f(u.x, u.y + select(u.x, -u.x, i32(abs(col)) % 2 == 0));
            let id = floor(q.y * 2.0);
            let gap = max(smoothstep(0.46, 0.5, abs(fract(q.y * 2.0) - 0.5)), smoothstep(0.48, 0.5, abs(fract(u.x) - 0.5)));
            let c = wood(vec2f(q.y * 3.0 + id, u.x * 0.4 + id * 7.0), hex(0x5A3216u), hex(0xA8683Au)) * (0.75 + 0.45 * hash2(vec2f(id, col)));
            return Paint(c * (1.0 - 0.6 * gap), 0.75, 0.16);
        }
        case 4: {
            return Paint(mix(hex(0xB07A1Eu), hex(0xF2C658u), bumps3(p * 14.0)), 0.9, 0.12);
        }
        case 6: {
            // Marble: thin grey veins that wander.
            let w = cloud3(p * 2.2) * 3.0;
            let vein = pow(1.0 - abs(sin((p.x * 1.4 + p.y * 2.1 + p.z) * 3.0 + w * 2.6)), 6.0);
            return plain(mix(hex(0xF4F1EBu), hex(0x9AA3ACu), vein * 0.6), 0.55);
        }
        case 7: {
            return Paint(hex(0xD9A441u), 0.95, 0.2);
        }
        case 8: {
            return plain(hex(0xA3162Eu) * (0.7 + 0.5 * bumps3(p * 60.0)), 0.1);
        }
        default: {
            return plain(vec3f(0.5), 0.2);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    // One on the statue, and one along the top of the frame.
    let a = lamp(p, n, eye, color, gloss, STATUE + vec3f(-0.9, 2.6, 1.6), hex(0xFFE2B0u) * 3.4, 1.1);
    let b = lamp(p, n, eye, color, gloss, HANG + vec3f(clamp(p.x - HANG.x, -0.6, 0.6), OPENING.y + 0.24, 0.35), hex(0xFFD08Au) * 1.9, 0.42);
    let c = lamp(p, n, eye, color, gloss, vec3f(-3.0, 1.2, 1.8), hex(0x6FA8FFu) * 0.5, 1.3);
    return a + b + c;
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    return vec4f(hex(0x1A1410u), 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    let s = Stage(vec3f(0.0, 1.35, 4.4), vec3f(0.0, 1.32, 0.0), 0.31, vec3f(0.5, 1.2, 0.9), hex(0xFFE6C4u) * 0.35, hex(0x9FB4D8u) * 0.28, hex(0x8A6A4Au) * 0.25, 5.0, 12.0, vec3f(0.0), 0.0);
    let hit = march(cell, s.eye, look_along(s, at), s.far);
    if hit.y == GLASS {
        // A little of the room on the glass, and the camera picture through it.
        let shine = 0.1 * smoothstep(0.05, 0.0, abs(at.x + at.y * 0.35 + 0.95) - 0.12);
        return vec4f(vec3f(1.0), shine);
    }
    return seen(cell, s, at);
}
