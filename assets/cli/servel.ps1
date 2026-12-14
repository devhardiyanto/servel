<#
.SYNOPSIS
  kova — Kova CLI for WSL containers (wslc). Installed by the Windows installer.

.DESCRIPTION
  Mengelola service yang sama dengan aplikasi Kova (definisi dari services.json bawaan
  aplikasi) lewat wslc.exe. Container yang dibuat CLI dicatat di state yang sama dengan
  aplikasi (%APPDATA%\com.devhardiyanto.servel\wslc-state.json), jadi aplikasi dan CLI
  bisa dipakai bergantian.

  Kompatibel dengan Windows PowerShell 5.1 dan PowerShell 7+.

.EXAMPLE
  kova preflight               # check prerequisites; changes nothing
  kova up                      # start the services selected in the app (or all if none are selected)
  kova up mysql postgres       # only some
  kova down                    # stop every servel_* container
  kova status
  kova logs mysql -f
  kova shell postgres
  kova restore mysql D:\backup\dump.sql
#>
param(
    [Parameter(Position = 0)]
    [string]$Command = 'help',

    [Parameter(Position = 1, ValueFromRemainingArguments = $true)]
    [string[]]$Rest = @()
)

$ErrorActionPreference = 'Stop'

# Perintah lama `servel` (alias selama v3.x): shim-nya memasang KOVA_CLI_ALIAS.
if ($env:KOVA_CLI_ALIAS -eq 'servel') {
    [Console]::Error.WriteLine("[kova] 'servel' is now 'kova'. The servel command keeps working until v4.0.")
}
Set-StrictMode -Version 2.0

# ---------------------------------------------------------------------------
# Lokasi
# ---------------------------------------------------------------------------
$AppId        = 'com.devhardiyanto.servel'
$AppConfigDir = Join-Path $env:APPDATA $AppId
$StatePath    = Join-Path $AppConfigDir 'wslc-state.json'
$ConfigPath   = Join-Path $AppConfigDir 'config.json'
$ControlPath  = Join-Path $AppConfigDir 'control.json'

# Layout instalasi: <INSTDIR>\cli\servel.ps1 + <INSTDIR>\services\services.json.
# Layout repo (assets\cli + assets\services) identik, jadi satu path cukup.
$ServicesJson = [System.IO.Path]::GetFullPath([System.IO.Path]::Combine($PSScriptRoot, '..', 'services', 'services.json'))
if (-not (Test-Path $ServicesJson)) { $ServicesJson = $null }

# ---------------------------------------------------------------------------
# Output
# ---------------------------------------------------------------------------
function Write-Step([string]$Msg) { Write-Host "[kova] $Msg" -ForegroundColor Cyan }
function Write-Warn([string]$Msg) { Write-Host "[kova] $Msg" -ForegroundColor Yellow }
function Write-Fail([string]$Msg) { Write-Host "[kova] $Msg" -ForegroundColor Red }

. "$PSScriptRoot\wslc.ps1"
. "$PSScriptRoot\services.ps1"

