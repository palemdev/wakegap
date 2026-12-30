#version 460
#extension GL_GOOGLE_include_directive : require
#include "../include/tb_material.h"
// Triangles of the world. Each instance is a TbDraw.
layout(push_constant) uniform Push {
    mat4 view_projection;
} push;

layout(location = 0) in vec3 position;
layout(location = 1) in vec2 packed_normal; // see TbVertex
layout(location = 2) in vec3 colour;
layout(location = 3) in mat4 transform; // locations 3 to 6
layout(location = 7) in vec4 tint;
layout(location = 8) in vec2 along;
layout(location = 9) in uvec4 surface; // the material, how much of the sky it sees, 0 to 255, the sheet or
                                         // second material, and how much of that there is

layout(location = 0) out vec3 world_normal;
// The ghost's two passes have to agree on each depth to the last bit.
invariant gl_Position;
layout(location = 1) out vec4 out_colour; // alpha: how much of the sky it sees
layout(location = 2) out vec3 place; // from the camera, in m
layout(location = 3) flat out uint material;
layout(location = 4) flat out float solid;
layout(location = 5) out vec2 on_sheet;
layout(location = 6) flat out uint sheet;
layout(location = 7) out float over;

// See mesh.frag, which has the same.
float beacon_size(float far, float pixel) {
    return max(12.0 * pixel * far, 0.4);
}

vec3 unpacked(vec2 at) {
    float z = 1.0 - abs(at.x) - abs(at.y), folded = max(-z, 0.0);
    return normalize(vec3(at.x + (at.x >= 0.0 ? -folded : folded), at.y + (at.y >= 0.0 ? -folded : folded), z));
}

void main() {
    vec4 world = transform * vec4(position, 1.0);
    vec4 drawn = world;
    if (surface.x == TB_MATERIAL_BEACON) {
        // A square that faces the camera, which is so many pixels large.
        float far = max(length(world.xyz), 1e-3), half_size = beacon_size(far, tint.a);
        vec3 ahead = world.xyz / far, right = normalize(cross(ahead, vec3(0.0, 0.0, 1.0)) + vec3(1e-9, 0.0, 0.0));
        drawn.xyz += (right * along.x + cross(right, ahead) * along.y) * half_size;
        // Its lower edge lies on the same lines of sight, but nearer, so that the ground on which it stands doesn't cut it.
        // Its middle hardly moves, or it would shine through whatever stands before it.
        drawn.xyz *= surface.y == 255u ? 1.0 - clamp(1.2 * max(-along.y, 0.0) * half_size / max(-world.z, 1.0), 0.0, 0.4) : 1.0;
    }
    gl_Position = push.view_projection * drawn;
    // The cofactor matrix is the inverse transpose times the determinant. It keeps normals right under
    // a scale that differs by axis, and it exists for a flat transform too.
    vec3 x = transform[0].xyz, y = transform[1].xyz, z = transform[2].xyz;
    mat3 cofactor = mat3(cross(y, z), cross(z, x), cross(x, y));
    world_normal = cofactor * unpacked(packed_normal) * (dot(x, cofactor[0]) < 0.0 ? -1.0 : 1.0);
    out_colour = vec4(colour, float(surface.y) / 255.0) * vec4(tint.rgb, 1.0);
    solid = tint.a;
    place = world.xyz;
    material = surface.x;
    on_sheet = along;
    sheet = surface.z;
    over = float(surface.w) / 255.0;
}
