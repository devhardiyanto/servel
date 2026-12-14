# ---------------------------------------------------------------------------
# wslc
# ---------------------------------------------------------------------------
function Assert-Wslc {
    if (-not (Get-Command wslc -ErrorAction SilentlyContinue)) {
        throw 'wslc not found. Run: wsl --update (needs WSL >= 3.0.1), then open a new terminal.'
    }
}

# Windows PowerShell 5.1 dan pwsh < 7.3 ("Legacy") membuang tanda kutip ganda di
# argumen program native. Di mode itu, escape `"` → `\"` supaya wslc menerima apa adanya.
$LegacyArgPassing = $true
$napVar = Get-Variable -Name PSNativeCommandArgumentPassing -ErrorAction SilentlyContinue
if ($napVar -and $napVar.Value -ne 'Legacy') { $LegacyArgPassing = $false }

function ConvertTo-NativeArgs([string[]]$A) {
    if (-not $LegacyArgPassing) { return ,$A }
    return ,[string[]]@($A | ForEach-Object { $_ -replace '"', '\"' })
}

# Jalankan wslc, tangkap output (stdout+stderr sebagai string). Error transien
# WSLC (sesi dipakai proses lain, mis. aplikasi Kova yang sedang polling)
# di-retry. Return @{ Ok; Code; Out }.
function Invoke-Wslc([string[]]$WslcArgs, [int]$Attempts = 4) {
    for ($i = 1; $i -le $Attempts; $i++) {
        $prev = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            $native = ConvertTo-NativeArgs $WslcArgs
            $out = (& wslc @native 2>&1 | ForEach-Object { "$_" }) -join "`n"
            $code = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $prev
        }
        if ($code -eq 0) { return @{ Ok = $true; Code = 0; Out = $out } }
        $transient = $out -match 'ERROR_SHARING_VIOLATION|ERROR_ALREADY_EXISTS'
        if (-not $transient -or $i -eq $Attempts) { return @{ Ok = $false; Code = $code; Out = $out } }
        Start-Sleep -Milliseconds 1500
    }
}

# Jalankan wslc dengan output langsung ke terminal (pull progress, logs -f, shell).
function Invoke-WslcLive([string[]]$WslcArgs) {
    $native = ConvertTo-NativeArgs $WslcArgs
    & wslc @native
    return $LASTEXITCODE
}

# `wslc container list --all --format json` → NDJSON bergaya Docker (terverifikasi WSL 3.0.5).
function Get-Containers {
    $r = Invoke-Wslc @('container', 'list', '--all', '--format', 'json')
    if (-not $r.Ok) { throw "wslc container list failed: $($r.Out)" }
    $list = @()
    foreach ($line in ($r.Out -split "`n")) {
        $t = $line.Trim()
        if (-not $t) { continue }
        $items = @()
        try { $items = @($t | ConvertFrom-Json) } catch { continue }
        foreach ($o in $items) {
            $name = $null
            foreach ($k in 'Names', 'Name') {
                if ($o.PSObject.Properties.Name -contains $k -and $o.$k) { $name = [string](@($o.$k)[0]); break }
            }
            if (-not $name) { continue }
            $name = $name.TrimStart('/')
            $state = ''
            if ($o.PSObject.Properties.Name -contains 'State') {
                $s = $o.State
                if ($s -is [string]) { $state = $s.ToLowerInvariant() }
                elseif ($s -is [int] -or $s -is [long]) { $state = @{ 1 = 'created'; 2 = 'running'; 3 = 'exited' }[[int]$s] }
            }
            $status = ''
            if ($o.PSObject.Properties.Name -contains 'Status') { $status = [string]$o.Status }
            if (-not $state) { $state = if ($status -match '^(?i)up') { 'running' } else { 'exited' } }
            $list += [pscustomobject]@{ Name = $name; State = $state; Status = $status; Running = ($state -eq 'running') }
        }
    }
    return $list
}

function Get-Container([object[]]$All, [string]$Name) {
    return $All | Where-Object { $_.Name -eq $Name } | Select-Object -First 1
}

# ---------------------------------------------------------------------------
# Definisi service (sumber yang sama dengan aplikasi)
# ---------------------------------------------------------------------------
function Get-Defs {
    if (-not $ServicesJson) { throw "services.json not found next to the CLI ($PSScriptRoot). Reinstall Kova." }
    return @(Get-Content $ServicesJson -Raw -Encoding UTF8 | ConvertFrom-Json)
}

function Resolve-Def([object[]]$Defs, [string]$Id) {
    $d = $Defs | Where-Object { $_.id -eq $Id } | Select-Object -First 1
    if (-not $d) { throw "unknown service '$Id'. Choices: $(($Defs | ForEach-Object { $_.id }) -join ', ')" }
    return $d
}

