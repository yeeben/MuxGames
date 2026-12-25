// The kitchen counter of a restaurant for rabbits, who have been waiting.
// Picture 0 is the kitchen. What goes on the counter is on its own: 1 is a
// cleaver, 2 a chopping board, 3 a whole carrot, 4 its leaves, 5 a slice, 6 a
// bowl of carrots and 7 a pot of soup.

const BENCH = 1.0;
const SLAB = 2.0;
const CARROT = 3.0;
const TOPS = 4.0;
const DISC = 5.0;
const TILES = 6.0;
const SLATE = 7.0;
const FRAME = 8.0;
const NOSE = 9.0;
const PUPIL = 10.0;
const TOOTHY = 11.0;
const BIB = 12.0;
const SILVER = 13.0;
const SHADE = 14.0;
const BULB = 15.0;
const POT = 16.0;
const SOUP = 17.0;
const BOWL = 18.0;
const BLADE = 19.0;
const GRIP = 20.0;
const RIVET = 21.0;
const BRIM = 22.0;
// And 40 on for fur, by rabbit.
const FUR = 40.0;

fn sits(i: i32) -> vec3f {
    return array(vec3f(-1.08, 0.36, -0.3), vec3f(-0.02, 0.27, -0.42), vec3f(1.02, 0.33, -0.3))[i];
}

fn rabbit(p0: vec3f, i: i32) -> vec2f {
    let p = turn_y(p0 - sits(i), array(-0.3, 0.0, 0.3)[i]);
    let far = length(p - vec3f(0.0, 0.65, 0.0)) - 1.05;
    if far > 0.3 {
        return vec2f(far, FUR);
    }
    let s = vec3f(abs(p.x), p.y, p.z);
    var d = join(egg(p - vec3f(0.0, 0.18, 0.0), vec3f(0.34, 0.4, 0.27)), egg(p - vec3f(0.0, 0.68, 0.04), vec3f(0.27, 0.25, 0.24)), 0.1);
    d = join(d, egg(s - vec3f(0.085, 0.59, 0.22), vec3f(0.115, 0.09, 0.1)), 0.04);
    // Ears: up, or with one flopped over.
    for (var k = 0; k < 2; k++) {
        let side = f32(k) * 2.0 - 1.0;
        let flop = (i == 1 && k == 1) || (i == 2 && k == 0);
        let root = vec3f(0.12 * side, 0.86, 0.0);
        if flop {
            d = join(d, limb(p, root, root + vec3f(0.07 * side, 0.27, 0.0), 0.06, 0.07), 0.03);
            d = join(d, limb(p, root + vec3f(0.07 * side, 0.27, 0.0), root + vec3f(0.27 * side, 0.12, 0.06), 0.07, 0.045), 0.03);
        } else {
            let e = turn_z(p - root - vec3f(0.05 * side, 0.27, 0.0), 0.17 * side);
            d = join(d, egg(e, vec3f(0.085, 0.31, 0.05)), 0.04);
            d = carve(d, egg(e - vec3f(0.0, 0.0, 0.06), vec3f(0.05, 0.24, 0.04)), 0.01);
        }
    }
    // Arms up on the counter, with a fork and a spoon held upright.
    let paw = vec3f(0.37, 0.27, 0.36);
    d = join(d, limb(s, vec3f(0.26, 0.32, 0.08), paw, 0.075, 0.075), 0.05);
    var hit = vec2f(d + 0.004 * bumps3(p * 70.0), FUR + f32(i));
    let f = p - vec3f(paw.x * sign(p.x), paw.y, paw.z + 0.02);
    var tool = limb(f, vec3f(0.0, -0.12, 0.05), vec3f(0.0, 0.26, 0.02), 0.013, 0.013);
    if p.x < 0.0 {
        let t = f - vec3f(0.0, 0.33, 0.02);
        tool = min(tool, block(t, vec3f(0.045, 0.02, 0.008), 0.008));
        let q = vec3f(abs(abs(t.x) - 0.022) - 0.0145, t.y - 0.05, t.z);
        tool = min(tool, block(q, vec3f(0.006, 0.06, 0.006), 0.004));
    } else {
        tool = min(tool, egg(f - vec3f(0.0, 0.34, 0.02), vec3f(0.05, 0.075, 0.016)));
    }
    hit = nearer(hit, vec2f(tool, SILVER));
    hit = nearer(hit, vec2f(egg(p - vec3f(0.0, 0.645, 0.315), vec3f(0.042, 0.03, 0.025)), NOSE));
    hit = nearer(hit, vec2f(block(s - vec3f(0.024, 0.5, 0.27), vec3f(0.021, 0.045, 0.01), 0.008), TOOTHY));
    // Eyes, looking down at the board.
    hit = nearer(hit, vec2f(egg(s - vec3f(0.115, 0.745, 0.212), vec3f(0.058, 0.07, 0.04)), TOOTHY));
    hit = nearer(hit, vec2f(egg(s - vec3f(0.105, 0.72, 0.24), vec3f(0.033, 0.042, 0.022)), PUPIL));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.095, 0.738, 0.263), 0.01), TOOTHY));
    // A napkin, tucked in and tied.
    let b = p - vec3f(0.0, 0.3, 0.0);
    let cloth = max(egg(p - vec3f(0.0, 0.18, 0.0), vec3f(0.365, 0.425, 0.295)), max(abs(p.x) - 0.05 - 0.75 * max(0.47 - p.y, 0.0), max(p.y - 0.46, 0.12 - p.y)));
    hit = nearer(hit, vec2f(max(cloth, -p.z) * 0.8, BIB));
    return nearer(hit, vec2f(ring(turn_x(p - vec3f(0.0, 0.455, 0.03), 0.2), 0.2, 0.024), BIB));
}

