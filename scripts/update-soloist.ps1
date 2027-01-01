# Keeps Spotify's Soloist player current. Builds expire 90 days after their build date,
# so this checks weekly. Downloads only from Spotify's own address.
#   update-soloist.ps1            download and swap in a newer build if there is one
#   update-soloist.ps1 -Install   also run it every week from Task Scheduler
# lucid carries this file inside its exe and writes it next to the engine (src/engine.rs).
# Plain ASCII only: Windows PowerShell 5.1 misreads anything else.
param([switch]$Install)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # PowerShell 5.1 downloads crawl with the bar on
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$url   = 'https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip'
$dir   = Join-Path $env:LOCALAPPDATA 'Programs\Soloist'
$next  = "$dir.next"
$prev  = "$dir.prev"
$exe   = Join-Path $dir 'soloist.exe'
# Logs, and the locks shared with lucid. It was called Needle at first, and a folder from then stays in use (src/lib.rs).
$home2 = Join-Path $env:LOCALAPPDATA 'Needle'
if (-not (Test-Path $home2 -PathType Container)) { $home2 = Join-Path $env:LOCALAPPDATA 'lucid' }
$log   = Join-Path $home2 'engine-update.log'
New-Item -ItemType Directory -Force $home2 | Out-Null
function Log($m) {
    if ((Test-Path $log) -and (Get-Item $log).Length -gt 64KB) { Set-Content $log (Get-Content $log -Tail 100) }
    Add-Content $log ('{0:yyyy-MM-dd HH:mm}  {1}' -f (Get-Date), $m)
    Write-Host $m
}

# A file only one program can have open. Windows lets go of it when that program ends, however it ends.
function Hold($name, $minutes, $why) {
    $until = (Get-Date).AddMinutes($minutes)
    while ($true) {
        try { return [IO.File]::Open((Join-Path $home2 $name), 'OpenOrCreate', 'ReadWrite', 'None') } catch { }
        if ((Get-Date) -ge $until) { throw $why }
        Start-Sleep -Milliseconds 500
    }
}
function Move-Folder($from, $to) {
    for ($i = 0; ; $i++) {
        try { [IO.Directory]::Move($from, $to); return } catch { if ($i -ge 20) { throw } }
        Start-Sleep -Milliseconds 500
    }
}
function Remove-Folder($path) { if (Test-Path $path) { Remove-Item $path -Recurse -Force } }
function Same-File($a, $b) { (Test-Path $a) -and (Get-FileHash $a).Hash -eq (Get-FileHash $b).Hash }
function Check-Signer($file, $who) {
    $got = Get-AuthenticodeSignature $file.FullName
    if ($got.Status -ne 'Valid') { throw "the signature of $($file.Name) is not valid ($($got.Status))" }
    if ($got.SignerCertificate.Subject -cnotmatch ('(^|, )O=({0})(,|$)' -f $who)) { throw "$($file.Name) is signed by somebody else ($($got.SignerCertificate.Subject))" }
}

# Puts back what a power cut in the middle of a swap left aside.
function Repair {
    if (-not (Test-Path $exe) -and (Test-Path (Join-Path $prev 'soloist.exe'))) {
        Remove-Folder $dir
        Move-Folder $prev $dir
        Log 'put the previous engine back'
    }
    # The same for lucid itself: src/swap.rs can need a moment without its exe.
    foreach ($place in 'Programs\Needle\needle', 'Programs\lucid\lucid') {
        $app = Join-Path $env:LOCALAPPDATA $place
        if (-not (Test-Path "$app.exe") -and (Test-Path "$app.old")) {
            Start-Sleep 5
            if (-not (Test-Path "$app.exe")) { [IO.File]::Move("$app.old", "$app.exe"); Log 'put the previous lucid back' }
        }
    }
}

function Swap-In($from) {
    Get-Process soloist -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object {
        Stop-Process $_ -Force -ErrorAction SilentlyContinue
        $_.WaitForExit(10000) | Out-Null
    }
    Remove-Folder $next
    Remove-Folder $prev
    New-Item -ItemType Directory $next | Out-Null
    Copy-Item (Join-Path $from '*') $next -Recurse
    $self = Join-Path $dir 'update-soloist.ps1'
    if (Test-Path $self) { Copy-Item $self $next }
    if (Test-Path $dir) {
        try { Move-Folder $dir $prev } catch {
            # Something keeps the folder open. The engine is stopped, so its files can still be replaced.
            Copy-Item (Join-Path $next '*') $dir -Recurse -Force
            Remove-Folder $next
            return
        }
    }
    try { Move-Folder $next $dir } catch {
        if (Test-Path $prev) { Move-Folder $prev $dir }
        throw
    }
    Remove-Item $prev -Recurse -Force -ErrorAction SilentlyContinue
}

$ok = $true
$lock = $null
$quiet = $null
$tmp = Join-Path $env:TEMP ('soloist-' + [guid]::NewGuid().ToString('N'))
try {
    $lock = Hold 'engine.lock' 10 'another update is running'
    Repair
    $lock.Close()
    New-Item -ItemType Directory $tmp | Out-Null
    Invoke-WebRequest $url -OutFile "$tmp\soloist.zip" -UseBasicParsing -TimeoutSec 120
    Expand-Archive "$tmp\soloist.zip" "$tmp\out"
    $new = Get-ChildItem "$tmp\out" -Recurse -Filter soloist.exe | Select-Object -First 1
    if (-not $new) { throw 'no soloist.exe in the download' }
    if (Same-File $exe $new.FullName) {
        Log 'already current'
    } else {
        # Checked before it runs for the first time: it has to come from Spotify, whatever the download says.
        Check-Signer $new 'Spotify AB'
        # Windows loads libraries from the same folder along with it.
        Get-ChildItem $new.DirectoryName -Recurse -Include *.dll, *.exe | ForEach-Object { Check-Signer $_ 'Spotify AB|Microsoft Corporation' }
        # A broken or expired download must not replace a working player.
        $version = & $new.FullName --version
        if ($LASTEXITCODE -ne 0) { throw "new build fails to start (exit $LASTEXITCODE)" }
        # lucid holds this one while it plays. Held here too, until the new engine is in.
        $quiet = Hold 'playing.lock' 480 'postponed: music was playing'
        $lock = Hold 'engine.lock' 10 'the engine is busy starting'
        # After a long wait, somebody else may have been faster.
        if (Same-File $exe $new.FullName) {
            Log 'already current'
        } else {
            Swap-In $new.DirectoryName
            Log "updated: $($version -join ' ')"
        }
    }
} catch {
    Log "failed: $($_.Exception.Message)"
    $ok = $false
} finally {
    if ($lock) { $lock.Close() }
    if ($quiet) { $quiet.Close() }
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($Install) {
    $self = Join-Path $dir 'update-soloist.ps1'
    New-Item -ItemType Directory -Force $dir | Out-Null
    if ($PSCommandPath -ne $self) { Copy-Item $PSCommandPath $self -Force }
    $action = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$self`""
    $when = New-ScheduledTaskTrigger -Weekly -DaysOfWeek Sunday -At 12pm
    $opts = New-ScheduledTaskSettingsSet -StartWhenAvailable
    Register-ScheduledTask -TaskName 'Soloist update' -Action $action -Trigger $when -Settings $opts -Force | Out-Null
    Log 'weekly check scheduled'
}
if (-not $ok) { exit 1 }
