// The farm that Hurdles is run on, as solid shapes: the view past the end of
// the track, the runners' animal suits, the gates they jump, and what stands
// beside the track. The cells are listed in `farm.rs`.

const VIEW = 0;
const COW = 1;
const PIG = 2;
const SHEEP = 3;
const HEN = 4;
const BODIES = 5;
const GATE = 9;
const FALLEN = 10;
const BALE = 11;
const SUNFLOWER = 12;
const CALF = 13;
const CHICK = 14;
const TREE = 15;
const SCARECROW = 16;
const PUMPKIN = 17;
const TUFT = 18;

// What things are made of.
const FUR = 1.0;
const DARK = 2.0;
const PINK = 3.0;
const WHITE = 4.0;
const EYE = 5.0;
const HORN = 6.0;
const WOOD = 7.0;
const PAINT = 8.0;
const CLOTH = 9.0;
const STRAW = 10.0;
const GREEN = 11.0;
const PETAL = 12.0;
const BRASS = 13.0;
const RED = 14.0;
const BEAK = 15.0;
const STRAP = 16.0;
const SOIL = 17.0;
const ROOF = 18.0;

// ---- The suits ----

// A bulging eye with a pupil that looks where `look` says.
fn googly(p: vec3f, at: vec3f, r: f32, look: vec2f) -> vec2f {
    let white = ball(p - at, r);
    let pupil = ball(p - at - vec3f(look * r * 0.45, r * 0.62), r * 0.5);
    return nearer(vec2f(white, WHITE), vec2f(pupil, EYE));
}

// A hood with a round hole for the player's face, 0.5 in radius. `farm.rs`
// draws the face in the same place.
fn hood_shell(p: vec3f) -> vec2f {
    let head = egg(p - vec3f(0.0, 0.02, -0.12), vec3f(0.74, 0.76, 0.6));
    let hole = length(p.xy - vec2f(0.0, -0.1)) - 0.5;
    let shell = carve(head, hole, 0.05);
    // A padded edge to the hole, in the player's colour.
    let front = -0.12 + 0.6 * sqrt(max(1.0 - p.x * p.x / 0.5476 - (p.y - 0.02) * (p.y - 0.02) / 0.5776, 0.0));
    let q = vec2f(length(p.xy - vec2f(0.0, -0.1)) - 0.525, p.z - front);
    return nearer(vec2f(shell, FUR), vec2f((length(q) - 0.07) * 0.7, CLOTH));
}

fn hood(cell: i32, p: vec3f) -> vec2f {
    let side = vec3f(abs(p.x), p.y, p.z);
    var hit = hood_shell(p);
    if cell == COW {
        let ear = turn_z(side - vec3f(0.8, 0.36, -0.1), -0.25);
        hit = nearer(hit, vec2f(egg(ear, vec3f(0.2, 0.11, 0.07)), FUR));
        hit = nearer(hit, vec2f(egg(ear - vec3f(0.02, -0.01, 0.055), vec3f(0.13, 0.06, 0.03)), PINK));
        let horn = join(limb(side, vec3f(0.4, 0.6, -0.1), vec3f(0.54, 0.74, -0.1), 0.085, 0.07), limb(side, vec3f(0.54, 0.74, -0.1), vec3f(0.52, 0.93, -0.08), 0.07, 0.015), 0.05);
        hit = nearer(hit, vec2f(horn, HORN));
        hit = nearer(hit, googly(p, vec3f(0.19, 0.64, 0.26), 0.135, vec2f(-0.4, -0.3)));
        hit = nearer(hit, googly(p, vec3f(-0.19, 0.64, 0.26), 0.135, vec2f(0.5, -0.1)));
    } else if cell == PIG {
        let q = turn_z(side - vec3f(0.48, 0.64, 0.0), 0.55);
        hit = nearer(hit, vec2f(egg(q - vec3f(0.0, 0.08, 0.0), vec3f(0.17, 0.24, 0.06)), FUR));
        hit = nearer(hit, vec2f(egg(q - vec3f(0.0, 0.06, 0.05), vec3f(0.1, 0.16, 0.03)), PINK));
        // The snout, over the forehead.
        let snout = turn_x(p - vec3f(0.0, 0.53, 0.42), 1.15);
        let holes = limb(vec3f(abs(snout.x), snout.y, snout.z), vec3f(0.065, 0.05, 0.0), vec3f(0.065, 0.3, 0.0), 0.034, 0.034);
        hit = nearer(hit, vec2f(carve(drum(snout, 0.17, 0.1, 0.05), holes, 0.02), PINK));
        hit = nearer(hit, googly(p, vec3f(0.28, 0.66, 0.24), 0.11, vec2f(0.2, 0.4)));
        hit = nearer(hit, googly(p, vec3f(-0.28, 0.66, 0.24), 0.11, vec2f(0.4, -0.3)));
    } else if cell == SHEEP {
        // Wool in round curls.
        if hit.x < 0.25 {
            var curls = 9.0;
            for (var i = 0; i < 34; i++) {
                let k = (f32(i) + 0.5) / 34.0;
                let a = f32(i) * 2.39996;
                let up = 1.0 - 1.5 * k;
                let r = sqrt(max(1.0 - up * up, 0.0));
                let at = vec3f(0.0, 0.02, -0.12) + vec3f(cos(a) * r, sin(a) * r, up) * vec3f(0.72, 0.74, 0.58);
                if length(at.xy - vec2f(0.0, -0.1)) < 0.62 {
                    continue;
                }
                curls = join(curls, ball(p - at, 0.155), 0.05);
            }
            hit = nearer(hit, vec2f(curls, FUR));
        }
        hit = nearer(hit, vec2f(egg(turn_z(side - vec3f(0.82, 0.12, 0.1), 0.5), vec3f(0.17, 0.09, 0.07)), DARK));
        hit = nearer(hit, googly(p, vec3f(0.17, 0.62, 0.4), 0.12, vec2f(-0.6, 0.0)));
        hit = nearer(hit, googly(p, vec3f(-0.17, 0.62, 0.4), 0.12, vec2f(0.6, 0.0)));
    } else {
        var comb = 9.0;
        for (var i = 0; i < 3; i++) {
            let k = f32(i) - 1.0;
            comb = join(comb, egg(p - vec3f(0.16 * k, 0.8 - 0.05 * abs(k), -0.1), vec3f(0.11, 0.17 - 0.03 * abs(k), 0.07)), 0.06);
        }
        hit = nearer(hit, vec2f(comb, RED));
        let beak = turn_x(p - vec3f(0.0, 0.5, 0.48), 1.2);
        hit = nearer(hit, vec2f(cone(beak, 0.13, 0.015, 0.14, 0.02) * 0.8, BEAK));
        hit = nearer(hit, googly(p, vec3f(0.23, 0.62, 0.3), 0.125, vec2f(0.5, 0.3)));
        hit = nearer(hit, googly(p, vec3f(-0.23, 0.62, 0.3), 0.125, vec2f(-0.4, 0.1)));
    }
    return hit;
}