fn carrot(p: vec3f, long: f32, thick: f32) -> f32 {
    // Along x from its top at 0 to the point.
    let k = clamp(p.x / long, 0.0, 1.0);
    let r = thick * mix(1.0, 0.12, pow(k, 1.5));
    return (length(vec3f(p.x - clamp(p.x, 0.0, long), p.y, p.z)) - r + 0.004 * smoothstep(0.8, 1.0, sin(p.x * 60.0 + 3.0 * sin(p.x * 17.0)))) * 0.8;
}

// The same, but only a little thinner at its far end, for chopping.
fn thick_carrot(p: vec3f) -> f32 {
    let along = clamp(p.x, 0.0, 1.19);
    let r = 0.115 * (1.0 - 0.6 * along / 1.19);
    return (length(vec3f(p.x - along, p.y, p.z)) - r + 0.004 * smoothstep(0.8, 1.0, sin(p.x * 60.0 + 3.0 * sin(p.x * 17.0)))) * 0.8;
}

fn tops(p: vec3f) -> f32 {
    var d = 9.0;
    for (var i = 0; i < 6; i++) {
        let a = f32(i) * 1.05;
        let way = normalize(vec3f(-1.0, 0.42 * sin(a) + 0.12, 0.45 * cos(a)));
        let along = clamp(dot(p, way), 0.0, 0.3 + 0.05 * f32(i % 3));
        d = min(d, length(p - way * along) - 0.009 - 0.024 * smoothstep(0.08, 0.3, along) * abs(sin(along * 52.0 + a)));
    }
    return d * 0.6;
}

fn slice(p: vec3f, r: f32) -> f32 {
    return drum(p, r, 0.014, 0.006);
}

fn cleaver(p: vec3f) -> vec2f {
    // A cleaver, edge down, handle to the right.
    let q = turn_z(p, -0.12);
    var blade = block(q - vec3f(-0.22, -0.05, 0.0), vec3f(0.56, 0.34, 0.02), 0.012);
    blade = max(blade, abs(q.z) - 0.022 * smoothstep(-0.4, -0.12, q.y) - 0.002);
    blade = max(blade, -(length(q.xy - vec2f(-0.63, 0.16)) - 0.055));
    var hit = vec2f(blade * 0.8, BLADE);
    hit = nearer(hit, vec2f(limb(q, vec3f(0.33, 0.16, 0.0), vec3f(0.92, 0.18, 0.0), 0.075, 0.09), GRIP));
    let v = q - vec3f(clamp(round(q.x / 0.17) * 0.17, 0.42, 0.83), 0.17, 0.075);
    return nearer(hit, vec2f(ball(v, 0.024), RIVET));
}

