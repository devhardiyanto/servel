# ---------------------------------------------------------------------------
# Perintah
# ---------------------------------------------------------------------------
function Invoke-Up([string[]]$Ids) {
    $defs = Get-Defs
    $targets = Resolve-Targets $defs $Ids
    $all = Get-Containers
    $state = Read-State
    $volumes = $null
    $failed = @()

    foreach ($id in $targets) {
        try {
            $d = Resolve-Def $defs $id
            $name = [string]$d.containerName
            $runArgs = Get-RunArgs $d
            $desired = Get-SpecHash $runArgs
            $existing = Get-Container $all $name
            $recorded = $state[$name]

            if ($existing -and -not $recorded) {
                Write-Step "$name already exists (created outside Kova); using it as it is"
            }
            $upToDate = (-not $recorded) -or ($recorded -eq $desired)

            if ($existing -and $upToDate) {
                if ($existing.Running) { Write-Step "$name is already running"; continue }
                Write-Step "start $name"
                $r = Invoke-Wslc @('start', $name)
                if (-not $r.Ok) { throw $r.Out }
                continue
            }

            if ($existing) {
                Write-Step "the definition of $name changed; recreating the container (volume data is kept)"
                $r = Invoke-Wslc @('remove', '-f', $name)
                if (-not $r.Ok) { throw $r.Out }
                $state.Remove($name)
            }

            if ($null -eq $volumes) {
                $vr = Invoke-Wslc @('volume', 'list', '--format', 'json')
                $volumes = @()
                if ($vr.Ok) {
                    foreach ($line in ($vr.Out -split "`n")) {
                        try { foreach ($o in @($line.Trim() | ConvertFrom-Json)) { if ($o.Name) { $volumes += [string]$o.Name } } } catch { }
                    }
                }
            }
            if ($d.PSObject.Properties.Name -contains 'volumes') {
                foreach ($v in @($d.volumes)) {
                    $vol = Get-NamedVolume ([string]$v)
                    if ($vol -and ($volumes -notcontains $vol)) {
                        $vc = Invoke-Wslc @('volume', 'create', $vol)
                        if ($vc.Ok) { Write-Step "volume $vol created" }
                        $volumes += $vol
                    }
                }
            }

            # Pull terpisah supaya progress terlihat; lewati bila image sudah ada.
            $img = [string]$d.image
            $has = Invoke-Wslc @('image', 'inspect', $img) 1
            if (-not $has.Ok) {
                Write-Step "pull $img"
                if ((Invoke-WslcLive @('pull', $img)) -ne 0) { throw "pull $img failed" }
            }

            Write-Step "run $name ($img)"
            $r = Invoke-Wslc $runArgs
            if (-not $r.Ok) { throw $r.Out }
            $state[$name] = $desired
        } catch {
            $failed += $id
            Write-Fail "$id failed: $($_.Exception.Message)"
        } finally {
            Write-State $state
        }
    }

    if ($failed.Count -gt 0) {
        Write-Warn "failed: $($failed -join ', '). Other services keep running; fix the problem, then run 'kova up' again."
        exit 1
    }
}

function Invoke-Down([string[]]$Ids) {
    $defs = Get-Defs
    $all = Get-Containers
    if ($Ids -and $Ids.Count -gt 0) {
        $names = @($Ids | ForEach-Object { (Resolve-Def $defs $_).containerName })
    } else {
        # Urutan terbalik dari services.json, sama seperti aplikasi.
        $order = @($defs | ForEach-Object { $_.containerName })
        $names = @($all | Where-Object { $_.Name -like 'servel_*' } | ForEach-Object { $_.Name } |
            Sort-Object { -1 * [array]::IndexOf($order, $_) })
    }
    foreach ($n in $names) {
        $c = Get-Container $all $n
        if (-not $c -or -not $c.Running) { continue }
        Write-Step "stop $n"
        $r = Invoke-Wslc @('stop', '-t', '30', $n)
        if (-not $r.Ok) { Write-Fail "stop $n failed: $($r.Out)" }
    }
}

function Invoke-Status {
    $defs = Get-Defs
    $all = Get-Containers
    $state = Read-State
    $rows = foreach ($d in $defs) {
        $c = Get-Container $all $d.containerName
        $ports = (@($d.ports) | ForEach-Object { ":$($_.host)" }) -join ' '
        [pscustomobject]@{
            SERVICE = $d.id
            STATE   = if ($c) { $c.State } else { '-' }
            STATUS  = if ($c) { $c.Status } else { 'not created' }
            PORTS   = $ports
            OWNER   = if (-not $c) { '' } elseif ($state.ContainsKey($d.containerName)) { 'kova' } else { 'adopted' }
        }
    }
    $rows | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
}

function Invoke-List {
    Get-Defs | ForEach-Object {
        [pscustomobject]@{
            SERVICE = $_.id
            IMAGE   = $_.image
            PORTS   = (@($_.ports) | ForEach-Object { "$($_.host)->$($_.container)" }) -join ', '
        }
    } | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
}