// The back of a suit from the shoulders down to the seat of its dungarees.
fn back(which: i32, p: vec3f) -> vec2f {
    let chest = egg(p - vec3f(0.0, 0.3, 0.0), vec3f(0.6, 0.56, 0.42));
    let seat = egg(p - vec3f(0.0, -0.36, 0.0), vec3f(0.66, 0.52, 0.48));
    let body = join(chest, seat, 0.4);
    var hit = vec2f(body, FUR);
    // Dungarees: the seat, and two straps that cross on the back.
    let trousers = max(body - 0.03, p.y + 0.12 - 0.12 * exp(-p.x * p.x * 9.0));
    hit = nearer(hit, vec2f(trousers, CLOTH));
    let cross = min(abs(p.x - (p.y - 0.18) * 0.62), abs(p.x + (p.y - 0.18) * 0.62));
    hit = nearer(hit, vec2f(max(body - 0.04, max(cross * 0.85 - 0.06, -p.y - 0.1)) * 0.8, STRAP));
    let side = vec3f(abs(p.x), p.y, p.z);
    // Pockets, and the buttons that hold the straps.
    hit = nearer(hit, vec2f(max(body - 0.05, block(side - vec3f(0.27, -0.42, 0.3), vec3f(0.14, 0.13, 0.4), 0.03)), STRAP));
    hit = nearer(hit, vec2f(ball(side - vec3f(0.19, -0.13, 0.43), 0.045), BRASS));
    if which == 0 {
        let sway = join(limb(p, vec3f(0.0, -0.3, 0.45), vec3f(0.3, -0.45, 0.62), 0.05, 0.04), limb(p, vec3f(0.3, -0.45, 0.62), vec3f(0.38, -0.7, 0.6), 0.04, 0.035), 0.04);
        hit = nearer(hit, vec2f(sway, FUR));
        hit = nearer(hit, vec2f(egg(p - vec3f(0.39, -0.78, 0.6), vec3f(0.09, 0.14, 0.09)), DARK));
    } else if which == 1 {
        // A curl that comes out towards you.
        var curl = 9.0;
        for (var i = 0; i < 9; i++) {
            let a = f32(i) * 0.95;
            let b = a + 0.95;
            let z = 0.42 + 0.03 * f32(i);
            curl = min(curl, limb(p, vec3f(0.12 * cos(a), -0.32 + 0.12 * sin(a), z), vec3f(0.12 * cos(b), -0.32 + 0.12 * sin(b), z + 0.03), 0.042, 0.042));
        }
        hit = nearer(hit, vec2f(curl, PINK));
    } else if which == 2 {
        var wool = 9.0;
        for (var i = 0; i < 7; i++) {
            let a = f32(i) * 1.0472;
            let far = select(0.1, 0.0, i == 6);
            wool = join(wool, ball(p - vec3f(cos(a) * far, -0.3 + sin(a) * far, 0.52 + 0.03 * f32(i % 2)), 0.1), 0.04);
        }
        hit = nearer(hit, vec2f(wool, FUR));
    } else {
        for (var i = 0; i < 5; i++) {
            let q = turn_z(p - vec3f(0.0, -0.28, 0.42), (f32(i) - 2.0) * 0.42);
            hit = nearer(hit, vec2f(egg(q - vec3f(0.0, 0.2, 0.06), vec3f(0.09, 0.25, 0.05)), FUR));
        }
    }
    return hit;
}

