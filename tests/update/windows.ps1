# linux.sh, for Windows PowerShell:
#   windows.ps1 <folder with the old release and its key> <folder with the new release>
param([string]$old, [string]$new)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$old = (Resolve-Path $old).Path
$new = (Resolve-Path $new).Path
$file = 'Enbate7-windows-x64.zip'
$bash = "$env:ProgramFiles\Git\bin\bash.exe"
$work = (New-Item -ItemType Directory (Join-Path $env:RUNNER_TEMP 'update')).FullName
$env:ENBATE7_SERVED = (New-Item -ItemType Directory "$work\served").FullName
$env:ENBATE7_RELEASE_KEY = "$old\key.pem"
$programs = "$env:LOCALAPPDATA\Programs"
$program = "$programs\Enbate7\Enbate7.exe"
$logs = "$env:LOCALAPPDATA\oolha\logs"

# Waits up to $seconds for $check.
function Within($seconds, $check) {
  for ($i = 0; $i -lt $seconds; $i++) { if (& $check) { return $true }; Start-Sleep 1 }
  $false
}
function Ask($path, $what) {
  $said = "$work\said.txt"
  Start-Process $path $what -Wait -WindowStyle Hidden -RedirectStandardOutput $said
  "$(Get-Content $said -Raw)".Trim()
}
# Never while the program is being swapped.
function Version { try { ((Ask $program '--version') -split '\s+')[-1] } catch { '' } }
function Running { [bool](Get-Process Enbate7 -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $program }) }
# Its log folder only appears once it has started.
function Refused { try { [bool](Get-ChildItem $logs -Filter *.log | Select-String "can't be trusted" -Quiet) } catch { $false } }
function Clean { -not (Get-ChildItem $programs -Directory -Force -Filter '.Oolha-update-*') }
function Publish { & $bash "$root/tests/update/release.sh" publish @args; if ($LASTEXITCODE) { throw 'It could not be published' } }

try {
  Write-Host '== install the old version'
  New-Item -ItemType Directory "$work\downloads" | Out-Null
  Copy-Item "$old\$file" "$work\downloads"
  $sum = (Get-FileHash "$work\downloads\$file" -Algorithm SHA256).Hash.ToLower()
  Set-Content "$work\downloads\SHA256SUMS" "$sum  $file"
  $server = Start-Process python -ArgumentList '-m', 'http.server', '8765', '--bind', '127.0.0.1', '--directory', "$work\downloads" -PassThru
  Start-Sleep 3
  $env:ENBATE7_DOWNLOADS = 'http://127.0.0.1:8765'
  $env:ENBATE7_NO_OPEN = '1'
  Get-Content -Raw "$root\site\install.ps1" | Invoke-Expression
  $first = Version
  Expand-Archive "$new\$file" "$work\unpacked"
  $latest = ((Ask "$work\unpacked\Enbate7.exe" '--version') -split '\s+')[-1]
  Write-Host "from $first to $latest"

  & $bash "$root/tests/update/release.sh" certificate
  Import-Certificate "$env:ENBATE7_SERVED\server.crt" -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
  $releases = Start-Process python -ArgumentList "$root\tests\update\serve.py" -WorkingDirectory $env:ENBATE7_SERVED -PassThru

  Write-Host '== a release someone else signed'
  & $bash "$root/tests/update/release.sh" key "$work\other.pem"
  Publish 9.9.8 "$new\$file" "$work\other.pem"
  Start-Process $program
  if (-not (Within 60 { Refused })) { throw 'Nothing was refused' }
  if (-not (Running) -or (Version) -ne $first) { throw 'It is not the first version any more' }
  if (-not (Clean)) { throw 'Something of the refused release was unpacked' }

  Write-Host "== a release that can't start"
  $opened = "$work\broken-opened"
  New-Item -ItemType Directory "$work\broken" | Out-Null
  Add-Type -OutputType ConsoleApplication -OutputAssembly "$work\broken\Enbate7.exe" -TypeDefinition @"
public static class Broken {
  public static int Main(string[] args) {
    if (args.Length > 0 && args[0] == "--version") { System.Console.WriteLine("enbate7 9.9.7"); return 0; }
    System.IO.File.AppendAllText(@"$opened", "opened");
    return 1;
  }
}
"@
  Compress-Archive "$work\broken\*" "$work\$file"
  Publish 9.9.7 "$work\$file"
  Ask $program 'check-for-updates' | Write-Host
  if (-not (Within 90 { Test-Path $opened })) { throw 'The broken release was never opened' }
  # The first version checks again 10 seconds after it is back.
  Publish $latest "$new\$file"
  if (-not (Within 30 { (Running) -and (Version) -eq $first })) { throw 'The first version did not come back' }

  Write-Host '== the new version'
  if (-not (Within 120 { (Running) -and (Version) -eq $latest })) { throw 'It did not update' }
  if (-not (Within 60 { Clean })) { throw 'The old version was left behind' }
  if (-not (Running) -or (Version) -ne $latest) { throw 'The new version did not stay open' }
  if ((Get-FileHash "$work\unpacked\LICENSE").Hash -ne (Get-FileHash "$programs\Enbate7\LICENSE").Hash) { throw 'The licence is an old one' }
  $key = 'HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall/Enbate7'
  $shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Enbate7.lnk'
  if (-not (Test-Path $shortcut) -or -not (Test-Path $key)) { throw 'The shortcut or the uninstaller is gone' }
  cmd /c (Get-ItemProperty $key).UninstallString
  if ((Test-Path "$programs\Enbate7") -or (Test-Path $shortcut) -or (Test-Path $key) -or -not (Clean)) { throw 'Something was left behind' }
  Write-Host "Updated from $first to $latest"
} catch {
  Get-ChildItem $programs, "$programs\Enbate7" -Force -ErrorAction SilentlyContinue | Format-Table FullName, Length | Out-String | Write-Host
  Get-Process Enbate7 -ErrorAction SilentlyContinue | Format-Table Id, StartTime, Path | Out-String | Write-Host
  Get-ChildItem $logs -Filter *.log -ErrorAction SilentlyContinue | ForEach-Object { Get-Content $_.FullName -Tail 80 }
  throw
} finally {
  $server, $releases | Where-Object { $_ } | ForEach-Object { Stop-Process $_.Id -ErrorAction SilentlyContinue }
}
