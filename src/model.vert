#version 330 core
layout(location=0) in vec3 pos;
layout(location=1) in vec3 normal;
layout(location=2) in vec2 tex;
layout(location=3) in vec4 color;
uniform vec3 center;
uniform float radius;
uniform mat3 view;
uniform vec2 scale,pan;
uniform float perspective;
out vec3 n, point, local, bary;
out vec4 tint;
out vec2 uv;
void main(){
    local=(pos-center)/radius;
    point=view*local;
    n=view*normal;
    uv=tex; tint=color;
    bary=vec3(0);
    bary[gl_VertexID%3]=1.;
    float w=1.-point.z*perspective;
    gl_Position=vec4(point.xy*scale+pan*w,-point.z*0.55,w);
}