// ---- What is jumped ----

// A barn gate: red boards between white posts, with a white cross and a
// thick white rail along the top. x runs to 2.16 each way here.
fn gate(p: vec3f) -> vec2f {
    let side = vec3f(abs(p.x), p.y, p.z);
    var hit = vec2f(block(side - vec3f(1.93, 0.0, 0.0), vec3f(0.13, 0.95, 0.12), 0.03), PAINT);
    hit = nearer(hit, vec2f(block(side - vec3f(1.9, -0.93, 0.05), vec3f(0.23, 0.05, 0.22), 0.03), WOOD));
    // The top rail, with rounded edges, stands out in front.
    hit = nearer(hit, vec2f(block(p - vec3f(0.0, 0.8, 0.1), vec3f(2.12, 0.155, 0.1), 0.05), PAINT));
    // Boards, each a little out of line with the next.
    let row = clamp(floor((p.y + 0.62) / 0.33 + 0.5), 0.0, 3.0);
    let off = 0.03 * (hash1(row + 3.0) - 0.5);
    hit = nearer(hit, vec2f(block(turn_z(p - vec3f(0.0, -0.62 + row * 0.33, off), 0.012 * (hash1(row) - 0.5)), vec3f(1.84, 0.135, 0.045), 0.02), RED));
    let a = turn_z(p - vec3f(0.0, -0.12, 0.09), 0.345);
    let b = turn_z(p - vec3f(0.0, -0.12, 0.09), -0.345);
    hit = nearer(hit, vec2f(block(a, vec3f(1.88, 0.085, 0.04), 0.02), PAINT));
    hit = nearer(hit, vec2f(block(b, vec3f(1.88, 0.085, 0.035), 0.02), PAINT));
    // A horseshoe where the cross meets.
    let q = p - vec3f(0.0, -0.1, 0.17);
    let bend = abs(length(q.xy * vec2f(1.05, 0.9)) - 0.2);
    return nearer(hit, vec2f(max(length(vec2f(bend, q.z)) - 0.055, q.y - 0.15) * 0.85, BRASS));
}

// The same gate in pieces on the ground, seen from above.
fn fallen(p: vec3f) -> vec2f {
    let q = turn_x(p - vec3f(0.0, -0.1, 0.0), 0.62);
    var hit = vec2f(9.0, 0.0);
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let at = vec3f(0.35 * (hash1(k + 1.0) - 0.5), 0.1 + 0.05 * k, 0.75 - 0.5 * k);
        var b = turn_y(q - at, 0.3 * (hash1(k + 5.0) - 0.5));
        b = turn_z(b, 0.1 * (hash1(k + 9.0) - 0.5));
        hit = nearer(hit, vec2f(block(b, vec3f(1.75 - 0.2 * hash1(k), 0.05, 0.16), 0.02), RED));
    }
    hit = nearer(hit, vec2f(block(turn_y(q - vec3f(0.1, 0.36, 0.1), 0.38), vec3f(1.95, 0.08, 0.13), 0.03), PAINT));
    return nearer(hit, vec2f(block(turn_y(q - vec3f(-0.2, 0.3, 0.0), -0.5), vec3f(1.6, 0.05, 0.09), 0.02), PAINT));
}

// ---- What stands beside the track ----

// A round bale, lying on its side with an end towards you.
fn bale(p: vec3f) -> vec2f {
    let q = turn_y(turn_x(p, 0.12), 0.55);
    let rough = 0.035 * bumps3(q * vec3f(26.0, 26.0, 5.0));
    return vec2f((drum(q.xzy, 0.78, 0.5, 0.1) + rough) * 0.8, STRAW);
}

fn sunflower(p: vec3f) -> vec2f {
    var hit = vec2f(limb(p, vec3f(0.05, -2.3, 0.0), vec3f(-0.03, -0.3, 0.0), 0.07, 0.05), GREEN);
    hit = nearer(hit, vec2f(limb(p, vec3f(-0.03, -0.3, 0.0), vec3f(0.06, 1.1, -0.02), 0.05, 0.045), GREEN));
    let l = turn_z(p - vec3f(0.38, -0.65, 0.05), 0.5);
    hit = nearer(hit, vec2f(egg(l + vec3f(0.0, 0.5 * l.x * l.x, 0.0), vec3f(0.42, 0.07, 0.22)) * 0.6, GREEN));
    let m = turn_z(p - vec3f(-0.4, -0.05, 0.05), -0.5);
    hit = nearer(hit, vec2f(egg(m + vec3f(0.0, 0.5 * m.x * m.x, 0.0), vec3f(0.42, 0.07, 0.22)) * 0.6, GREEN));
    let f = turn_x(turn_y(p - vec3f(0.06, 1.35, 0.12), 0.25), 0.15);
    let n = 17.0;
    let near = round(atan2(f.y, f.x) / 6.2831853 * n) / n * 6.2831853;
    let petal = turn_z(f, near);
    hit = nearer(hit, vec2f(egg(petal - vec3f(0.54, 0.0, 0.1 * petal.x), vec3f(0.34, 0.11, 0.035)) * 0.6, PETAL));
    let behind = turn_z(f, near + 0.18);
    hit = nearer(hit, vec2f(egg(behind - vec3f(0.5, 0.0, -0.05), vec3f(0.34, 0.1, 0.03)) * 0.6, PETAL));
    return nearer(hit, vec2f(egg(f - vec3f(0.0, 0.0, 0.03), vec3f(0.36, 0.36, 0.13)) + 0.012 * bumps2(f.xy * 40.0), SOIL));
}

