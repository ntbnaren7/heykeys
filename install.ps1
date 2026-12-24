# HeyKeys for Windows. This installs it, and once installed it is the "heykeys" command:
#
#   irm https://raw.githubusercontent.com/ntbnaren7/heykeys/main/install.ps1 | iex
#
# Everything goes in your own user folder, so it never asks for an administrator. Only installing, "check" and "update"
# use the internet, and only to read this project's releases on GitHub.
# Keep this file plain ASCII, and working in the Windows PowerShell 5.1 that every PC has.

& {
    param($Installed, [string]$Command, [string]$Option)
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # Drawing the progress bar makes downloads many times slower.

    $releases = if ($env:HEYKEYS_RELEASES) { $env:HEYKEYS_RELEASES } else { 'https://github.com/ntbnaren7/heykeys/releases' }
    $folder = Join-Path $env:LOCALAPPDATA 'Programs\HeyKeys'
    $exe = Join-Path $folder 'HeyKeys.exe'
    $bin = Join-Path $folder 'bin'
    $data = Join-Path $env:LOCALAPPDATA 'HeyKeys'
    $shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'HeyKeys.lnk'
    $current = 'HKCU:\Software\Microsoft\Windows\CurrentVersion'
    $listed = "$current\Uninstall\HeyKeys"

    function Get-Installed { if (Test-Path -LiteralPath $exe) { (Get-Item -LiteralPath $exe).VersionInfo.ProductVersion } }

    function Get-Fresh($Address, $Path) {
        try { Invoke-WebRequest -UseBasicParsing -Uri $Address -OutFile $Path }
        catch { throw "Could not download $Address. Check your connection and try again. ($($_.Exception.Message))" }
    }

    function Get-Latest {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        $file = [IO.Path]::GetTempFileName()
        try {
            Get-Fresh "$releases/latest/download/heykeys.json" $file
            $latest = [IO.File]::ReadAllText($file) | ConvertFrom-Json
        } finally { Remove-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue }
        if ("$($latest.version)" -notmatch '^\d+\.\d+\.\d+$') { throw 'The release list could not be read.' }
        $latest
    }

    function Get-Running { @(Get-Process HeyKeys -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) }

    # Asks HeyKeys to quit, so that it saves its settings. Only a copy that ignores that is stopped.
    function Close-App([switch]$All) {
        $running = if ($All) { @(Get-Process HeyKeys -ErrorAction SilentlyContinue) } else { Get-Running }
        if (-not $running) { return $false }
        if (Test-Path -LiteralPath $exe) { Start-Process -FilePath $exe -ArgumentList '--quit' -Wait }
        foreach ($app in $running) { if (-not $app.WaitForExit(4000)) { Stop-Process -InputObject $app -Force; [void]$app.WaitForExit(4000) } }
        $true
    }

    # Changes only our own part of the user's PATH, and leaves any %VARIABLES% in the rest as they are.
    function Set-OnPath([bool]$On) {
        $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
        try {
            $before = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
            $kept = @($before -split ';' | Where-Object { $_ -and $_.TrimEnd('\') -ne $bin })
            $after = (@($kept) + @(if ($On) { $bin })) -join ';'
            $there = @($before -split ';' | Where-Object { $_.TrimEnd('\') -eq $bin }).Count
            if ($On -and $there -eq 1 -or -not $On -and $there -eq 0) { return }
            $kind = if ($before) { $key.GetValueKind('Path') } else { 'ExpandString' }
            $key.SetValue('Path', $after, $kind)
        } finally { $key.Close() }
        [Environment]::SetEnvironmentVariable('HEYKEYS_CHANGED', $null, 'User') # Tells open programs that PATH changed.
    }

    function Install-App($Latest) {
        [void](New-Item -ItemType Directory -Force $bin)
        $files = 'HeyKeys.exe', 'heykeys.ps1'
        try {
            foreach ($name in $files) {
                $fresh = Join-Path $folder "$name.new"
                Get-Fresh "$releases/download/v$($Latest.version)/$name" $fresh
                if ((Get-FileHash -LiteralPath $fresh -Algorithm SHA256).Hash -ne $Latest.sha256.$name) { throw "$name arrived damaged. Nothing was changed; please try again." }
            }
            $wasOpen = Close-App
            foreach ($name in $files) { Move-Item -LiteralPath (Join-Path $folder "$name.new") -Destination (Join-Path $folder $name) -Force }
        } finally { foreach ($name in $files) { Remove-Item -LiteralPath (Join-Path $folder "$name.new") -Force -ErrorAction SilentlyContinue } }
        # "uninstall" deletes this file while it runs. (goto) makes cmd finish with the file before the rest of the line runs.
        # PowerShell's whole address is there because cmd looks in the current folder first, where anyone could have put one.
        [IO.File]::WriteAllText((Join-Path $bin 'heykeys.cmd'), "@(goto) 2>nul & `"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`" -NoProfile -ExecutionPolicy Bypass -File `"%~dp0..\heykeys.ps1`" %*`r`n")
        Set-OnPath $true
        $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
        $link.TargetPath = $exe
        $link.Description = 'Mechanical keyboard sounds as you type'
        $link.Save()
        [void](New-Item -Path $listed -Force)
        $facts = @{ DisplayName = 'HeyKeys'; DisplayVersion = $Latest.version; DisplayIcon = $exe; Publisher = 'HeyKeys'; InstallLocation = $folder
            UninstallString = "`"$(Join-Path $bin 'heykeys.cmd')`" uninstall"; URLInfoAbout = 'https://github.com/ntbnaren7/heykeys' }
        foreach ($name in $facts.Keys) { Set-ItemProperty -Path $listed -Name $name -Value $facts[$name] }
        foreach ($fact in @{ NoModify = 1; NoRepair = 1; EstimatedSize = [int]((Get-Item -LiteralPath $exe).Length / 1KB) }.GetEnumerator()) {
            Set-ItemProperty -Path $listed -Name $fact.Key -Value $fact.Value -Type DWord
        }
        $wasOpen
    }

    function Show-Commands {
        $commands = [ordered]@{ 'heykeys' = 'open it'; 'heykeys version' = 'see which version you have'; 'heykeys check' = 'look for an update'
            'heykeys update' = 'get the update'; 'heykeys quit' = 'close it completely'; 'heykeys uninstall' = 'remove every bit of it'; 'heykeys help' = 'see this list' }
        foreach ($name in $commands.Keys) { Write-Host "    $($name.PadRight(20))" -ForegroundColor Yellow -NoNewline; Write-Host $commands[$name] }
        Write-Host
    }

    # Deletes the values, or whole subkeys, that Windows itself wrote down about HeyKeys.exe.
    function Clear-Traces {
        $ours = '(^|\\)HeyKeys\.(exe|lnk)(\.|$)'
        $turned = '(^|\\)UrlXrlf\.(rkr|yax)$' # UserAssist writes names in ROT13.
        $lists = @("$current\Explorer\FeatureUsage\AppSwitched", "$current\Explorer\FeatureUsage\AppLaunch", "$current\Explorer\FeatureUsage\ShowJumpView", "$current\Explorer\FeatureUsage\AppBadgeUpdated"
            'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache'
            'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Compatibility Assistant\Store'
            'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers')
        $lists += @(Get-ChildItem "$current\Explorer\UserAssist" -ErrorAction SilentlyContinue | ForEach-Object { "$($_.PSPath)\Count" })
        foreach ($list in $lists) {
            if (-not (Test-Path $list)) { continue }
            foreach ($name in (Get-Item $list).GetValueNames()) {
                if ($name -match $ours -or $name -cmatch $turned) { Remove-ItemProperty -LiteralPath $list -Name $name -ErrorAction SilentlyContinue }
            }
        }
        Get-ChildItem "$current\Start\TileProperties" -ErrorAction SilentlyContinue |
            Where-Object { $_.PSChildName -match '\\Programs\\HeyKeys(\\|$)' } | Remove-Item -Recurse -ErrorAction SilentlyContinue
        Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue |
            Where-Object { "$($_.GetValue('ExecutablePath'))" -match $ours } | Remove-Item -Recurse -ErrorAction SilentlyContinue
        Get-ChildItem 'HKCU:\Software\Microsoft\Internet Explorer\LowRegistry\Audio\PolicyConfig\PropertyStore' -ErrorAction SilentlyContinue |
            Where-Object { "$($_.GetValue(''))" -match '\\HeyKeys\.exe' } | Remove-Item -Recurse -ErrorAction SilentlyContinue
        foreach ($key in "$current\Explorer\FileExts\.heykeys", "$current\Explorer\RecentDocs\.heykeys", "$current\Explorer\ComDlg32\OpenSavePidlMRU\heykeys", 'HKCU:\Software\HeyKeys', $listed) {
            Remove-Item $key -Recurse -Force -ErrorAction SilentlyContinue
        }
        foreach ($key in "$current\Run", "$current\Explorer\StartupApproved\Run") { Remove-ItemProperty $key -Name HeyKeys -ErrorAction SilentlyContinue }
        $places = @("$env:LOCALAPPDATA\CrashDumps\HeyKeys.exe*.dmp", "$env:LOCALAPPDATA\Microsoft\Windows\WER\Report*\*_HeyKeys.exe_*"
            "$env:APPDATA\Microsoft\Windows\Recent\*.heykeys.lnk", "$env:APPDATA\Microsoft\Windows\Recent\HeyKeys.exe.lnk")
        Remove-Item $places -Recurse -Force -ErrorAction SilentlyContinue
    }

    function Uninstall-App {
        # Copies downloaded by hand. The name alone isn't proof, so the file has to say that it is HeyKeys.
        $downloads = (Get-ItemProperty "$current\Explorer\User Shell Folders" -ErrorAction SilentlyContinue).'{374DE290-123F-4565-9164-39C4925E467B}'
        if (-not $downloads) { $downloads = "$env:USERPROFILE\Downloads" }
        $copies = @(Get-ChildItem -LiteralPath $downloads -Filter 'HeyKeys*.exe' -File -ErrorAction SilentlyContinue | Where-Object { $_.VersionInfo.ProductName -eq 'HeyKeys' })
        if ($Option -notin '-y', 'yes') {
            Write-Host "`n  This removes HeyKeys, your settings and favourites, and recordings you added to it."
            foreach ($copy in $copies) { Write-Host "  It also deletes $($copy.FullName)" }
            if ((Read-Host '  Remove everything? (y/n)') -notmatch '^\s*y(es)?\s*$') { Write-Host "  Nothing was removed.`n"; return }
        }
        [void](Close-App -All)
        $stuck = @()
        foreach ($path in @($data, $folder, $shortcut) + @($copies | ForEach-Object { $_.FullName })) {
            if (-not (Test-Path -LiteralPath $path)) { continue }
            # An antivirus or the closing app can hold a file for a moment.
            foreach ($try in 1..5) { try { Remove-Item -LiteralPath $path -Recurse -Force; break } catch { Start-Sleep -Milliseconds 400 } }
            if (Test-Path -LiteralPath $path) { $stuck += $path }
        }
        Set-OnPath $false
        Clear-Traces
        if ($stuck) { throw "Everything else is gone, but another program is holding these. Delete them after a restart: $($stuck -join ', ')" }
        Write-Host "`n  HeyKeys is gone. Thanks for typing with it.`n"
    }

    try {
        if (-not $Installed) { $Command = 'install' }
        switch ($Command) {
            'install' {
                if (-not [Environment]::Is64BitOperatingSystem -or [Environment]::OSVersion.Version.Major -lt 10) { throw 'HeyKeys needs 64-bit Windows 10 or 11.' }
                Write-Host "`n  Getting HeyKeys..."
                $latest = Get-Latest
                [void](Install-App $latest)
                if (($env:Path -split ';') -notcontains $bin) { $env:Path = "$($env:Path.TrimEnd(';'));$bin" }
                Write-Host "`n  Hey! HeyKeys $($latest.version) is ready." -ForegroundColor Green
                Write-Host "  It's opening now. Pick a switch, then type anywhere to hear it.`n"
                Show-Commands
                Start-Process -FilePath $exe
            }
            { $_ -in '', 'open', 'start' } { Start-Process -FilePath $exe }
            { $_ -in 'version', '-v', '--version' } { Write-Host "HeyKeys $(Get-Installed)" }
            'check' {
                $have, $latest = (Get-Installed), (Get-Latest).version
                if ([version]$latest -gt [version]$have) { Write-Host "HeyKeys $latest is out, and you have $have. Type " -NoNewline; Write-Host 'heykeys update' -ForegroundColor Yellow -NoNewline; Write-Host ' to get it.' }
                else { Write-Host "You have the latest version, $have." }
            }
            'update' {
                $have, $latest = (Get-Installed), (Get-Latest)
                if ([version]$latest.version -le [version]$have) { Write-Host "You have the latest version, $have."; break }
                Write-Host "Updating HeyKeys $have to $($latest.version)..."
                $wasOpen = Install-App $latest
                if ($wasOpen) { Start-Process -FilePath $exe -ArgumentList '--quiet' }
                Write-Host "Done. You now have HeyKeys $($latest.version)$(if ($wasOpen) { ', playing from the tray' })." -ForegroundColor Green
            }
            'quit' { Write-Host $(if (Close-App -All) { 'HeyKeys has quit.' } else { "HeyKeys isn't running." }) }
            'uninstall' { Uninstall-App }
            { $_ -in 'help', '-h', '--help', '/?' } { Write-Host "`n  HeyKeys $(Get-Installed)`n"; Show-Commands }
            default { Write-Host "`n  There is no `"heykeys $Command`". These work:`n"; Show-Commands; exit 1 }
        }
    } catch {
        Write-Host "`n  $($_.Exception.Message)`n" -ForegroundColor Red
        if ($Installed) { exit 1 } # Anywhere else, this would close the person's terminal.
    }
} ("$PSCommandPath" -like '*\heykeys.ps1') $args[0] $args[1]