# Pecah string command bergaya shell. HARUS identik dengan `split_command` di
# src-tauri/src/runtime/wslc.rs supaya spec hash CLI = aplikasi.
function Split-Command([string]$InputText) {
    $args_ = New-Object System.Collections.Generic.List[string]
    $cur = New-Object System.Text.StringBuilder
    $inToken = $false
    $quote = [char]0
    $chars = $InputText.ToCharArray()
    $i = 0
    while ($i -lt $chars.Length) {
        $c = $chars[$i]
        $next = if ($i + 1 -lt $chars.Length) { $chars[$i + 1] } else { [char]0 }
        if ($quote -ne [char]0) {
            if ($c -eq $quote) { $quote = [char]0 }
            elseif ($quote -eq [char]"'") { [void]$cur.Append($c) }
            elseif ($c -eq [char]'\' -and ($next -eq [char]'"' -or $next -eq [char]'\')) { [void]$cur.Append($next); $i++ }
            else { [void]$cur.Append($c) }
        } elseif ($c -eq [char]'"' -or $c -eq [char]"'") {
            $quote = $c; $inToken = $true
        } elseif ($c -eq [char]'\') {
            if ($next -ne [char]0) { [void]$cur.Append($next); $i++ }
            $inToken = $true
        } elseif ([char]::IsWhiteSpace($c)) {
            if ($inToken) { $args_.Add($cur.ToString()); [void]$cur.Clear(); $inToken = $false }
        } else {
            [void]$cur.Append($c); $inToken = $true
        }
        $i++
    }
    if ($inToken) { $args_.Add($cur.ToString()) }
    return ,$args_.ToArray()
}

# Argumen `wslc run`. HARUS identik dengan `build_run_args` di wslc.rs.
function Get-RunArgs($Def) {
    $a = New-Object System.Collections.Generic.List[string]
    foreach ($x in @('run', '-d', '--name', $Def.containerName)) { $a.Add($x) }
    foreach ($p in @($Def.ports)) { $a.Add('-p'); $a.Add("127.0.0.1:$($p.host):$($p.container)") }
    if ($Def.PSObject.Properties.Name -contains 'volumes') {
        foreach ($v in @($Def.volumes)) { $a.Add('-v'); $a.Add([string]$v) }
    }
    if ($Def.PSObject.Properties.Name -contains 'environment' -and $Def.environment) {
        # Urutan ordinal (byte), sama dengan BTreeMap di Rust.
        $keys = [string[]]@($Def.environment.PSObject.Properties | ForEach-Object { $_.Name })
        [Array]::Sort($keys, [StringComparer]::Ordinal)
        foreach ($k in $keys) { $a.Add('-e'); $a.Add("$k=$($Def.environment.$k)") }
    }
    $a.Add([string]$Def.image)
    if ($Def.PSObject.Properties.Name -contains 'command' -and $Def.command) {
        foreach ($x in (Split-Command ([string]$Def.command))) { $a.Add($x) }
    }
    return ,$a.ToArray()
}

# Sidik definisi. HARUS identik dengan `spec_hash` di wslc.rs:
# SHA-256 atas setiap argumen UTF-8 diikuti byte 0, ambil 8 byte pertama (hex).
function Get-SpecHash([string[]]$RunArgs) {
    $ms = New-Object System.IO.MemoryStream
    foreach ($x in $RunArgs) {
        $b = [System.Text.Encoding]::UTF8.GetBytes($x)
        $ms.Write($b, 0, $b.Length)
        $ms.WriteByte(0)
    }
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { $h = $sha.ComputeHash($ms.ToArray()) } finally { $sha.Dispose() }
    return (($h[0..7] | ForEach-Object { $_.ToString('x2') }) -join '')
}

function Get-NamedVolume([string]$Spec) {
    if ($Spec -match '^[A-Za-z]:[\\/]') { return $null }
    $name = $Spec.Split(':')[0].Trim()
    if (-not $name -or $name -match '[/\\.]') { return $null }
    return $name
}

# ---------------------------------------------------------------------------
# State bersama aplikasi
# ---------------------------------------------------------------------------
function Read-State {
    $h = @{}
    if (Test-Path $StatePath) {
        try {
            $o = Get-Content $StatePath -Raw -Encoding UTF8 | ConvertFrom-Json
            foreach ($p in $o.PSObject.Properties) { $h[$p.Name] = [string]$p.Value }
        } catch { Write-Warn "could not read wslc-state.json; ignored." }
    }
    return $h
}

function Write-State([hashtable]$State) {
    New-Item -ItemType Directory -Force -Path $AppConfigDir | Out-Null
    $ordered = [ordered]@{}
    foreach ($k in ($State.Keys | Sort-Object)) { $ordered[$k] = $State[$k] }
    $json = ($ordered | ConvertTo-Json)
    if (-not $json) { $json = '{}' }
    $tmp = "$StatePath.tmp"
    [System.IO.File]::WriteAllText($tmp, $json, (New-Object System.Text.UTF8Encoding($false)))
    Move-Item -Force $tmp $StatePath
}

# Pilihan service: argumen > pilihan terakhir di aplikasi > semua.
function Resolve-Targets([object[]]$Defs, [string[]]$Ids) {
    if ($Ids -and $Ids.Count -gt 0) { return @($Ids | ForEach-Object { (Resolve-Def $Defs $_).id }) }
    if (Test-Path $ConfigPath) {
        try {
            $cfg = Get-Content $ConfigPath -Raw -Encoding UTF8 | ConvertFrom-Json
            $sel = @($cfg.selectedServiceIds)
            if ($sel.Count -gt 0) {
                Write-Step "using the services selected in the app: $($sel -join ', ')"
                return $sel
            }
        } catch { }
    }
    return @($Defs | ForEach-Object { $_.id })
}

function Test-Elevated {
    try {
        $id = [Security.Principal.WindowsIdentity]::GetCurrent()
        return ([Security.Principal.WindowsPrincipal]$id).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    } catch { return $false }
}

function Warn-IfElevated {
    if (Test-Elevated) {
        Write-Warn 'this shell is elevated (Administrator). WSL containers sessions are separate per elevation, so containers from a normal shell or the Kova app are not visible here.'
    }
}