// A calf side on, with its head turned to stare at you.
fn calf(p: vec3f) -> vec2f {
    let q = turn_y(p, -0.35);
    let body = join(egg(q - vec3f(0.12, 0.05, 0.0), vec3f(0.62, 0.36, 0.32)), egg(q - vec3f(-0.3, 0.12, 0.0), vec3f(0.36, 0.33, 0.28)), 0.2);
    var hit = vec2f(body, FUR);
    for (var i = 0; i < 4; i++) {
        let x = select(-0.38, 0.48, i < 2);
        let z = select(-0.16, 0.16, i % 2 == 0);
        hit = nearer(hit, vec2f(limb(q, vec3f(x, -0.1, z), vec3f(x + 0.02, -0.78, z), 0.12, 0.075), FUR));
        hit = nearer(hit, vec2f(drum(q - vec3f(x + 0.02, -0.82, z), 0.09, 0.06, 0.02), DARK));
    }
    hit = nearer(hit, vec2f(ball(q - vec3f(0.3, -0.3, 0.05), 0.15), PINK));
    let h = p - vec3f(-0.6, 0.42, 0.34);
    hit = nearer(hit, vec2f(join(egg(h, vec3f(0.24, 0.27, 0.24)), limb(p, vec3f(-0.58, 0.35, 0.2), vec3f(-0.32, 0.15, 0.1), 0.2, 0.24), 0.12), FUR));
    let s = vec3f(abs(h.x), h.y, h.z);
    hit = nearer(hit, vec2f(egg(h - vec3f(0.0, -0.18, 0.14), vec3f(0.23, 0.15, 0.16)), PINK));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.08, -0.15, 0.29), 0.028), EYE));
    hit = nearer(hit, vec2f(egg(turn_z(s - vec3f(0.3, 0.12, -0.04), -0.2), vec3f(0.14, 0.075, 0.05)), FUR));
    hit = nearer(hit, vec2f(limb(s, vec3f(0.13, 0.22, 0.0), vec3f(0.2, 0.4, 0.0), 0.05, 0.02), HORN));
    hit = nearer(hit, googly(h, vec3f(0.1, 0.08, 0.19), 0.09, vec2f(0.5, 0.1)));
    hit = nearer(hit, googly(h, vec3f(-0.1, 0.08, 0.19), 0.09, vec2f(-0.3, -0.5)));
    // Grass in its mouth.
    hit = nearer(hit, vec2f(limb(h, vec3f(0.1, -0.25, 0.26), vec3f(0.36, -0.33, 0.3), 0.022, 0.01), GREEN));
    let tail = join(limb(q, vec3f(0.7, 0.2, 0.0), vec3f(0.82, -0.1, 0.0), 0.035, 0.03), limb(q, vec3f(0.82, -0.1, 0.0), vec3f(0.8, -0.4, 0.0), 0.03, 0.06), 0.03);
    return nearer(hit, vec2f(tail, FUR));
}

fn chick(p: vec3f) -> vec2f {
    let q = turn_y(p, 0.5);
    let body = join(egg(q - vec3f(0.05, -0.15, 0.0), vec3f(0.5, 0.42, 0.38)), egg(q - vec3f(-0.34, 0.32, 0.0), vec3f(0.24, 0.32, 0.23)), 0.3);
    let tail = egg(turn_z(q - vec3f(0.52, 0.18, 0.0), 0.9), vec3f(0.32, 0.12, 0.14));
    var hit = vec2f(join(body, tail, 0.12), FUR);
    hit = nearer(hit, vec2f(egg(turn_z(q - vec3f(0.12, -0.12, 0.34), -0.25), vec3f(0.3, 0.2, 0.09)), HORN));
    var comb = 9.0;
    for (var i = 0; i < 3; i++) {
        comb = join(comb, ball(q - vec3f(-0.46 + 0.12 * f32(i), 0.66 - 0.02 * f32(i), 0.0), 0.085), 0.05);
    }
    hit = nearer(hit, vec2f(comb, RED));
    hit = nearer(hit, vec2f(egg(q - vec3f(-0.52, 0.12, 0.0), vec3f(0.06, 0.12, 0.06)), RED));
    hit = nearer(hit, vec2f(cone(turn_z(q - vec3f(-0.63, 0.34, 0.0), 1.5708), 0.075, 0.005, 0.1, 0.01) * 0.8, BEAK));
    hit = nearer(hit, googly(turn_y(q - vec3f(-0.42, 0.42, 0.17), -0.35), vec3f(0.0), 0.1, vec2f(-0.4, 0.2)));
    for (var i = 0; i < 2; i++) {
        let z = 0.14 - 0.28 * f32(i);
        hit = nearer(hit, vec2f(limb(q, vec3f(0.05, -0.5, z), vec3f(0.03, -0.86, z), 0.035, 0.03), BEAK));
        hit = nearer(hit, vec2f(limb(q, vec3f(0.03, -0.88, z), vec3f(-0.16, -0.9, z), 0.032, 0.025), BEAK));
    }
    return hit;
}