fn bowl(w: vec3f) -> vec2f {
    var hit = vec2f(9.0, BOWL);
    hit = nearer(hit, vec2f(max(abs(length((w - vec3f(0.0, 0.13, 0.0)) * vec3f(1.0, 1.1, 1.0)) - 0.27) - 0.012, w.y - 0.07), BOWL));
    for (var i = 0; i < 5; i++) {
        let h = f32(i);
        let q = turn_y(turn_z(w - vec3f(0.1 - 0.05 * h, 0.08 + 0.028 * h, 0.13 - 0.065 * h), 0.55 + 0.12 * h), 0.5 * (h - 2.0));
        hit = nearer(hit, vec2f(carrot(q * vec3f(-1.0, 1.0, 1.0) + vec3f(0.25, 0.0, 0.0), 0.5, 0.062), CARROT));
    }
    return hit;
}

fn pot(t: vec3f) -> vec2f {
    var hit = vec2f(9.0, POT);
    hit = nearer(hit, vec2f(max(drum(t, 0.27, 0.19, 0.03), -drum(t - vec3f(0.0, 0.1, 0.0), 0.245, 0.2, 0.0)), POT));
    hit = nearer(hit, vec2f(drum(t - vec3f(0.0, 0.1, 0.0), 0.245, 0.02, 0.0) + 0.012 * bumps3(t * 17.0), SOUP));
    hit = nearer(hit, vec2f(ring(t - vec3f(0.0, 0.19, 0.0), 0.262, 0.018), BRIM));
    hit = nearer(hit, vec2f(limb(t, vec3f(0.05, 0.1, 0.0), vec3f(-0.24, 0.52, -0.1), 0.02, 0.02), GRIP));
    return hit;
}

// How each thing on the counter is fitted into its picture: where the middle
// of the picture is, and how much smaller the thing is than that.
fn fitted(cell: i32, p: vec3f) -> vec4f {
    let k = array(1.0, 1.0, 0.167, 0.1237, 0.17, 0.085, 0.4, 0.42, 1.0)[clamp(cell, 0, 8)];
    var q = p * k;
    switch cell {
        case 2: {
            q = turn_x(q, 0.3);
        }
        case 3: {
            q.x += 5.0 * k;
        }
        case 4: {
            q += vec3f(-0.19, 0.02, 0.0);
        }
        case 5: {
            q = turn_x(q, 1.5708);
        }
        case 6: {
            q = turn_x(q + vec3f(0.02, 0.08, 0.0), 0.3);
        }
        case 7: {
            q = turn_x(q + vec3f(0.0, 0.17, 0.0), 0.3);
        }
        default: {}
    }
    return vec4f(q, k);
}

fn things(cell: i32, p: vec3f) -> vec2f {
    switch cell {
        case 1: {
            return cleaver(p);
        }
        case 2: {
            return vec2f(block(p, vec3f(0.82, 0.045, 0.36), 0.03), SLAB);
        }
        case 3: {
            return vec2f(thick_carrot(p), CARROT);
        }
        case 4: {
            return vec2f(tops(p), TOPS);
        }
        case 5: {
            return vec2f(slice(p, 0.075), DISC);
        }
        case 6: {
            return bowl(p);
        }
        case 7: {
            return pot(p);
        }
        default: {
            return kitchen(p);
        }
    }
}

fn map(cell: i32, p: vec3f) -> vec2f {
    let q = fitted(cell, p);
    let hit = things(cell, q.xyz);
    return vec2f(hit.x / q.w, hit.y);
}