# ---------------------------------------------------------------------------
# mise (v1.9) — logika sama dengan src-tauri/src/mise.rs
# ---------------------------------------------------------------------------
function Get-MiseGlobalRoots {
    $roots = @()
    foreach ($v in @($env:MISE_GLOBAL_CONFIG_FILE, $env:MISE_CONFIG_DIR)) { if ($v) { $roots += $v } }
    if ($env:XDG_CONFIG_HOME) { $roots += (Join-Path $env:XDG_CONFIG_HOME 'mise') }
    $home_ = if ($env:USERPROFILE) { $env:USERPROFILE } else { $HOME }
    if ($home_) {
        $roots += (Join-Path (Join-Path $home_ '.config') 'mise')
        $roots += (Join-Path $home_ '.tool-versions')
    }
    return @($roots | ForEach-Object { $_.Replace('\', '/').TrimEnd('/').ToLowerInvariant() })
}

function Test-MiseGlobalSource([string]$Path) {
    if (-not $Path) { return $false }
    $p = $Path.Replace('\', '/').TrimEnd('/').ToLowerInvariant()
    foreach ($r in (Get-MiseGlobalRoots)) {
        if ($p -eq $r -or $p.StartsWith("$r/")) { return $true }
    }
    return $false
}

function Invoke-Use([string[]]$ArgsIn) {
    if (-not (Get-Command mise -ErrorAction SilentlyContinue)) { throw 'mise not found on PATH.' }
    $global = $false
    $pos = @()
    foreach ($a in $ArgsIn) {
        if ($a -in '-g', '--global') { $global = $true } else { $pos += $a }
    }
    # Terima juga bentuk mise: `kova use php@8.4` (v2.11).
    if ($pos.Count -eq 1 -and $pos[0] -match '^([^@]+)@(.+)$') { $pos = @($Matches[1], $Matches[2]) }
    if ($pos.Count -ne 2) { throw 'usage: kova use <tool>@<version> [--global]  (or: kova use <tool> <version>)' }
    $tool = $pos[0]; $version = $pos[1]
    if ($tool -notmatch '^[a-z0-9][a-z0-9_-]*$') { throw "tool '$tool' is not valid" }
    if ($version -notmatch '^\d+(\.\d+){0,2}$') { throw "version '$version' is not valid (examples: 8.3, 22, 22.23.3)" }
    $spec = "$tool@$version"

    if ($global) {
        Write-Step "mise use -g $spec"
        exit (Invoke-NativeLive 'mise' @('use', '-g', $spec))
    }

    # Tulis ke config yang memang berlaku untuk folder ini (bisa di folder induk).
    $target = $null
    $cur = $null
    # EAP Continue: di PowerShell 5.1 baris stderr mise (mis. WARN update) bisa
    # menjadi error terminating walau di-redirect, lalu target jatuh diam-diam
    # ke folder saat ini.
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { $json = (& mise ls --current --json 2>$null | Out-String) } finally { $ErrorActionPreference = $prevEap }
    if ($LASTEXITCODE -ne 0) { throw "mise ls --current failed (exit $LASTEXITCODE). Run 'mise ls --current' for details (for example the config is not trusted yet)." }
    try { $cur = $json | ConvertFrom-Json } catch { throw "could not read the mise output: $($_.Exception.Message)" }
    if ($cur) {
        $projectSources = @()
        foreach ($prop in $cur.PSObject.Properties) {
            foreach ($e in @($prop.Value)) {
                $src = $null
                if ($e.PSObject.Properties.Name -contains 'source' -and $e.source) { $src = [string]$e.source.path }
                if ($src -and -not (Test-MiseGlobalSource $src)) {
                    if ($prop.Name -eq $tool) { $target = $src }
                    $projectSources += $src
                }
            }
        }
        if (-not $target -and $projectSources.Count -gt 0) {
            $target = $projectSources | Sort-Object Length -Descending | Select-Object -First 1
        }
    }
    if (-not $target) { $target = Join-Path (Get-Location) 'mise.toml' }
    Write-Step "mise use --path $target $spec"
    exit (Invoke-NativeLive 'mise' @('use', '--path', $target, $spec))
}

function Invoke-NativeLive([string]$Exe, [string[]]$A) {
    $native = ConvertTo-NativeArgs $A
    & $Exe @native
    return $LASTEXITCODE
}

function Invoke-Projects {
    if (-not (Test-Path $ConfigPath)) { Write-Step 'no projects yet (the app has not created its config).'; return }
    $cfg = Get-Content $ConfigPath -Raw -Encoding UTF8 | ConvertFrom-Json
    $projects = @()
    if ($cfg.PSObject.Properties.Name -contains 'projects') { $projects = @($cfg.projects) }
    if ($projects.Count -eq 0) { Write-Step 'no projects yet. Add one in Kova → Settings → Projects.'; return }
    $active = if ($cfg.PSObject.Properties.Name -contains 'activeProjectId') { $cfg.activeProjectId } else { $null }
    $profiles = @{}
    if ($cfg.PSObject.Properties.Name -contains 'profiles') { foreach ($p in @($cfg.profiles)) { $profiles[$p.id] = $p.name } }
    $projects | ForEach-Object {
        $pid_ = if ($_.PSObject.Properties.Name -contains 'profileId') { $_.profileId } else { $null }
        [pscustomobject]@{
            ' '     = if ($_.id -eq $active) { '*' } else { '' }
            PROJECT = $_.name
            PATH    = $_.path
            PROFILE = if ($pid_ -and $profiles.ContainsKey($pid_)) { $profiles[$pid_] } else { '' }
            URL     = if (($_.PSObject.Properties.Name -contains 'port') -and ([int]$_.port -gt 0)) { "http://localhost:$($_.port)" } else { '' }
        }
    } | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
}

# Kirim satu perintah ke aplikasi Kova yang sedang berjalan (kanal kontrol
# lokal, lihat src-tauri/src/control.rs). Mengembalikan objek { ok, message,
# projects }, atau $null bila aplikasi tidak berjalan.
function Send-Control([string]$Request) {
    if (-not (Test-Path $ControlPath)) { return $null }
    try { $info = Get-Content $ControlPath -Raw -Encoding UTF8 | ConvertFrom-Json } catch { return $null }
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        # control.json bisa tertinggal dari sesi yang mati paksa: gagal konek = aplikasi tidak berjalan.
        try { $client.Connect([System.Net.IPAddress]::Loopback, [int]$info.port) } catch { return $null }
        $stream = $client.GetStream()
        $stream.ReadTimeout = 120000
        $bytes = [System.Text.Encoding]::UTF8.GetBytes("$($info.token) $Request`n")
        $stream.Write($bytes, 0, $bytes.Length)
        $reader = New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8)
        $line = $reader.ReadLine()
        if (-not $line) { return $null }
        return ($line | ConvertFrom-Json)
    } finally {
        $client.Close()
    }
}

function Show-ProjectStates($Projects) {
    @($Projects) | ForEach-Object {
        [pscustomobject]@{
            PROJECT = $_.name
            STATE   = if ($_.state -eq 'exited' -and $null -ne $_.exitCode) { "exited ($($_.exitCode))" } else { $_.state }
            URL     = if ([int]$_.port -gt 0) { "http://localhost:$($_.port)" } else { '' }
        }
    } | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
}

# kova start|stop|restart <project> dan kova ps
function Invoke-ProjectControl([string]$Action, [string[]]$ArgsIn) {
    $name = (@($ArgsIn) -join ' ').Trim()
    if ($Action -ne 'status' -and -not $name) { throw "give the project name: kova $Action <project>" }
    $res = Send-Control ("$Action $name".Trim())
    if ($null -eq $res) {
        throw 'the Kova app is not running. Open Kova first; project dev servers are run by the app.'
    }
    if (-not $res.ok) { throw $res.message }
    if ($res.message) { Write-Step $res.message }
    if (@($res.projects).Count -gt 0) { Show-ProjectStates $res.projects }
    elseif ($Action -eq 'status') { Write-Step 'no project has a dev server command yet.' }
}

function Invoke-Preflight {
    Assert-Wslc
    Write-Step 'wsl --version:'
    $env:WSL_UTF8 = '1'
    wsl --version | Select-Object -First 2 | ForEach-Object { Write-Host "  $_" }
    Write-Step 'wslc version:'
    wslc --version | ForEach-Object { Write-Host "  $_" }
    Warn-IfElevated
    Write-Step "services.json: $ServicesJson"
    foreach ($d in Get-Defs) {
        foreach ($p in @($d.ports)) {
            $hp = [int]$p.host
            $busy = $false
            try {
                $l = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, $hp)
                $l.Start(); $l.Stop()
            } catch { $busy = $true }
            if ($busy) { Write-Warn "port $hp ($($d.id)) is in use (expected if that service is already running)." }
        }
    }
    if (Get-Command docker -ErrorAction SilentlyContinue) {
        Write-Warn 'docker.exe is still on PATH. Kova (Auto) will use Docker; choose "WSL containers" in Settings if needed.'
    }
}

function Show-Help {
    @'
kova — manage Kova services through WSL containers (wslc)

  kova preflight                 check wslc, WSL version, elevation, ports
  kova list                      list the available services
  kova up [service...]           start (default: the last selection in the app)
  kova down [service...]         stop (default: every servel_*)
  kova status                    status of every service
  kova logs <service> [-f] [-n N]
  kova shell <service> [cmd...]  shell or command inside the container
  kova restore <mysql|postgres> <file.sql | folder>
  kova use <tool>@<version> [--global]
                                   change the version through mise in this folder (or globally),
                                   e.g. kova use php@8.4 (kova use php 8.4 also works)
  kova projects                  list the projects from the Kova app
  kova start <project>           start the project's dev server (the Kova app must be open)
  kova stop <project>            stop the project's dev server
  kova restart <project>         stop, then start again
  kova ps                        dev server status of every project
  kova service <up|down|status|list|logs|shell> ...
                                   same as the service commands above

Service definitions are the same as in the Kova app; use the app and the CLI interchangeably.
'@ | Write-Host
}

# ---------------------------------------------------------------------------
# Dispatch
# ---------------------------------------------------------------------------
try {
    switch ($Command.ToLowerInvariant()) {
        { $_ -in 'help', '-h', '--help', '/?' } { Show-Help; break }
        'preflight' { Invoke-Preflight; break }
        'list'      { Invoke-List; break }
        'up'        { Assert-Wslc; Warn-IfElevated; Invoke-Up $Rest; break }
        'down'      { Assert-Wslc; Warn-IfElevated; Invoke-Down $Rest; break }
        'status'    { Assert-Wslc; Warn-IfElevated; Invoke-Status; break }
        'logs'      { Assert-Wslc; Invoke-Logs $Rest; break }
        'shell'     { Assert-Wslc; Invoke-Shell $Rest; break }
        'restore'   { Assert-Wslc; Warn-IfElevated; Invoke-Restore $Rest; break }
        'use'       { Invoke-Use $Rest; break }
        # Alias gaya kata benda (v2.11): kova service up|down|status|list|logs|shell
        'service'   {
            if ($Rest.Count -eq 0) { throw 'usage: kova service <up|down|status|list|logs|shell> [args...]' }
            $sub = $Rest[0].ToLowerInvariant()
            $more = @($Rest | Select-Object -Skip 1)
            switch ($sub) {
                'up'     { Assert-Wslc; Warn-IfElevated; Invoke-Up $more; break }
                'down'   { Assert-Wslc; Warn-IfElevated; Invoke-Down $more; break }
                'status' { Assert-Wslc; Warn-IfElevated; Invoke-Status; break }
                'list'   { Invoke-List; break }
                'logs'   { Assert-Wslc; Invoke-Logs $more; break }
                'shell'  { Assert-Wslc; Invoke-Shell $more; break }
                default  { throw "unknown service command: $sub" }
            }
            break
        }
        'projects'  { Invoke-Projects; break }
        'start'     { Invoke-ProjectControl 'start' $Rest; break }
        'stop'      { Invoke-ProjectControl 'stop' $Rest; break }
        'restart'   { Invoke-ProjectControl 'restart' $Rest; break }
        'ps'        { Invoke-ProjectControl 'status' $Rest; break }
        default     { Write-Fail "unknown command: $Command"; Show-Help; exit 2 }
    }
} catch {
    Write-Fail $_.Exception.Message
    exit 1
}