fn tree(p: vec3f) -> vec2f {
    var hit = vec2f(limb(p, vec3f(0.05, -1.45, 0.0), vec3f(0.0, -0.1, 0.0), 0.17, 0.1) + 0.02 * bumps3(p * vec3f(12.0, 3.0, 12.0)), WOOD);
    var leaves = 9.0;
    for (var i = 0; i < 11; i++) {
        let k = f32(i);
        let a = k * 2.4;
        let y = 0.05 + 0.75 * hash1(k + 2.0);
        let r = 0.5 * (1.0 - 0.55 * abs(y - 0.35));
        leaves = join(leaves, ball(p - vec3f(cos(a) * r, y, sin(a) * r * 0.8), 0.33 + 0.1 * hash1(k)), 0.12);
    }
    if leaves < 0.15 {
        leaves += 0.11 * (bumps3(p * 11.0) - 0.5) + 0.06 * (bumps3(p * 25.0) - 0.5);
    }
    hit = nearer(hit, vec2f(leaves * 0.65, GREEN));
    for (var i = 0; i < 9; i++) {
        let k = f32(i);
        let at = vec2f(0.72 * (hash1(k + 20.0) * 2.0 - 1.0), -0.05 + 0.75 * hash1(k + 30.0));
        let z = 0.62 * sqrt(max(1.0 - at.x * at.x - (at.y - 0.35) * (at.y - 0.35), 0.05));
        hit = nearer(hit, vec2f(ball(p - vec3f(at, z + 0.12), 0.065), RED));
    }
    return hit;
}

fn scarecrow(p: vec3f) -> vec2f {
    let lean = turn_z(p, 0.05);
    let q = vec3f(abs(lean.x), lean.y, lean.z);
    var hit = vec2f(limb(lean, vec3f(0.0, -1.5, -0.05), vec3f(0.0, 0.5, -0.05), 0.05, 0.05), WOOD);
    // A shirt on arms held out, with straw at the cuffs.
    let sleeve = limb(q, vec3f(0.12, 0.22, 0.0), vec3f(0.68, 0.16 + 0.03 * sin(p.x * 9.0), 0.0), 0.14, 0.12);
    let shirt = join(egg(lean - vec3f(0.0, -0.08, 0.0), vec3f(0.3, 0.44, 0.2)), sleeve, 0.12);
    hit = nearer(hit, vec2f(shirt + 0.015 * sin(p.y * 24.0) * bumps3(p * 5.0), CLOTH));
    for (var i = 0; i < 6; i++) {
        let k = f32(i);
        let end = vec3f(0.9 + 0.06 * hash1(k), 0.16 + 0.24 * (hash1(k + 3.0) - 0.5), 0.14 * (hash1(k + 7.0) - 0.5));
        hit = nearer(hit, vec2f(limb(q, vec3f(0.7, 0.16, 0.0), end, 0.03, 0.008), STRAW));
        let foot = vec3f(0.26 * (hash1(k + 11.0) - 0.5), -0.76 - 0.1 * hash1(k + 13.0), 0.1);
        hit = nearer(hit, vec2f(limb(lean, vec3f(foot.x * 0.6, -0.45, 0.08), foot, 0.035, 0.01), STRAW));
    }
    let h = lean - vec3f(0.0, 0.62, 0.02);
    hit = nearer(hit, vec2f(egg(h, vec3f(0.24, 0.27, 0.23)), HORN));
    hit = nearer(hit, vec2f(ball(vec3f(abs(h.x) - 0.09, h.y - 0.04, h.z - 0.2), 0.045), EYE));
    let smile = vec3f(h.x, h.y + 0.02 - 1.8 * h.x * h.x, h.z - 0.21 + 0.6 * h.x * h.x);
    hit = nearer(hit, vec2f(limb(smile, vec3f(-0.12, -0.1, 0.0), vec3f(0.12, -0.1, 0.0), 0.014, 0.014) * 0.7, EYE));
    hit = nearer(hit, vec2f(cone(turn_x(h - vec3f(0.0, -0.02, 0.28), 1.5), 0.04, 0.004, 0.09, 0.004) * 0.8, BEAK));
    let brim = turn_z(h - vec3f(0.0, 0.2, 0.0), 0.12);
    let hat = join(drum(brim, 0.42, 0.018, 0.015), cone(brim - vec3f(0.0, 0.16, 0.0), 0.23, 0.15, 0.17, 0.05), 0.05);
    return nearer(hit, vec2f(hat, STRAW));
}

fn pumpkin(p: vec3f) -> vec2f {
    let a = atan2(p.x, p.z);
    let r = length(p.xz);
    let ribs = 0.05 * abs(sin(a * 5.0)) * smoothstep(0.0, 0.5, r);
    let d = (length(vec2f(max(r - 0.26, 0.0), (p.y + 0.12) * 1.08)) - 0.6 - ribs + 0.12 * exp(-r * 6.0) * step(0.0, p.y)) * 0.8;
    let stem = join(limb(p, vec3f(0.0, 0.35, 0.0), vec3f(0.03, 0.66, 0.02), 0.09, 0.06), limb(p, vec3f(0.03, 0.66, 0.02), vec3f(0.18, 0.78, 0.06), 0.06, 0.07), 0.05);
    return nearer(vec2f(d, PETAL), vec2f(stem, GREEN));
}