fn kitchen(p: vec3f) -> vec2f {
    var hit = vec2f(block(p - vec3f(0.0, 0.42, 1.3), vec3f(3.0, 0.06, 1.05), 0.02), BENCH);
    hit = nearer(hit, vec2f(p.z + 1.6, TILES));
    for (var i = 0; i < 3; i++) {
        hit = nearer(hit, rabbit(p, i));
    }
    // The menu on the wall, and lamps over the counter.
    let m = p - vec3f(-0.02, 1.78, -1.58);
    hit = nearer(hit, vec2f(block(m, vec3f(0.95, 0.36, 0.02), 0.01), FRAME));
    hit = nearer(hit, vec2f(block(m - vec3f(0.0, 0.0, 0.012), vec3f(0.9, 0.31, 0.02), 0.004), SLATE));
    for (var i = 0; i < 2; i++) {
        let l = p - vec3f(-1.45 + 2.9 * f32(i), 1.78, -0.3);
        hit = nearer(hit, vec2f(max(abs(cone(l, 0.27, 0.06, 0.13, 0.0)) - 0.008, abs(l.y) - 0.125), SHADE));
        hit = nearer(hit, vec2f(ball(l + vec3f(0.0, 0.09, 0.0), 0.075), BULB));
        hit = nearer(hit, vec2f(limb(l, vec3f(0.0, 0.1, 0.0), vec3f(0.0, 1.6, 0.0), 0.009, 0.009), PUPIL));
    }
    return hit;
}

