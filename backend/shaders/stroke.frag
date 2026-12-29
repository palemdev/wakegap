#version 460
layout(location = 0) in vec2 place;
layout(location = 1) in flat vec3 size;
layout(location = 2) in flat vec4 colour;
layout(location = 0) out vec4 out_colour;

void main() {
    float away = length(vec2(max(max(-place.x, place.x - size.x), 0.0), place.y)); // from the middle of the line
    // The share of a pixel's width that the line covers there. So a line thinner than a pixel is fainter and has no gaps. With
    // the pixel as wide as it is across the line, one along a diagonal is as bright wherever it passes between the pixels.
    float covered = min(away + 0.5 * size.z, size.y) - max(away - 0.5 * size.z, -size.y);
    out_colour = vec4(colour.rgb, colour.a * clamp(covered / size.z, 0.0, 1.0));
}