fn tuft(p: vec3f) -> vec2f {
    var d = 9.0;
    for (var i = 0; i < 18; i++) {
        let k = f32(i);
        let x = (hash1(k) - 0.5) * 1.3;
        let lean = x * 0.4 + 0.4 * (hash1(k + 4.0) - 0.5);
        let tall = 0.7 + 1.1 * hash1(k + 8.0);
        let z = 0.5 * (hash1(k + 12.0) - 0.5);
        let mid = vec3f(x + lean * 0.35, -1.0 + tall * 0.6, z);
        d = min(d, limb(p, vec3f(x * 0.7, -1.05, z), mid, 0.06, 0.05));
        d = min(d, limb(p, mid, vec3f(x + lean, -1.0 + tall, z), 0.05, 0.008));
    }
    return vec2f(d * 0.9, GREEN);
}

// ---- The view: hills, a barn and its trees, under an evening sky ----

const SUN = vec3f(-0.72, 0.42, 0.55);
const HOME = vec2f(24.0, -50.0);

fn hills(p: vec2f) -> f32 {
    let far = smoothstep(16.0, 90.0, -p.y);
    var h = far * (9.0 * bumps2(p * 0.028 + 3.7) + 4.0 * bumps2(p * 0.07 + 9.1));
    h += smoothstep(80.0, 150.0, -p.y) * 11.0 * bumps2(p * 0.012 + 1.3);
    return h - 0.6;
}

fn barn(p: vec3f) -> vec2f {
    let q = vec3f(abs(p.x), p.y, p.z);
    // Walls under a roof that bends half way down, as barn roofs do.
    let low = dot(q.xy - vec2f(3.6, 4.2), normalize(vec2f(2.3, 1.0)));
    let high = dot(q.xy - vec2f(2.45, 6.4), normalize(vec2f(1.0, 1.9)));
    let slope = max(low, high);
    let walls = max(max(max(q.x - 3.5, slope + 0.15), abs(p.z) - 5.0), -p.y - 2.0);
    var hit = vec2f(walls, RED);
    hit = nearer(hit, vec2f(max(max(slope - 0.12, -slope - 0.2), max(abs(p.z) - 5.4, 4.0 - p.y)), ROOF));
    // White edges, a door with a cross on it and a loft window.
    let front = p.z - 5.05;
    let post = max(abs(q.x - 3.4) - 0.16, max(abs(front) - 0.08, max(p.y - 4.3, -p.y)));
    let rim = max(abs(slope + 0.1) - 0.17, max(abs(front) - 0.09, 4.1 - p.y));
    var trim = min(post, rim);
    let door = vec2f(q.x, abs(p.y - 1.6));
    let frame = max(max(door.x - 1.75, door.y - 1.7), -max(door.x - 1.55, door.y - 1.5));
    let cross = max(abs(door.x * 1.5 - door.y * 1.55) * 0.5 - 0.09, max(door.x - 1.6, door.y - 1.55));
    trim = min(trim, max(min(frame, cross), abs(front) - 0.1));
    let loft = max(max(q.x - 0.75, abs(p.y - 5.1) - 0.7), abs(front) - 0.09);
    trim = min(trim, max(loft, -max(q.x - 0.6, abs(p.y - 5.1) - 0.55)));
    hit = nearer(hit, vec2f(trim * 0.8, PAINT));
    return nearer(hit, vec2f(max(loft + 0.15, abs(front) - 0.07), DARK));
}

fn land(p: vec3f) -> vec2f {
    let above = p.y - hills(p.xz);
    var hit = vec2f(above * 0.55, SOIL);
    // Nothing on the hills is taller than this but the barn, which is near.
    if above > 14.0 || (above > 7.0 && p.z < -75.0) {
        return vec2f(max(above * 0.55, above - 9.0) * 0.8, SOIL);
    }
    let b = turn_y(p - vec3f(HOME.x, hills(HOME) + 0.3, HOME.y), 0.5);
    if length(b) < 16.0 {
        hit = nearer(hit, barn(b));
        let s = b - vec3f(7.4, 0.0, -1.0);
        hit = nearer(hit, vec2f(max(max(length(s.xz) - 1.7, s.y - 8.0), -s.y - 2.0), HORN));
        hit = nearer(hit, vec2f(egg(s - vec3f(0.0, 8.0, 0.0), vec3f(1.85, 1.5, 1.85)), ROOF));
    } else {
        hit.x = min(hit.x, length(b) - 14.0);
    }
    // Trees scattered over the hills, one to a square or none.
    let size = 11.0;
    if p.z < -30.0 {
        let corner = floor(p.xz / size - 0.5);
        for (var i = 0; i < 4; i++) {
            let c = corner + vec2f(f32(i % 2), f32(i / 2));
            let h = hash2(c + 5.5);
            let at = (c + 0.3 + 0.4 * vec2f(hash2(c + 1.7), hash2(c + 8.2))) * size;
            if h > 0.5 && length(at - HOME) > 13.0 {
                let r = 1.3 + 1.7 * h;
                let q = p - vec3f(at.x, hills(at) + r * 0.5, at.y);
                hit = nearer(hit, vec2f((egg(q, vec3f(r, r * 1.12, r)) - 0.6 * bumps3(q * 1.6) - 0.2 * bumps3(q * 4.0)) * 0.6, GREEN));
            }
        }
        hit.x = min(hit.x, size * 0.45);
    } else {
        hit.x = min(hit.x, max(p.z + 30.0, 2.0));
    }
    return hit;
}

