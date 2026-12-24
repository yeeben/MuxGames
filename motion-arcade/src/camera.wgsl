// Draws the camera picture: the whole of it behind a game, and pieces of it
// among the shapes.

struct VIn {
    @location(0) pos: vec2f,
    @location(1) uv: vec3f,
    @location(2) color: vec4f,
    @location(4) clip_a: vec3f,
    @location(7) a: vec4f,
}
struct VOut {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) @interpolate(flat) middle: vec2f,
    @location(3) @interpolate(flat) box: vec3f,
}

@vertex
fn vs(v: VIn) -> VOut {
    return VOut(vec4f(v.pos, 0.0, 1.0), v.uv.xy, v.color, v.clip_a.xy, v.a.xyz);
}

@group(0) @binding(0) var cam_tex: texture_2d<f32>;
@group(0) @binding(1) var cam_smp: sampler;

@fragment
fn fs_whole(i: VOut) -> @location(0) vec4f {
    return vec4f(textureSample(cam_tex, cam_smp, i.uv).rgb * i.color.rgb, 1.0);
}

// A piece with round corners: its middle on screen, and its half-width,
// half-height and corner radius, all in pixels.
@fragment
fn fs_piece(i: VOut) -> @location(0) vec4f {
    let c = textureSample(cam_tex, cam_smp, i.uv).rgb;
    let q = abs(i.clip.xy - i.middle) - i.box.xy + i.box.z;
    let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - i.box.z;
    let a = clamp(0.5 - d, 0.0, 1.0);
    return vec4f(c * a, a);
}
