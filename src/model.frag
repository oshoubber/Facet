#version 330 core
in vec3 n, point, local, bary;
in vec4 tint;
in vec2 uv;
uniform float hero, mesh, normals, textured, material, perspective, alpha_cutoff;
uniform sampler2D albedo;
uniform vec4 cut;
out vec4 frag;
void main(){
    if(dot(cut,vec4(local,1.)) > 1e-7) discard;
    vec3 N=normalize(n);
    vec3 V=normalize(vec3(-point.xy*perspective,1.-point.z*perspective));
    if(dot(N,V)<0.) N=-N;
    float rim=pow(1.-abs(dot(N,V)),3.);
    vec3 key=normalize(vec3(-0.52,0.76,0.49));
    float diffuse=max(0.,dot(N,key));
    float wall=pow(max(0.,dot(N,normalize(vec3(0.97,0.25,-0.15)))),3.);
    float sheen=pow(max(0.,dot(N,normalize(key+V))),25.);
    vec3 light=vec3(.42,.45,.50)+N.y*.16+vec3(.48,.455,.42)*diffuse+vec3(.19,.25,.3)*wall;
    vec3 surface=vec3(.795,.84,.895);
    if(material>0.5){
        vec4 base=tint;
        if(textured>0.5){
            vec4 t=texture(albedo,uv);
            base*=vec4(pow(t.rgb,vec3(2.2)),t.a);
        }
        if(base.a<alpha_cutoff) discard;
        surface=pow(base.rgb,vec3(.4545));
    }
    vec3 col=surface*light+vec3(.105,.115,.12)*sheen+vec3(.095,.12,.14)*rim;
    if(hero>0.5){
        vec3 R=reflect(-V,N);
        float stripe=exp(-16.*abs(R.y+0.32*R.x-0.42));
        float bounce=smoothstep(-0.15,0.75,-R.y);
        float band=clamp(.44+point.y*.85-point.x*.56,0.,1.);
        vec3 jewel=mix(vec3(.35,.22,1.),vec3(.02,.61,1.),smoothstep(.0,.56,band));
        jewel=mix(jewel,vec3(.27,1.,.88),smoothstep(.44,1.,band));
        col=jewel*(.31+.74*diffuse+.4*wall+.27*N.z+.15*N.y+.55*bounce);
        col+=vec3(.54,.79,1.)*(stripe*.76+sheen*.6+rim*.79)+.15*pow(abs(N.z),12.);
        col*=.84+point.z*.5;
    }else{
        col=mix(col,N*.5+.5,normals);
        if(mesh>0.){
            vec3 edge=smoothstep(vec3(0.),fwidth(bary)*1.15,bary);
            col=mix(col,vec3(.035,.11,.17),mesh*(1.-min(min(edge.x,edge.y),edge.z))*.62);
        }
    }
    frag=vec4(col,1.);
}