fn sky(way: vec3f) -> vec3f {
    let up = max(way.y, 0.0);
    var c = mix(hex(0xFFD9A0u), hex(0x86C5E8u), smoothstep(0.0, 0.26, up));
    c = mix(c, hex(0x3183C8u), smoothstep(0.18, 0.7, up));
    // The low sun warms the left of it.
    let glow = max(dot(way, normalize(vec3f(-0.9, 0.16, -0.7))), 0.0);
    c += hex(0xFFB24Du) * (0.55 * pow(glow, 6.0) + 0.5 * pow(glow, 40.0));
    // Clouds, lit on the sun's side.
    let at = way.xz / (up + 0.09) * 0.55;
    let puff = cloud2(at * vec2f(0.9, 1.5) + 3.3);
    let lit = cloud2((at + vec2f(-0.22, -0.1)) * vec2f(0.9, 1.5) + 3.3);
    let thick = smoothstep(0.48, 0.72, puff) * smoothstep(0.015, 0.14, up);
    let bright = clamp(0.62 + (puff - lit) * 3.2, 0.0, 1.0);
    return mix(c, mix(hex(0xB79FB0u), hex(0xFFF3DCu), bright) * 1.08, thick * 0.92);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    // The horizon is a little above the bottom edge.
    let way = normalize(vec3f(at.x * 0.36, (at.y + 0.86) * 0.36, -1.0));
    let eye = vec3f(0.0, 2.6, 0.0);
    let sun = normalize(SUN);
    let hit = march(cell, eye, way, 260.0);
    if hit.y < 0.0 {
        return vec4f(exposed(sky(way) * 0.8), 1.0);
    }
    let p = eye + way * hit.x;
    let n = normal_at(cell, p, 0.02 + 0.0006 * hit.x);
    let light = shadow(cell, p + n * 0.08, sun, 60.0, 9.0);
    let look = paint(cell, hit.y, p, n);
    var c = light_on(look, n, -way, sun, hex(0xFFD08Au) * 3.4 * light, hex(0x9CC4F0u) * 0.75, hex(0x7A8A3Au) * 0.35, openness(cell, p, n, 1.4));
    let haze = sky(normalize(vec3f(way.x, 0.03, way.z)));
    c = mix(c, haze * 0.9, 1.0 - exp(-hit.x * 0.0085));
    return vec4f(exposed(c * 0.8), 1.0);
}

// ---- All of them ----

fn map(cell: i32, at: vec3f) -> vec2f {
    switch cell {
        case VIEW: {
            return land(at);
        }
        case COW, PIG, SHEEP, HEN: {
            return hood(cell, at);
        }
        case GATE: {
            return gate(at);
        }
        case FALLEN: {
            return fallen(at);
        }
        case BALE: {
            return bale(at);
        }
        case SUNFLOWER: {
            return sunflower(at);
        }
        case CALF: {
            return calf(at);
        }
        case CHICK: {
            return chick(at);
        }
        case TREE: {
            return tree(at);
        }
        case SCARECROW: {
            return scarecrow(at);
        }
        case PUMPKIN: {
            return pumpkin(at);
        }
        case TUFT: {
            return tuft(at);
        }
        default: {
            return back(cell - BODIES, at);
        }
    }
}

