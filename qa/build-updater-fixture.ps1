#Requires -Version 7.4
# Disposable builds. Replace the network transport only inside the copied tree.
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/..").Path
$copy=Join-Path $root ("target/fixture-"+[guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $copy | Out-Null
foreach($name in 'src','assets','vendor','Cargo.toml','Cargo.lock','build.rs','art.rs','scripts','.cargo'){
    Copy-Item -LiteralPath (Join-Path $root $name) -Destination $copy -Recurse
}
Copy-Item "$PSScriptRoot/update-net.rs" "$copy/src/updater/net.rs" -Force
Push-Location $copy
try {
    New-Item -ItemType Directory -Path dist,old,v90.0.2 | Out-Null
    # Deliberately fail the new process before readiness for the rollback case.
    $source=Get-Content src/main.rs -Raw
    $source.Replace('fn main() {','fn main() {
    if std::env::args_os().any(|a|a=="--update-start") && std::env::var_os("FACET_FAIL_NEW").is_some(){std::process::exit(18);}') | Set-Content src/main.rs
    @'
import {generateKeyPairSync} from 'node:crypto'
import {readFileSync,writeFileSync,copyFileSync} from 'node:fs'
import {execFileSync} from 'node:child_process'
const key=generateKeyPairSync('ed25519')
writeFileSync('assets/update.pub',key.publicKey.export({format:'der',type:'spki'}).subarray(-32))
const files=['Cargo.toml','Cargo.lock'].map(f=>[f,readFileSync(f,'utf8')])
for (const [v,folder] of [['90.0.1','old'],['90.0.2','dist']]){
  for(const [file,text] of files)writeFileSync(file,text.replace(/(name = "facet-viewer"\s+version = ")[^"]+/, '$1'+v))
  execFileSync('cargo',['build','--offline','--locked','--release','--quiet','--target-dir','build'],{stdio:'inherit'})
  copyFileSync('build/release/Facet.exe',folder+'/Facet.exe')
}
execFileSync(process.execPath,['scripts/sign-update.mjs','v90.0.2'],{env:{...process.env,FACET_UPDATE_KEY:key.privateKey.export({format:'der',type:'pkcs8'}).toString('base64')}})
const assets=['Facet.exe','update.json','update.json.sig']
for(const f of assets)copyFileSync('dist/'+f,'v90.0.2/'+f)
writeFileSync('latest',JSON.stringify({draft:false,prerelease:false,tag_name:'v90.0.2',assets:assets.map(name=>({name,state:'uploaded'}))}))
'@ | node --input-type=module
    if($LASTEXITCODE){throw 'Fixture build failed'}
    "Fixture path $copy"
} finally {Pop-Location}
