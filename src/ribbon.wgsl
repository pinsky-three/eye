#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_functions::{get_world_from_local, mesh_position_local_to_world},
    view_transformations::position_world_to_clip,
}

// Opening close, lower return bound, world units per percent, fade width.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> scale: vec4<f32>;
struct RibbonStyle {
    selected: f32,
    // World-space bounds of the fully visible ribbon.
    fade_edges: vec2<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> style: RibbonStyle;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var local = v.position;
    if v.uv.x < 0.0 {
        // Phase meshes already carry their fixed degree-scale heights.
        local.y += v.uv.y * (1.0 + 0.85 * style.selected);
    } else if local.y > 0.0 {
        local.y = ((v.uv.x / scale.x - 1.0) * 100.0 - scale.y) * scale.z + v.uv.y * (1.0 + 0.85 * style.selected);
    }
    var out: VertexOutput;
    out.world_position = mesh_position_local_to_world(get_world_from_local(v.instance_index), vec4(local, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_normal = vec3(0., 0., 1.);
    out.color = v.color;
    out.uv = v.uv;
    return out;
}

@fragment
fn fragment(v: VertexOutput) -> @location(0) vec4<f32> {
    let x = v.world_position.x;
    let outside = max(style.fade_edges.x - x, x - style.fade_edges.y);
    if outside >= scale.w { discard; }
    let t = max(outside, 0.0) / scale.w;
    let opacity = (1.0 - t) * (1.0 - t);
    let fill = select(0.72 + 0.45 * style.selected, 1.0, v.color.a >= 0.99);
    return vec4(v.color.rgb, v.color.a * fill * opacity);
}
