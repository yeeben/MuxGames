// Blade Rush: looking out over the counter of a fruit stall in a night market.

const PLANK = 1.0;
const CLOTH = 2.0;
const PAPER = 3.0;
const ORANGE = 4.0;
const LIME = 5.0;
const PLUM = 6.0;
const CRATE = 7.0;
const BRASS = 8.0;
const MELON = 9.0;
const BULB = 10.0;
const WIRE = 11.0;
const CARD = 12.0;

fn lantern(p: vec3f, r: f32) -> vec2f {
    let ribs = 0.012 * abs(sin(p.y * 26.0 / r * 0.35));
    var hit = vec2f(max(egg(p, vec3f(r, r * 0.86, r)) + ribs, abs(p.y) - r * 0.78) * 0.8, PAPER);
    hit = nearer(hit, vec2f(drum(vec3f(p.x, abs(p.y) - r * 0.78, p.z), r * 0.42, 0.012, 0.004), BRASS));
    hit = nearer(hit, vec2f(limb(p, vec3f(0.0, -r * 0.78, 0.0), vec3f(0.0, -r * 1.5, 0.0), 0.006, 0.03), CLOTH));
    return nearer(hit, vec2f(limb(p, vec3f(0.0, r * 0.78, 0.0), vec3f(0.0, r * 0.78 + 0.8, 0.0), 0.004, 0.004), WIRE));
}

fn tray(p: vec3f, half: vec3f) -> f32 {
    let shell = max(block(p, half, 0.01), -block(p - vec3f(0.0, 0.03, 0.0), half - vec3f(0.02, 0.0, 0.02), 0.0));
    let gap = abs(fract(p.y / 0.075 + 0.5) - 0.5) * 0.075 - 0.008;
    return max(shell, -max(gap, abs(p.x) - half.x + 0.03));
}

