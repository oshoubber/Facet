#version 330 core
in vec2 uv;
out vec4 frag;
uniform vec2 size,pan,scale;
uniform mat3 view;
uniform float bottom,grid,hero,perspective;
float line(float v,float halfWidth){return 1.-smoothstep(halfWidth,halfWidth+1.,abs(v));}
void main(){
    vec2 coord=uv*size, xy=coord-size*.5;
    vec2 offset=(uv*2.-1.-pan)*size*.5;
    float extent=min(size.x,size.y);
    float fade=smoothstep(0.,36.,min(min(coord.x,size.x-coord.x),min(coord.y,size.y-coord.y)));
    vec3 base=vec3(9.,11.,17.)/255.;
    vec3 color=base;
    if(hero>0.5){
        float r=length(offset)/extent;
        float glow=exp(-r*r*13.);
        color+=mix(vec3(.075,.07,.20),vec3(.005,.16,.20),clamp(.45-offset.x/extent*1.7,.0,1.))*glow;
        vec2 dots=mod(offset+14.,28.)-14.;
        color+=vec3(.15,.26,.34)*(1.-smoothstep(.5,1.25,length(dots)))*exp(-r*r*4.5)*.63;
        float radius=scale.x*size.x*.5;
        float d=length(offset)/radius;
        float angle=atan(offset.y,offset.x);
        float ticks=step(.93,cos(angle*120.))*step(abs(d-1.025),.024);
        float ring=line((d-1.025)*radius,.12)*.44+ticks*.69+line((d-1.30)*radius,.1)*.19;
        color+=vec3(.16,.42,.57)*ring*(.57+.26*sin(angle*3.));
    }else{
        float r=length(xy)/extent;
        color+=vec3(.095,.121,.154)*exp(-r*r*3.);
        vec2 screen=(uv*2.-1.-pan)/scale;
        vec3 o=transpose(view)*vec3(screen,0.);
        vec3 ray=transpose(view)*vec3(-screen*perspective,1.);
        float f=(bottom-o.z)/(abs(ray.z)<.001?.001:ray.z);
        vec2 floorXY=(o+ray*f).xy;
        float rr=dot(floorXY,floorXY);
        vec2 q=floorXY*8.;
        vec2 lines=abs(fract(q-.5)-.5)/max(fwidth(q),vec2(.001));
        float mask=exp(-rr*.55)*smoothstep(.015,.18,ray.z);
        color+=grid*mask*vec3(.077,.108,.148)*(1.-smoothstep(.0,1.0,min(lines.x,lines.y)));
        color*=1.-.52*mask*exp(-rr*2.7);
    }
    frag=vec4(mix(base,color,fade),1.);
}