function Invoke-Logs([string[]]$ArgsIn) {
    $id = $null; $follow = $false; $tail = '100'
    for ($i = 0; $i -lt $ArgsIn.Count; $i++) {
        switch -Regex ($ArgsIn[$i]) {
            '^(-f|--follow)$' { $follow = $true; continue }
            '^(-n|--tail)$'   { $tail = $ArgsIn[$i + 1]; $i++; continue }
            default           { if (-not $id) { $id = $ArgsIn[$i] } }
        }
    }
    if (-not $id) { throw 'usage: kova logs <service> [-f] [-n 100]' }
    $name = (Resolve-Def (Get-Defs) $id).containerName
    $a = @('logs', '--tail', $tail)
    if ($follow) { $a += '-f' }
    exit (Invoke-WslcLive ($a + @($name)))
}

function Invoke-Shell([string[]]$ArgsIn) {
    if (-not $ArgsIn -or $ArgsIn.Count -lt 1) { throw 'usage: kova shell <service> [command...]' }
    $name = (Resolve-Def (Get-Defs) $ArgsIn[0]).containerName
    $cmd = if ($ArgsIn.Count -gt 1) { $ArgsIn[1..($ArgsIn.Count - 1)] } else { @('sh') }
    exit (Invoke-WslcLive (@('exec', '-it', $name) + $cmd))
}

# Kirim file host → /tmp/restore.sql di container.
# Jalur 1: `container cp` ke DIREKTORI /tmp/ (tujuan file baru ditolak wslc), lalu rename.
# Jalur 2: stream byte mentah via redirect cmd.exe (binary-safe, tanpa batas ukuran).
function Send-File([string]$Path, [string]$Name) {
    $leaf = Split-Path $Path -Leaf
    Push-Location (Split-Path $Path)
    try { $r = Invoke-Wslc @('container', 'cp', $leaf, "${Name}:/tmp/") 1 } finally { Pop-Location }
    if ($r.Ok) {
        $mv = Invoke-Wslc @('exec', '-e', "SRC=$leaf", $Name, 'sh', '-c', 'mv -f "/tmp/$SRC" /tmp/restore.sql') 1
        if ($mv.Ok) { return }
    }
    Write-Warn 'container cp failed; falling back to a stream over stdin.'
    # ProcessStartInfo.Arguments (string mentah) ada di .NET Framework maupun .NET 8,
    # jadi tidak bergantung pada aturan quoting PowerShell.
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = (Get-Command wslc).Source
    $psi.Arguments = "exec -i $Name sh -c `"cat > /tmp/restore.sql`""
    $psi.RedirectStandardInput = $true
    $psi.UseShellExecute = $false
    $p = [System.Diagnostics.Process]::Start($psi)
    $fs = [System.IO.File]::OpenRead($Path)
    try { $fs.CopyTo($p.StandardInput.BaseStream) } finally { $fs.Dispose(); $p.StandardInput.Close() }
    $p.WaitForExit()
    if ($p.ExitCode -ne 0) { throw "streaming the file to $Name failed (exit $($p.ExitCode))." }
}

function Invoke-Restore([string[]]$ArgsIn) {
    if (-not $ArgsIn -or $ArgsIn.Count -lt 2) { throw 'usage: kova restore <mysql|postgres> <file.sql | folder of .sql files>' }
    $id = $ArgsIn[0]
    $target = $ArgsIn[1]
    $cmds = @{
        mysql    = 'MYSQL_PWD="${MYSQL_ROOT_PASSWORD:-}" mysql -uroot < /tmp/restore.sql && rm -f /tmp/restore.sql'
        postgres = 'psql -v ON_ERROR_STOP=1 -U "${POSTGRES_USER:-postgres}" -d postgres -f /tmp/restore.sql && rm -f /tmp/restore.sql'
    }
    $ready = @{
        mysql    = 'MYSQL_PWD="${MYSQL_ROOT_PASSWORD:-}" mysqladmin ping -h 127.0.0.1 -uroot --silent'
        postgres = 'pg_isready -h 127.0.0.1 -U "${POSTGRES_USER:-postgres}" -q'
    }
    if (-not $cmds.ContainsKey($id)) { throw "restore works only for: $($cmds.Keys -join ', ')" }
    if (-not (Test-Path $target)) { throw "not found: $target" }
    $files = if ((Get-Item $target).PSIsContainer) { @(Get-ChildItem $target -Filter *.sql -File | Sort-Object Name) } else { @(Get-Item $target) }
    if ($files.Count -eq 0) { throw "no .sql files in $target" }

    Invoke-Up @($id)
    $name = (Resolve-Def (Get-Defs) $id).containerName

    Write-Step "waiting for $name to be ready (up to 120 s)..."
    $ok = $false
    for ($i = 0; $i -lt 60; $i++) {
        if ((Invoke-Wslc @('exec', $name, 'sh', '-c', $ready[$id]) 1).Ok) { $ok = $true; break }
        Start-Sleep -Seconds 2
    }
    if (-not $ok) { throw "$name was not ready within 120 seconds. Check: kova logs $id" }

    foreach ($f in $files) {
        Write-Step "restore $($f.Name) -> $name"
        Send-File $f.FullName $name
        if ((Invoke-WslcLive @('exec', $name, 'sh', '-c', $cmds[$id])) -ne 0) {
            Write-Fail "restore $($f.Name) failed (exit $LASTEXITCODE)."
            exit 1
        }
        Write-Step "finished $($f.Name)"
    }
}
