param(
    [Parameter(Mandatory)][string]$Source,
    [Parameter(Mandatory)][string]$Destination,
    [Parameter(Mandatory)][ValidateSet('26.3','26.4')][string]$GameVersion,
    [Parameter(Mandatory)][string]$Windres
)
$ErrorActionPreference = 'Stop'
$sourceFile = Get-Item -LiteralPath $Source
$stampPath = "$Destination.brand.json"
$key = "$($sourceFile.Length):$($sourceFile.LastWriteTimeUtc.Ticks):${GameVersion}:1.0.0"
if (Test-Path -LiteralPath $Destination) { throw 'Refusing to replace an existing branded native candidate.' }
if ((Get-AuthenticodeSignature -LiteralPath $Source).Status -ne 'NotSigned') { throw 'Branding expects an unsigned development client; the supplied binary has a signature or cannot be checked.' }
$windresPath = (Get-Item -LiteralPath $Windres).FullName
$private = Join-Path ([IO.Path]::GetFullPath((Split-Path $Destination))) 'branding'
New-Item -ItemType Directory -Path $private -Force | Out-Null
$resource = Join-Path $private 'skyline-game.res'
$rc = Join-Path $private 'skyline-game.rc'
$resourceText=@"
#include <winver.h>
// Preserve the native game's existing grass-block icon. The Skyline S belongs
// to the launcher, not the game window/taskbar.
1 VERSIONINFO
FILEVERSION 1,0,0,0
PRODUCTVERSION 1,0,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0
FILEOS 0x40004L
FILETYPE 1
FILESUBTYPE 0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "CompanyName", "Skyline project team\0"
   VALUE "FileDescription", "Skyline Client\0"
   VALUE "FileVersion", "1.0.0\0"
   VALUE "InternalName", "Skyline-Client\0"
   VALUE "OriginalFilename", "Skyline-Client.exe\0"
   VALUE "ProductName", "Skyline for Minecraft $GameVersion\0"
   VALUE "ProductVersion", "1.0.0\0"
   VALUE "LegalCopyright", "Skyline contributors; includes work by Horizon contributors. See bundled licenses.\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"@
[IO.File]::WriteAllText($rc,$resourceText,[Text.UTF8Encoding]::new($false))
Push-Location $private
try {
    & $windresPath $rc -O res -o $resource
    if ($LASTEXITCODE -ne 0) { throw 'Skyline game resource compilation failed.' }
} finally { Pop-Location }
if (-not ('SkylineResources' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
public static class SkylineResources {
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr BeginUpdateResource(string path,bool delete);
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool UpdateResource(IntPtr handle,IntPtr type,IntPtr name,ushort language,byte[] bytes,uint length);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool EndUpdateResource(IntPtr handle,bool discard);
 static IntPtr ReadId(BinaryReader reader) {
  ushort first=reader.ReadUInt16();
  if(first==0xffff)return new IntPtr(reader.ReadUInt16());
  string text="";while(first!=0){text+=(char)first;first=reader.ReadUInt16();}
  if(text.Length==0)return IntPtr.Zero;
  throw new InvalidDataException("Only numeric Skyline resources are expected.");
 }
 public static void Apply(string target,string resource) {
  IntPtr update=BeginUpdateResource(target,false);
  if(update==IntPtr.Zero)throw new System.ComponentModel.Win32Exception();
  bool complete=false;
  try {
   // The development builds and Skyline use the English version resource ID 1.
   using(var reader=new BinaryReader(File.OpenRead(resource))) {
    while(reader.BaseStream.Position<reader.BaseStream.Length) {
     long start=reader.BaseStream.Position;
     uint length=reader.ReadUInt32(),header=reader.ReadUInt32();
     IntPtr type=ReadId(reader),name=ReadId(reader);
     reader.BaseStream.Position=(reader.BaseStream.Position+3)&~3L;
     reader.ReadUInt32();reader.ReadUInt16();ushort language=reader.ReadUInt16();
     reader.BaseStream.Position=start+header;
     byte[] bytes=reader.ReadBytes(checked((int)length));
     if(length>0 && !UpdateResource(update,type,name,language,bytes,length))throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(),"Update Skyline resource");
     reader.BaseStream.Position=(start+header+length+3)&~3L;
    }
   }
   if(!EndUpdateResource(update,false))throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(),"Save Skyline resources");
   complete=true;
  } finally { if(!complete)EndUpdateResource(update,true); }
 }
}
'@
}
New-Item -ItemType Directory -Path (Split-Path $Destination) -Force | Out-Null
Copy-Item -LiteralPath $Source -Destination $Destination -Force
[SkylineResources]::Apply($Destination,$resource)
$description = (Get-Item -LiteralPath $Destination).VersionInfo.FileDescription
if ($description -ne 'Skyline Client') { throw "Windows still reports the wrong application name: $description" }
@{ key=$key; source=$Source; sourceSha256=(Get-FileHash -LiteralPath $Source).Hash; note='Only Windows version resources changed; original game icon and executable code retained.' } | ConvertTo-Json | Set-Content -LiteralPath $stampPath -Encoding utf8
Write-Output "Branded Windows game executable: $Destination"
