struct Vertex {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}
@vertex
fn quad(@builtin(vertex_index) i: u32, @location(0) bounds: vec4<f32>,
        @location(1) tex: vec4<f32>, @location(2) color: vec4<f32>) -> Vertex {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    let p = bounds.xy + corner * bounds.zw;
    return Vertex(vec4<f32>(p, 0., 1.), tex.xy + corner * tex.zw, color);
}
@group(0) @binding(0) var atlas: texture_2d<f32>;
@fragment
fn shade(v: Vertex) -> @location(0) vec4<f32> {
    var rgba = v.color;
    if v.uv.x >= 0. {
        rgba *= textureLoad(atlas, vec2<i32>(v.uv), 0);
    }
    let rgb = select(pow((rgba.rgb + 0.055) / 1.055, vec3<f32>(2.4)),
                     rgba.rgb / 12.92, rgba.rgb <= vec3<f32>(0.04045));
    return vec4<f32>(rgb, rgba.a);
}