// The fur of each suit, and of the animals beside the track.
fn fur(cell: i32, p: vec3f) -> vec3f {
    if cell == COW || cell == BODIES || cell == CALF {
        return mix(hex(0xF6EFE2u), hex(0x2B2320u), smoothstep(0.5, 0.54, bumps3(p * 2.6 + vec3f(4.2, 1.0, 7.7))));
    }
    if cell == PIG || cell == BODIES + 1 {
        return mix(hex(0xF79AAEu), hex(0xFFB9C4u), cloud3(p * 3.0));
    }
    if cell == SHEEP || cell == BODIES + 2 {
        return mix(hex(0xE3D6BDu), hex(0xFFFAEEu), cloud3(p * 6.0));
    }
    return mix(hex(0xF7E3B5u), hex(0xFFF8E2u), bumps3(p * vec3f(9.0, 4.0, 9.0)));
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    let fine = bumps3(p * 40.0);
    if cell == VIEW {
        if what == SOIL {
            // Fields, some cut and some not, with darker hedges between.
            let field = cells2(p.xz * 0.045 + 0.35 * bumps2(p.xz * 0.05));
            var c = mix(hex(0x5E9A2Eu), hex(0xC9B43Eu), smoothstep(0.35, 0.75, field.y));
            c = mix(c, hex(0x3E7A2Au), smoothstep(0.75, 0.95, field.y));
            return plain(c * (0.8 + 0.4 * cloud2(p.xz * 0.9)), 0.0);
        }
        if what == GREEN {
            return plain(mix(hex(0x2F6B22u), hex(0x7DA832u), bumps3(p * 1.3)), 0.05);
        }
        if what == ROOF {
            return plain(mix(hex(0x59606Bu), hex(0x8A929Cu), 0.5 + 0.5 * sin(p.x * 9.0)), 0.3);
        }
        if what == RED {
            return plain(mix(hex(0xA3271Eu), hex(0xC8402Cu), step(0.5, fract((p.x + p.z) * 1.4))), 0.1);
        }
    }
    switch i32(what) {
        case 1: {
            return plain(fur(cell, p) * (0.9 + 0.16 * fine), 0.18);
        }
        case 2: {
            return plain(hex(0x2A2422u), 0.3);
        }
        case 3: {
            return plain(mix(hex(0xE9788Fu), hex(0xF792A2u), cloud3(p * 4.0)), 0.4);
        }
        case 4: {
            return plain(hex(0xFFFFFFu), 0.95);
        }
        case 5: {
            return plain(hex(0x120E0Du), 0.95);
        }
        case 6: {
            return plain(mix(hex(0xC9A878u), hex(0xEBD5AAu), bumps3(p * vec3f(6.0, 14.0, 6.0))), 0.3);
        }
        case 7: {
            return plain(mix(hex(0x4F321Du), hex(0x8E6238u), grain_of(p.xy)), 0.1);
        }
        case 8: {
            // White paint, worn through to the wood here and there.
            let along = select(p.yx, p.xy, abs(p.x) > 1.78 && p.y < 0.62);
            let worn = smoothstep(0.68, 0.78, cloud2(along * vec2f(9.0, 1.6) + 3.0));
            let c = hex(0xFAF6EAu) * (0.88 + 0.12 * bumps2(along * vec2f(30.0, 1.5)));
            return plain(mix(c, hex(0x9A7148u), worn * 0.55), 0.35 * (1.0 - worn));
        }
        case 9: {
            // Cloth in the player's colour, with a weave to it.
            let weave = 0.86 + 0.14 * sin(p.x * 120.0) * sin(p.y * 120.0);
            if cell == SCARECROW {
                let checks = step(0.5, fract(p.x * 4.0)) + step(0.5, fract(p.y * 4.0));
                return plain(mix(hex(0xC23A2Au), hex(0x5A1712u), checks * 0.5) * weave, 0.05);
            }
            return Paint(vec3f(0.9) * weave, 0.22, 1.0);
        }
        case 10: {
            let strand = bumps3(p * vec3f(60.0, 9.0, 9.0)) * 0.6 + 0.4 * bumps3(p * vec3f(14.0, 50.0, 14.0));
            var c = mix(hex(0xA87420u), hex(0xF2CE62u), strand);
            if cell == BALE {
                let q = turn_y(turn_x(p, 0.12), 0.55);
                let spiral = length(q.xy) * 9.0 + atan2(q.y, q.x) / 6.2831853;
                c = mix(c, hex(0x7A4E14u), 0.55 * smoothstep(0.3, 0.0, abs(fract(spiral) - 0.5)) * step(0.4, q.z));
            }
            return plain(c, 0.15);
        }
        case 11: {
            var c = mix(hex(0x2E6B1Fu), hex(0x86B93Au), cloud3(p * 4.0));
            if cell == TREE {
                c = mix(hex(0x2A6420u), hex(0x8FBA3Cu), bumps3(p * 9.0) * 0.7 + 0.25 * p.y);
            }
            if cell == TUFT {
                c = mix(hex(0x2F6A1Eu), hex(0xA4CC48u), smoothstep(-1.0, 0.7, p.y));
            }
            return plain(c, 0.25);
        }
        case 12: {
            if cell == PUMPKIN {
                return plain(mix(hex(0xD9600Cu), hex(0xFF9A24u), cloud3(p * 4.0)), 0.55);
            }
            return plain(mix(hex(0xF08A0Cu), hex(0xFFD42Au), smoothstep(0.3, 0.7, length(p.xy - vec2f(0.06, 1.35)))), 0.3);
        }
        case 13: {
            return plain(hex(0xD9A845u), 0.9);
        }
        case 14: {
            if cell == GATE || cell == FALLEN {
                let row = floor((p.y + 0.62) / 0.33 + 0.5);
                return plain(mix(hex(0xB3231Bu), hex(0xE2452Fu), grain_of(vec2f(p.y + row, p.x * 0.8))), 0.3);
            }
            return plain(hex(0xD8262Au), 0.5);
        }
        case 15: {
            return plain(mix(hex(0xF08C16u), hex(0xFFB233u), fine), 0.5);
        }
        case 16: {
            // Darker cloth of the same colour: straps and pockets.
            return Paint(vec3f(0.62), 0.2, 1.0);
        }
        default: {
            // The seeds in the middle of a sunflower.
            return plain(mix(hex(0x2E170Bu), hex(0x7A4716u), bumps2(p.xy * 34.0)), 0.2);
        }
    }
}