fn paint(cell: i32, what: f32, at: vec3f, n: vec3f) -> Paint {
    let p = fitted(cell, at).xyz;
    if what >= FUR {
        let i = i32(what - FUR + 0.5);
        let q = turn_y(p - sits(i), array(-0.3, 0.0, 0.3)[i]);
        let coat = array(hex(0xB98A5Eu), hex(0xF6F1E8u), hex(0x8C93A0u))[i];
        let muzzle = smoothstep(0.16, 0.11, length(q - vec3f(0.0, 0.58, 0.28)) - 0.03);
        let inner = smoothstep(0.055, 0.035, abs(abs(q.x) - 0.17 - 0.17 * (q.y - 1.13))) * step(0.93, q.y) * step(0.015, q.z) * step(0.5, n.z);
        var c = mix(coat, vec3f(0.96), muzzle);
        c = mix(c, hex(0xF2A6A6u), inner * 0.8);
        return plain(c * (0.86 + 0.25 * bumps3(p * vec3f(70.0, 34.0, 70.0))), 0.12);
    }
    switch i32(what) {
        case 1: {
            let b = planks(vec2f(p.x, p.z), 0.34, 5.0);
            return plain(wood(vec2f(p.z * 2.0 + b.x * 4.0, p.x * 0.7), hex(0x6A3A1Eu), hex(0xB87842u)) * (1.0 - 0.5 * b.y), 0.65);
        }
        case 2: {
            let cuts = smoothstep(0.86, 0.9, bumps2(vec2f(p.x * 46.0 + p.z * 5.0, p.z * 3.0)));
            return plain(wood(vec2f(p.z * 1.7, p.x * 0.8 + 4.0), hex(0xC08A52u), hex(0xEDC68Eu)) * (1.0 - 0.25 * cuts), 0.35);
        }
        case 3: {
            return plain(mix(hex(0xE85F10u), hex(0xFF9A2Eu), bumps3(p * vec3f(24.0, 6.0, 6.0))), 0.6);
        }
        case 4: {
            return plain(mix(hex(0x2F7A22u), hex(0x8CCB3Eu), bumps3(p * 26.0)), 0.3);
        }
        case 5: {
            // Paler in the middle, with lines running out from there.
            let r = length(p.xz) / 0.075;
            let lines = 0.5 + 0.5 * sin(atan2(p.z, p.x) * 11.0);
            let core = mix(hex(0xFFC468u), hex(0xFFA43Au), smoothstep(0.32, 0.4, r));
            return plain(mix(core * (0.94 + 0.08 * lines), hex(0xF5781Au), smoothstep(0.84, 0.94, r)), 0.6);
        }
        case 6: {
            let u = vec2f(p.x * 3.4, p.y * 6.8);
            let row = floor(u.y);
            let q = vec2f(fract(u.x + 0.5 * (abs(row) % 2.0)), fract(u.y));
            let gap = max(smoothstep(0.94, 0.97, q.x), smoothstep(0.9, 0.95, q.y));
            let c = mix(hex(0x2F8F86u), hex(0x55B8A8u), hash2(vec2f(floor(u.x + 0.5 * (abs(row) % 2.0)), row)));
            return plain(mix(c, hex(0xD9E6DCu), gap), 0.75 * (1.0 - gap));
        }
        case 7: {
            return plain(mix(hex(0x23302Eu), hex(0x3A4A46u), cloud2(p.xy * 2.6)), 0.05);
        }
        case 8: {
            return plain(wood(p.yx, hex(0x8A5528u), hex(0xD09A5Cu)), 0.3);
        }
        case 9: {
            return plain(hex(0xF2828Au), 0.7);
        }
        case 10: {
            return plain(vec3f(0.015), 0.95);
        }
        case 11: {
            return plain(vec3f(0.95), 0.9);
        }
        case 12: {
            let g = step(0.5, fract(p.x * 9.0)) + step(0.5, fract(p.y * 9.0));
            return plain(mix(hex(0xFBF7EEu), hex(0xD8342Eu), g * 0.5), 0.05);
        }
        case 13: {
            return Paint(hex(0xB8C0CAu), 0.95, 0.4);
        }
        case 14: {
            return plain(hex(0xE8A92Eu), select(0.6, 1.9, n.y < 0.0));
        }
        case 15: {
            return plain(hex(0xFFF0CCu), 5.0);
        }
        case 16: {
            return plain(hex(0xD8432Eu), 0.85);
        }
        case 17: {
            return plain(mix(hex(0xE8741Eu), hex(0xFFB24Au), bumps3(p * 26.0)), 0.8);
        }
        case 18: {
            return plain(mix(hex(0xF7F1E2u), hex(0x2F6FA8u), step(0.72, fract(p.y * 11.0))), 0.8);
        }
        case 19: {
            // Steel: brushed along it, with a bright bevel.
            let q = turn_z(p, -0.12);
            let sheen = 0.5 + 0.5 * sin(q.x * 5.0 + q.y * 3.0 + 1.0);
            let brushed = 0.92 + 0.12 * bumps2(vec2f(q.x * 3.0, q.y * 120.0));
            let bevel = smoothstep(-0.24, -0.27, q.y);
            return plain(mix(mix(hex(0x77828Fu), hex(0xE8EEF4u), sheen), vec3f(0.98), bevel) * brushed, 0.95);
        }
        case 20: {
            return plain(wood(p.yx * vec2f(2.0, 1.4), hex(0x4A2412u), hex(0x8E5026u)), 0.6);
        }
        case 21, 22: {
            return plain(hex(0xF0C65Au), 0.95);
        }
        default: {
            return plain(vec3f(0.5), 0.3);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    let a = lamp(p, n, eye, color, gloss, vec3f(-1.45, 1.55, 0.1), hex(0xFFC27Au) * 1.8, 0.8) + lamp(p, n, eye, color, gloss, vec3f(1.45, 1.55, 0.1), hex(0xFFC27Au) * 1.8, 0.8);
    return a + lamp(p, n, eye, color, gloss, vec3f(-0.4, 1.9, 2.0), hex(0xFFE9CCu) * 1.4, 1.2);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    return vec4f(mix(hex(0x6A4A34u), hex(0xFFEBCCu), smoothstep(-0.2, 0.8, way.y)), 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    // The library card is wider, and closer to the rabbits.
    let wide = select(0.42, 0.24, aspect > 2.0);
    return seen(cell, Stage(vec3f(0.0, 1.72, 3.35), vec3f(0.0, 0.98, 0.0), wide, vec3f(-0.5, 0.9, 0.8), hex(0xFFEBCCu) * 0.9, hex(0xA8C4D8u) * 0.5, hex(0xA87A50u) * 0.4, 6.0, 9.0, vec3f(0.0), 0.0), at);
}