fn map(cell: i32, p: vec3f) -> vec2f {
    var hit = vec2f(block(p - vec3f(0.0, 0.2, 1.75), vec3f(3.0, 0.05, 0.5), 0.015), PLANK);
    // Crates tipped towards you.
    for (var i = 0; i < 4; i++) {
        let x = array(-1.02, -0.47, 0.5, 1.04)[i];
        let q = turn_x(p - vec3f(x, 0.34, 1.62), 0.32);
        if length(q) > 0.6 {
            hit.x = min(hit.x, length(q) - 0.42);
            continue;
        }
        hit = nearer(hit, vec2f(tray(q, vec3f(0.25, 0.085, 0.17)), CRATE));
        let r = array(0.05, 0.042, 0.045, 0.05)[i];
        let pile = heap(q - vec3f(0.0, -0.03, 0.0), vec2f(0.22, 0.15), r);
        hit = nearer(hit, vec2f(pile.x * 0.9, array(ORANGE, LIME, PLUM, ORANGE)[i]));
        hit = nearer(hit, vec2f(block(turn_x(q - vec3f(0.0, 0.0, 0.2), -0.1), vec3f(0.09, 0.045, 0.004), 0.003), CARD));
    }
    let m = p - vec3f(0.03, 0.36, 1.66);
    hit = nearer(hit, vec2f(egg(m, vec3f(0.16, 0.125, 0.13)), MELON));
    // Posts, and an awning with a scalloped edge.
    let side = vec3f(abs(p.x) - 1.36, p.y, p.z - 1.5);
    hit = nearer(hit, vec2f(block(side - vec3f(0.0, 1.0, 0.0), vec3f(0.05, 1.4, 0.05), 0.012), PLANK));
    let a = turn_x(p - vec3f(0.0, 1.76, 1.55), -0.25);
    let lobe = 0.085 + 0.055 * abs(cos(p.x * 3.14159 / 0.3));
    let flap = block(a - vec3f(0.0, 0.09 - lobe * 0.5, 0.008 * sin(p.x * 21.0)), vec3f(2.0, lobe * 0.5 + 0.05, 0.008), 0.005);
    hit = nearer(hit, vec2f(flap * 0.6, CLOTH));
    for (var i = 0; i < 4; i++) {
        let at = array(vec3f(-1.1, 1.38, 1.35), vec3f(1.1, 1.36, 1.35), vec3f(-1.55, 1.5, 0.4), vec3f(1.6, 1.52, 0.4))[i];
        hit = nearer(hit, lantern(p - at, array(0.13, 0.13, 0.16, 0.16)[i]));
    }
    // A string of bulbs.
    let sag = 1.62 - 0.12 * cos(p.x * 1.6);
    let w = p - vec3f(0.0, sag, 1.3);
    hit = nearer(hit, vec2f((length(w.yz) - 0.004) * 0.8, WIRE));
    let n = clamp(round(p.x / 0.21), -5.0, 5.0);
    let b = p - vec3f(n * 0.21, 1.585 - 0.12 * cos(n * 0.21 * 1.6), 1.3);
    return nearer(hit, vec2f(egg(b, vec3f(0.018, 0.026, 0.018)), BULB));
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            let along = select(vec2f(p.z, p.x * 0.6), p.xy, abs(n.x) + abs(n.z) > 0.8 && p.y > 0.3);
            let b = planks(vec2f(p.x, p.z), 0.17, 3.0);
            return plain(wood(along * vec2f(1.6, 1.0) + b.x * 3.0, hex(0x3A2010u), hex(0x8E5A30u)) * (1.0 - 0.7 * b.y * step(0.6, n.y)), 0.5);
        }
        case 2: {
            return plain(mix(hex(0xF4E6CCu), hex(0xC7352Bu), step(0.5, fract(p.x / 0.3 + 0.25))), 0.05);
        }
        case 3: {
            let red = step(0.0, p.x);
            let k = 0.75 + 0.35 * max(n.z, 0.0);
            return plain(mix(hex(0xFF9A3Cu), hex(0xF24A32u), red) * k, 2.5);
        }
        case 4: {
            return plain(hex(0xF38A1Bu) * (0.9 + 0.2 * bumps3(p * 220.0)), 0.55);
        }
        case 5: {
            return plain(mix(hex(0x4F9A22u), hex(0x9BC93Au), bumps3(p * 9.0)), 0.6);
        }
        case 6: {
            return plain(mix(hex(0xA3132Au), hex(0xE0442Fu), bumps3(p * 14.0)), 0.75);
        }
        case 7: {
            return plain(wood(p.yx * vec2f(2.0, 1.0), hex(0x7A5230u), hex(0xD2A268u)), 0.1);
        }
        case 8, 11: {
            return plain(hex(0x4A3626u), 0.5);
        }
        case 9: {
            let a = atan2(p.y - 0.36, p.z - 1.66);
            let band = sin(a * 9.0 + 2.2 * bumps2(vec2f(p.x * 26.0, a * 3.0)));
            return plain(mix(hex(0x1D5A22u), hex(0x7DB548u), smoothstep(0.0, 0.4, band)), 0.7);
        }
        case 10: {
            return plain(hex(0xFFE1A0u), 4.0);
        }
        default: {
            let line = step(abs(fract(p.y * 46.0) - 0.5), 0.12) * step(abs(fract(p.x * 1.0) - 0.5), 0.5);
            return plain(mix(hex(0xF6EBD2u), hex(0x3A3330u), line * 0.7), 0.1);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    return lamp(p, n, eye, color, gloss, vec3f(-1.0, 1.25, 1.95), hex(0xFFA04Au) * 3.2, 0.42) + lamp(p, n, eye, color, gloss, vec3f(1.0, 1.25, 1.95), hex(0xFF7A45u) * 3.2, 0.42) + lamp(p, n, eye, color, gloss, vec3f(0.0, 1.3, 1.9), hex(0xFFC27Au) * 1.5, 0.5);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    return vec4f(0.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    return seen(cell, Stage(vec3f(0.0, 1.05, 3.3), vec3f(0.0, 0.98, 0.0), 0.44, vec3f(-0.4, 0.9, 0.9), hex(0xFFD2A0u) * 0.5, hex(0x5A6CB0u) * 0.4, hex(0x3A2A40u) * 0.3, 6.0, 8.0, vec3f(0.0), 0.0), at);
}
