# Smoke test of a Windows release binary with its built-in database, as scripts/smoke-binary.sh:
#   scripts/smoke-binary.ps1 <path to homy-server.exe>
# It is run with --managed, as Homy Server runs it: Windows has no SIGTERM.
param([Parameter(Mandatory)][string]$Bin)
$ErrorActionPreference = "Stop"
$bin = (Resolve-Path $Bin).Path
$data = Join-Path ([IO.Path]::GetTempPath()) "homy smoke é $PID" # a space and an accent, as in many user names
New-Item -ItemType Directory $data | Out-Null
$port = 18787
$url = "http://127.0.0.1:$port"
$env:HOMY_CONFIG = ""; $env:HOMY_ALLOW_SIGNUP = "true"; $env:HOMY_MODEL_AUTO_DOWNLOAD = "off"
$options = @("--data-dir", $data, "--port", $port)
Set-Location $data

function Fail($why) {
  Get-Content "$data/server.log", "$data/postgres/log/postgres.log" -Tail 60 -ErrorAction SilentlyContinue | Out-Host
  throw $why
}
function Start-Homy {
  $info = [Diagnostics.ProcessStartInfo]::new($bin)
  foreach ($a in @("serve", "--managed") + $options) { $info.ArgumentList.Add("$a") }
  $info.RedirectStandardInput = $true; $info.RedirectStandardOutput = $true; $info.RedirectStandardError = $true
  $p = [Diagnostics.Process]::new(); $p.StartInfo = $info
  $log = "$data/server.log"
  Register-ObjectEvent $p ErrorDataReceived -MessageData $log -Action {
    if ($EventArgs.Data) { Add-Content $Event.MessageData $EventArgs.Data }
  } | Out-Null
  [void]$p.Start(); $p.BeginErrorReadLine()
  while ($true) {
    $line = $p.StandardOutput.ReadLineAsync()
    if (-not $line.Wait(180000)) { Fail "the server did not start" }
    if ($null -eq $line.Result) { Fail "the server exited" }
    $e = $line.Result | ConvertFrom-Json
    if ($e.event -eq "failed") { Fail "the server refused: $($e.message)" }
    if ($e.event -eq "ready") { break }
  }
  $p
}
function Stop-Homy($p, $how) {
  if ($how -eq "command") { $p.StandardInput.WriteLine('{"command":"stop"}') } else { $p.StandardInput.Close() }
  if (-not $p.WaitForExit(60000)) { Fail "the server did not stop ($how)" }
  if (Test-Path "$data/postgres/data/postmaster.pid") { Fail "Postgres still running after the server stopped" }
}

& $bin version
if ($LASTEXITCODE) { throw "version failed" }
$server = Start-Homy
try {
  if (-not (Test-Path "$data/postgres/data/PG_VERSION")) { Fail "not on the built-in database" }
  if ((Invoke-WebRequest "$url/").Content -notmatch "<!doctype html") { Fail "web app not served" }
  $who = @{ email = "smoke@example.com"; name = "smoke"; password = "correct horse battery"; household_name = "Smoke" }
  Invoke-RestMethod "$url/api/auth/register" -Method Post -ContentType application/json -Body ($who | ConvertTo-Json) | Out-Null
  # One port for the network: the database listens to this computer only.
  $ids = @($server.Id) + @(Get-Process postgres -ErrorAction SilentlyContinue | ForEach-Object Id)
  $open = Get-NetTCPConnection -State Listen | Where-Object { $ids -contains $_.OwningProcess -and $_.LocalAddress -notin "127.0.0.1", "::1" }
  if (@($open | Where-Object LocalPort -ne $port).Count) { $open | Out-Host; Fail "another port is open to the network" }
  & $bin serve @options 2>&1 | Out-Null
  if (-not $LASTEXITCODE) { Fail "a second server started on the same port and folder" }
  & $bin backup "$data/out/backup.tar.gz" @options
  if ($LASTEXITCODE) { Fail "the backup failed" }
  if ((& "$env:SystemRoot/System32/tar.exe" -tzf "$data/out/backup.tar.gz") -notcontains "db.dump") { Fail "no database in the backup" }
  Stop-Homy $server "command"
  $server = Start-Homy
  $in = Invoke-RestMethod "$url/api/auth/login" -Method Post -ContentType application/json -Body (@{ email = $who.email; password = $who.password } | ConvertTo-Json)
  if (-not $in.token) { Fail "the account is gone after a restart" }
  # As when the program that runs it dies.
  Stop-Homy $server "closed"
} finally {
  if (-not $server.HasExited) { $server.Kill($true) }
}
Set-Location $env:TEMP
Remove-Item -Recurse -Force $data
Write-Host "smoke test passed"
