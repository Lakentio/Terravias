// Pipeline 2D vetorial: vértices em espaço local (f32) + offset/escala por item (uniform dinâmico).
// A subtração origem_da_via - centro_da_câmera é feita em f64 na CPU, preservando precisão.

struct Item {
    offset: vec2<f32>,
    scale: vec2<f32>,
    tint: vec4<f32>,   // multiplicador de cor/alfa (modos de visualização)
};

@group(0) @binding(0) var<uniform> item: Item;

struct VsIn {
    @location(0) pos: vec2<f32>,
    @location(1) color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var out: VsOut;
    let p = (v.pos + item.offset) * item.scale;
    out.clip = vec4<f32>(p, 0.0, 1.0);
    out.color = v.color * item.tint;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return in.color;
}
