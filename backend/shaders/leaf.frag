#version 460
// Leaves out the holes of a sheet from a shadow map.
layout(set = 1, binding = 4) uniform sampler2DArray sheets;

layout(location = 0) in vec2 on_sheet;
layout(location = 1) flat in uint sheet;

void main() {
    if (texture(sheets, vec3(on_sheet, sheet)).a < 0.5) {
        discard;
    }
}
