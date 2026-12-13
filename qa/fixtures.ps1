$ErrorActionPreference='Stop'
$out=Join-Path $PSScriptRoot 'results'
New-Item -ItemType Directory -Force -Path $out | Out-Null
# Procedural fixtures. No downloads required.
Add-Type @"
using System;
using System.IO;
public static class FacetModels {
    static float[] Vertex(int i,int j){
        double z=j/512.0, a=Math.PI*2*i/1024;
        double r=38 + 14*Math.Sin(z*6.283-0.5)+7*z+3.7*Math.Cos(22*a-15*z);
        return new float[]{(float)(r*Math.Cos(a)),(float)(r*Math.Sin(a)),(float)(z*133)};
    }
    static void Tri(BinaryWriter w,float[] a,float[] b,float[] c){
        w.Write(0L);w.Write(0);
        foreach(float n in a)w.Write(n);foreach(float n in b)w.Write(n);foreach(float n in c)w.Write(n);
        w.Write((short)0);
    }
    public static void Vase(string path){
        using(var w=new BinaryWriter(File.Create(path))){
            w.Write(new byte[80]);w.Write(1048576);
            for(int j=0;j<512;j++) {
                var a=Vertex(0,j);var b=Vertex(0,j+1);
                for(int i=1;i<=1024;i++){
                    var c=Vertex(i,j);var d=Vertex(i,j+1);
                    Tri(w,a,c,d);Tri(w,a,d,b);
                    a=c;b=d;
                }
            }
        }
    }
}
"@
[FacetModels]::Vase("$out/Spiral vase.stl")
@"
v -1 -1 0
v 1 -1 0
v 1 1 0
v -1 1 0
v 0 0 1.8
f 4 3 2 1
f 1 2 5
f 2 3 5
f 3 4 5
f 4 1 5
"@ | Set-Content "$out/Pyramid.obj"
'invalid' | Set-Content "$out/Broken.stl"
@"
solid Panel
facet normal 0 0 1
outer loop
vertex 0 0 0
vertex 40 0 0
vertex 20 0 30
endloop
endfacet
endsolid Panel
"@ | Set-Content "$out/ASCII.stl"

# A textured quad using indexed geometry, translated by its parent.
Add-Type -AssemblyName System.Drawing
$texture=[Drawing.Bitmap]::new(64,64)
$g=[Drawing.Graphics]::FromImage($texture)
$g.Clear([Drawing.Color]::DarkCyan)
$g.FillRectangle([Drawing.Brushes]::Gold,0,0,32,32)
$g.FillRectangle([Drawing.Brushes]::RoyalBlue,32,32,32,32)
$g.FillEllipse([Drawing.Brushes]::White,19,19,26,26)
$g.Dispose()
$png=[IO.MemoryStream]::new()
$texture.Save($png,[Drawing.Imaging.ImageFormat]::Png)
$texture.Dispose()
$uri=[Convert]::ToBase64String($png.ToArray())
$png.Dispose()
$bin=[IO.MemoryStream]::new()
$bw=[IO.BinaryWriter]::new($bin)
foreach($x in -1,-1,0,1,-1,0,1,1,0,-1,1,0,0,1,1,1,1,0,0,0){$bw.Write([float]$x)}
foreach($x in 0,1,2,0,2,3){$bw.Write([uint16]$x)}
$bytes=$bin.ToArray();$bw.Dispose()
[IO.File]::WriteAllBytes("$out/Plate data.bin",$bytes)
$json=@"
{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"translation":[15,0,0],"children":[1]},{"mesh":0}],"buffers":[{"byteLength":92}],"bufferViews":[{"buffer":0,"byteLength":48},{"buffer":0,"byteOffset":48,"byteLength":32},{"buffer":0,"byteOffset":80,"byteLength":12}],"accessors":[{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]},{"bufferView":1,"componentType":5126,"count":4,"type":"VEC2"},{"bufferView":2,"componentType":5123,"count":6,"type":"SCALAR"}],"images":[{"uri":"data:image/png;base64,$uri"}],"textures":[{"source":0}],"materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}}}],"meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1},"indices":2,"material":0}]}]}
"@
$json.Replace('"byteLength":92','"byteLength":92,"uri":"Plate%20data.bin"') | Set-Content "$out/Plate.gltf"
# Identical geometry and alpha. The default opaque mode must keep the surface
# visible, while a material mask above 0.1 must remove it.
$opaque=(Get-Content "$out/Plate.gltf" -Raw).Replace('"baseColorTexture"', '"baseColorFactor":[1,1,1,0.1],"baseColorTexture"')
$opaque | Set-Content "$out/Opaque.gltf"
$opaque.Replace('"pbrMetallicRoughness"','"alphaMode":"MASK","alphaCutoff":0.5,"pbrMetallicRoughness"') | Set-Content "$out/Masked.gltf"
while($json.Length%4){$json+=' '}
$glb=[IO.BinaryWriter]::new([IO.File]::Create("$out/Plate.glb"))
try{
    $glb.Write(0x46546c67);$glb.Write(2);$glb.Write([int](28+$json.Length+$bytes.Length))
    $glb.Write($json.Length);$glb.Write(0x4e4f534a);$glb.Write([Text.Encoding]::UTF8.GetBytes($json))
    $glb.Write($bytes.Length);$glb.Write(0x004e4942);$glb.Write($bytes)
}finally{$glb.Dispose()}
