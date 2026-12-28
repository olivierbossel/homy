# The Postgres + pgvector runtime archive of the Windows server, as scripts/build-pg-runtime.sh
# makes it for Linux and macOS:
#   scripts/build-pg-runtime.ps1 <target triple> <out.tar.gz>
# It needs Visual Studio's C++ tools: pgvector is compiled.
param([Parameter(Mandatory)][string]$Target, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $true

$pins = @{}
Get-Content "$PSScriptRoot/../deploy/postgres-runtime.env" | Where-Object { $_ -match '^(\w+)=(.*)$' } |
  ForEach-Object { $pins[$Matches[1]] = $Matches[2] }
$expected = $pins["SHA256_" + $Target.Replace("-", "_")]
if (-not $expected) { throw "no pinned checksum for $Target" }
$version = $pins.PG_VERSION

# The tools' environment, for this script only: with it, Rust would take Git's `link` for MSVC's.
if (-not (Get-Command nmake -ErrorAction SilentlyContinue)) {
  $vswhere = "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe"
  $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
  if (-not $vs) { throw "Visual Studio's C++ tools are not installed" }
  cmd /c "`"$vs\VC\Auxiliary\Build\vcvars64.bat`" >nul && set" | Where-Object { $_ -match '^([^=]+)=(.*)$' } |
    ForEach-Object { Set-Item "env:$($Matches[1])" $Matches[2] }
}

$work = Join-Path ([IO.Path]::GetTempPath()) "homy-pg-$PID"
New-Item -ItemType Directory $work | Out-Null
try {
  $name = "postgresql-$version-$Target"
  $url = "https://github.com/theseus-rs/postgresql-binaries/releases/download/$version/$name.tar.gz"
  Write-Host "downloading $url"
  Invoke-WebRequest $url -OutFile "$work/pg.tar.gz"
  $actual = (Get-FileHash "$work/pg.tar.gz" -Algorithm SHA256).Hash.ToLower()
  if ($actual -ne $expected) { throw "checksum mismatch: $actual != $expected" }
  if ($env:GH_TOKEN) { gh attestation verify "$work/pg.tar.gz" --repo theseus-rs/postgresql-binaries }
  # Windows' own tar: the one of Git takes C: for a computer's name.
  $tar = "$env:SystemRoot/System32/tar.exe"
  New-Item -ItemType Directory "$work/x" | Out-Null
  & $tar -C "$work/x" -xzf "$work/pg.tar.gz"
  $pg = "$work/x/$name"

  Write-Host "building pgvector $($pins.PGVECTOR_VERSION)"
  git -c advice.detachedHead=false clone -q --depth 1 --branch $pins.PGVECTOR_VERSION https://github.com/pgvector/pgvector.git "$work/pgvector"
  Push-Location "$work/pgvector"
  # No OPTFLAGS: code that runs on any x64 processor.
  try { nmake /NOLOGO /F Makefile.win "PGROOT=$pg" OPTFLAGS= } finally { Pop-Location }
  Copy-Item "$work/pgvector/vector.dll" "$pg/lib/"
  Copy-Item "$work/pgvector/vector.control" "$pg/share/extension/"
  Copy-Item "$work/pgvector/sql/vector--*.sql" "$pg/share/extension/"

  Write-Host "packing"
  $rt = "$work/runtime"
  New-Item -ItemType Directory "$rt/bin" | Out-Null
  foreach ($b in "postgres", "initdb", "pg_ctl", "pg_dump", "pg_restore", "psql", "pg_upgrade", "pg_controldata", "pg_isready") {
    Copy-Item "$pg/bin/$b.exe" "$rt/bin/"
  }
  # Paths in UTF-8, as Postgres expects them: in Windows' own encoding, a folder with an accent (a
  # person's name) is refused. Windows reads this from the program's manifest (10, version 1903).
  @'
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
    </windowsSettings>
  </application>
</assembly>
'@ | Set-Content "$work/utf8.manifest"
  # Ours replaces the one the compiler made, which said nothing but `asInvoker`.
  $manifest = (Resolve-Path "$work/utf8.manifest").Path
  foreach ($exe in (Get-ChildItem "$rt/bin/*.exe").FullName) {
    mt.exe -nologo -manifest $manifest "-outputresource:$exe;#1"
    if (-not [IO.File]::ReadAllText($exe).Contains(">UTF-8</activeCodePage>")) { throw "$exe does not use UTF-8" }
  }
  # The libraries these programs use are beside them.
  Copy-Item "$pg/bin/*.dll" "$rt/bin/" -Exclude "python*.dll"
  Copy-Item -Recurse "$pg/lib" "$rt/lib"
  # Import libraries and debug files, only to compile against; PL/Python, Perl and Tcl aren't used.
  Get-ChildItem -Recurse "$rt/lib" -Include *.lib, *.pdb, *plpython*, *plperl*, *pltcl* | Remove-Item -Force
  Remove-Item -Recurse -Force "$rt/lib/pkgconfig", "$rt/lib/pgxs", "$rt/lib/bitcode" -ErrorAction SilentlyContinue
  Copy-Item -Recurse "$pg/share" "$rt/share"
  Remove-Item -Recurse -Force "$rt/share/doc", "$rt/share/man" -ErrorAction SilentlyContinue
  $license = @("$pg/LICENSE", "$pg/COPYRIGHT") | Where-Object { Test-Path $_ } | Select-Object -First 1
  if (-not $license) { throw "Postgres's license is not in its archive" }
  Copy-Item $license "$rt/POSTGRES-LICENSE"
  Copy-Item "$work/pgvector/LICENSE" "$rt/PGVECTOR-LICENSE"
  "postgres $version", "pgvector $($pins.PGVECTOR_VERSION)", "target $Target" | Set-Content "$rt/VERSION"
  & $tar -C $rt -czf $Out .
  Write-Host "wrote $Out ($([math]::Round((Get-Item $Out).Length / 1MB)) MB)"
} finally {
  Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
