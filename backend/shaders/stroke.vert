#version 460
// Lines with round ends as triangle strips of four vertices, each a little larger than its line. Each instance is a TbStroke.
layout(push_constant) uniform Push {
    vec2 clip_per_pixel;
    vec2 origin; // of the strokes' pixels, in the image's
} push;

layout(location = 0) in vec4 ends; // x0, y0, x1, y1 in pixels from the origin
layout(location = 1) in float width;
layout(location = 2) in vec4 colour;
layout(location = 0) out vec2 place; // from the first end, along the line and across it
// The line's length without its round ends, half its width, and how wide a pixel is as seen along the line: 1 to 1.41.
layout(location = 1) out flat vec3 size;
layout(location = 2) out flat vec4 out_colour;

void main() {
    vec2 way = ends.zw - ends.xy;
    float larger = max(abs(way.x), abs(way.y));
    // What is too long for a float is left out, and so is what has no width.
    if (!(width > 0.0) || !(larger < 1e18)) {
        gl_Position = vec4(2.0, 2.0, 0.0, 1.0);
        place = vec2(0.0);
        size = vec3(0.0);
        out_colour = vec4(0.0);
        return;
    }
    float along = 0.0;
    vec2 ahead = vec2(1.0, 0.0);
    if (larger > 1e-6) {
        vec2 scaled = way / larger;
        along = larger * length(scaled);
        ahead = normalize(scaled);
    }
    float half_width = 0.5 * width, reach = half_width + 1.0; // the soft edge ends up to 0.71 outside
    vec2 corner = vec2(gl_VertexIndex & 1, gl_VertexIndex >> 1);
    place = vec2(mix(-reach, along + reach, corner.x), mix(-reach, reach, corner.y));
    vec2 pixel = (corner.x > 0.5 ? ends.zw : ends.xy) + (2.0 * corner.x - 1.0) * reach * ahead
        + place.y * vec2(-ahead.y, ahead.x);
    gl_Position = vec4((pixel + push.origin) * push.clip_per_pixel - 1.0, 0.0, 1.0);
    size = vec3(along, half_width, abs(ahead.x) + abs(ahead.y));
    out_colour = colour;
}
