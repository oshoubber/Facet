#Requires -Version 7.0
# Offline package validation only. This script never installs a package,
# imports a certificate, edits a file association or touches Explorer.
param([Parameter(Mandatory)][string]$ViewerPackage,
    [string]$Provider="$PSScriptRoot/target/release/facet_thumbnail.dll")
$ErrorActionPreference='Stop'
$kit=Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Directory |
    Where-Object { $_.Name -match '^10\.0\.\d+\.\d+$' -and (Test-Path "$_\x64\MakeAppx.exe") -and (Test-Path "$_\x64\signtool.exe") } |
    Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
if(!$kit){throw 'Windows SDK packaging tools required'}
$work=(New-Item -ItemType Directory -Path "$PSScriptRoot/../target/thumb-lab-$([guid]::NewGuid().ToString('N'))").FullName
$stage=Join-Path $work 'stage'
$package=Join-Path $work 'ThumbnailLab.msix'
function Invoke-LabSdk([string]$tool){
    & "$kit\x64\$tool.exe" @args | Out-Host
    if($LASTEXITCODE){throw "$tool failed"}
}
Invoke-LabSdk MakeAppx unpack /p $ViewerPackage /d $stage
Copy-Item -LiteralPath $Provider -Destination "$stage/facet_thumbnail.dll"
$xml=Get-Content "$stage/AppxManifest.xml" -Raw
$clsid='61d71d15-8674-4bd1-a558-527cf168c03e'
$subject='CN=Facet Disposable Thumbnail Lab'
$xml=$xml.Replace('Almantix.Facet3DModelViewer','Facet.ThumbnailLab') -replace ' Publisher="[^"]+"'," Publisher=""$subject"""
$xml=$xml.Replace('IgnorableNamespaces="uap rescap"','xmlns:desktop2="http://schemas.microsoft.com/appx/manifest/desktop/windows10/2" xmlns:com="http://schemas.microsoft.com/appx/manifest/com/windows10" IgnorableNamespaces="uap rescap desktop2 com"')
$xml=$xml.Replace('<uap:FileType>.stl</uap:FileType>','').Replace('</Extensions>',@"
        <uap:Extension Category="windows.fileTypeAssociation">
          <uap:FileTypeAssociation Name="facetlabstl">
            <uap:SupportedFileTypes><uap:FileType>.stl</uap:FileType></uap:SupportedFileTypes>
            <desktop2:ThumbnailHandler Clsid="$clsid" />
          </uap:FileTypeAssociation>
        </uap:Extension>
        <com:Extension Category="windows.comServer">
          <com:ComServer>
            <com:SurrogateServer DisplayName="Facet thumbnail lab">
              <com:Class Id="$clsid" Path="facet_thumbnail.dll" ThreadingModel="STA" />
            </com:SurrogateServer>
          </com:ComServer>
        </com:Extension>
      </Extensions>
"@)
[xml]$doc=$xml
if($doc.Package.Identity.Name -ne 'Facet.ThumbnailLab' -or $doc.Package.Identity.Publisher -ne $subject){throw 'Unexpected test identity'}
$handler=$doc.SelectNodes('//*[local-name()="ThumbnailHandler"]')
$types=$doc.SelectNodes('//*[local-name()="FileType"]')
if ($handler.Count -ne 1 -or $handler[0].ParentNode.SupportedFileTypes.InnerText -ne '.stl' -or
    $types.Count -ne 8 -or @($types|Where-Object InnerText -eq '.stl').Count -ne 1){throw 'Incorrect STL scope'}
Set-Content "$stage/AppxManifest.xml" $xml -Encoding utf8NoBOM -NoNewline
Invoke-LabSdk MakeAppx pack /d $stage /p $package
# Disposable test identity. Never persist the key in a certificate store or
# trust it on the host. Keep this package separate from the Store output.
$rsa=[Security.Cryptography.RSA]::Create(2048)
$pfx=Join-Path $work 'temporary.pfx'
try{
    $request=[Security.Cryptography.X509Certificates.CertificateRequest]::new($subject,$rsa,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)
    $oids=[Security.Cryptography.OidCollection]::new()
    [void]$oids.Add([Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.3'))
    $request.CertificateExtensions.Add([Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]::new($oids,$true))
    $cert=$request.CreateSelfSigned([DateTimeOffset]::UtcNow.AddMinutes(-2),[DateTimeOffset]::UtcNow.AddDays(1))
    [IO.File]::WriteAllBytes($pfx,$cert.Export([Security.Cryptography.X509Certificates.X509ContentType]::Pfx))
    Invoke-LabSdk signtool sign /fd SHA256 /f $pfx $package
}finally{
    if(Test-Path -LiteralPath $pfx){Remove-Item -LiteralPath $pfx}
    if($cert){$cert.Dispose()}
    $rsa.Dispose()
}
Invoke-LabSdk MakeAppx unpack /p $package /d "$work/check"
foreach($name in 'Facet.exe','facet_thumbnail.dll','AppxManifest.xml'){
    if((Get-FileHash "$stage/$name").Hash -ne (Get-FileHash "$work/check/$name").Hash){throw "Readback failed for $name"}
}
"Test package $package. No system registration performed."
