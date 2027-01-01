# sefy installer for Windows:
#   irm https://raw.githubusercontent.com/lacodda/sefy/main/tools/install.ps1 | iex
#
# All of it in a block: what a script piped into iex sets or defines outside of
# one stays behind in the session it was run from.
& {
    $ErrorActionPreference = "Stop"
    # Windows PowerShell draws a progress bar that slows the download itself
    # down by an order of magnitude.
    $ProgressPreference = "SilentlyContinue"

    $repo = "lacodda/sefy"

    # Where the releases are: GitHub's page of them, unless
    # $env:SEFY_RELEASES_URL names another - a mirror, or the test that serves a
    # release from the machine it runs on.
    $releases = if ($env:SEFY_RELEASES_URL) { $env:SEFY_RELEASES_URL.TrimEnd("/") } else { "https://github.com/$repo/releases" }

    # The tag comes from the /releases/latest redirect rather than the REST API:
    # unauthenticated API calls are capped at 60 per hour per IP, and an installer
    # that fails because someone else on the same address ran it is no installer.
    # $env:SEFY_VERSION pins a specific release.
    $tag = $env:SEFY_VERSION
    if (-not $tag) {
        $request = [Net.HttpWebRequest]::Create("$releases/latest")
        $request.AllowAutoRedirect = $false
        $request.UserAgent = "sefy-installer"
        try {
            $response = $request.GetResponse()
            $tag = ($response.Headers["Location"] -split "/")[-1]
            $response.Close()
        } catch {
            throw "Cannot resolve the latest release of ${repo}: $($_.Exception.Message)"
        }
    }
    if (-not $tag -or $tag -notmatch '^v\d') {
        throw "Cannot resolve the latest release of $repo - set `$env:SEFY_VERSION to a release tag (vX.Y.Z)"
    }

    $dir = if ($env:SEFY_INSTALL_DIR) { $env:SEFY_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "Programs\sefy" }
    $tmp = Join-Path ([IO.Path]::GetTempPath()) "sefy-install-$([guid]::NewGuid())"
    New-Item -ItemType Directory -Force $tmp | Out-Null

    # Brings a file of the release. -UseBasicParsing: Windows PowerShell otherwise
    # wants Internet Explorer's engine, which Server Core and a fresh machine do
    # not have.
    function Get-Released($file) {
        Invoke-WebRequest "$releases/download/$tag/$file" -OutFile (Join-Path $tmp $file) -UseBasicParsing
    }

    # Brings an archive of the release and unpacks it: the directory in it.
    function Get-Unpacked($name) {
        Write-Host "Downloading $releases/download/$tag/$name.zip"
        Get-Released "$name.zip"
        # Held to the digest the release was put out with, for a download cut
        # short or altered on the way. Not with Get-FileHash, which Windows
        # PowerShell started from PowerShell 7 can fail to find.
        if ($digests) {
            $stream = [IO.File]::OpenRead((Join-Path $tmp "$name.zip"))
            try {
                $digest = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($stream)) -replace "-"
            } finally {
                $stream.Close()
            }
            if (-not ($digests -match "^$digest [ *]$([regex]::Escape("$name.zip"))$")) {
                throw "$name.zip is not the file $tag was put out with: nothing was changed, try again"
            }
        }
        # The tar Windows carries since 10 1803, by its full path: a bare `tar`
        # is whichever comes first on the PATH, and Expand-Archive fails in
        # Windows PowerShell started from PowerShell 7, which hands it a module
        # of its own.
        & (Join-Path $env:SystemRoot "System32\tar.exe") -xf (Join-Path $tmp "$name.zip") -C $tmp
        if ($LASTEXITCODE -ne 0) { throw "tar could not unpack $name.zip" }
        Join-Path $tmp $name
    }

    # Whether a program starts on this machine, by asking it its version.
    function Test-Program($path) {
        try {
            # Not with `&`: what Windows cannot load, PowerShell hands on to the
            # shell, which answers with a window and waits for a click.
            $start = New-Object Diagnostics.ProcessStartInfo $path, "--version"
            $start.UseShellExecute = $false
            $start.RedirectStandardOutput = $true
            $run = [Diagnostics.Process]::Start($start)
            $run.StandardOutput.ReadToEnd() | Out-Null
            $run.WaitForExit()
            return $run.ExitCode -eq 0
        } catch {
            Write-Host $_.Exception.Message
            return $false
        }
    }

    # Windows does not let a program that is running be written over, and does
    # let it be renamed: the old one steps aside, and is deleted here or by the
    # next install once it no longer runs.
    function Move-IntoPlace($new, $target) {
        if (Test-Path $target) { Move-Item $target "$target.old-$([guid]::NewGuid())" -Force }
        Move-Item $new $target -Force
        Get-ChildItem (Split-Path $target) -Filter "$(Split-Path $target -Leaf).old-*" |
            Remove-Item -Force -ErrorAction SilentlyContinue
    }

    $sefy = Join-Path $dir "sefy.exe"
    $window = Join-Path $dir "sefy-gui.exe"

    # $env:SEFY_NO_PATH leaves everything outside the install directory alone: an
    # install into a scratch directory, such as `furca release verify --install`,
    # must not add itself to the PATH, replace the transports sefy runs, or
    # install the desktop app over the one in use.
    $alone = [bool]$env:SEFY_NO_PATH

    # Up to 0.24 the desktop app came as an installer of its own, and a release had
    # no list of digests.
    $archived = [version]($tag -replace '^v(\d+\.\d+).*$', '$1') -ge [version]"0.25"

    try {
        $digests = if ($archived) {
            Get-Released "SHA256SUMS"
            Get-Content (Join-Path $tmp "SHA256SUMS")
        }
        # Both are here before anything on this machine changes.
        $programs = Get-Unpacked "sefy-$tag-x86_64-pc-windows-msvc"
        $app = if ($archived -and -not $alone) { Get-Unpacked "sefy-gui-$tag-x86_64-pc-windows-msvc" }

        New-Item -ItemType Directory -Force $dir | Out-Null
        # Started once before it takes the place of the one that is there, in the
        # directory it will live in: a program that does not run on this machine
        # changes nothing on it.
        $new = Join-Path $dir "sefy.new.exe"
        Copy-Item (Join-Path $programs "sefy.exe") $new -Force
        if (-not (Test-Program $new)) {
            Remove-Item $new -Force -ErrorAction SilentlyContinue
            throw "sefy $tag does not start on this system, so nothing was changed; build it here instead: cargo install sefy"
        }
        # An agent left running is the old program, holding a password: an update
        # locks the vault.
        if (Test-Path $sefy) {
            try { & $sefy lock *> $null } catch { }
        }
        Move-IntoPlace $new $sefy
        Write-Host "Installed sefy $tag to $sefy"

        if ($alone) { return }

        # Transports go where sefy looks for them, which is its data directory -
        # not beside the binary, and not beside the vault, where a plugins folder
        # would annotate a file that gives nothing away.
        $plugins = Join-Path $env:APPDATA "sefy\plugins"
        New-Item -ItemType Directory -Force $plugins | Out-Null
        foreach ($plugin in Get-ChildItem $programs -Filter "sefy-plugin-*.exe") {
            Move-IntoPlace $plugin.FullName (Join-Path $plugins $plugin.Name)
            Write-Host "Installed $($plugin.Name) to $plugins"
        }

        # Add the directory to the user PATH in the registry, keeping the value's
        # type. PATH is almost always REG_EXPAND_SZ, with entries like
        # %JAVA_HOME%\bin stored unexpanded; the .NET environment API reads them
        # expanded and writes the result back as a plain REG_SZ, so every such
        # entry is frozen at whatever the variable happened to be during the
        # install and stops following it after. The damage is done to somebody
        # else's PATH by an installer for this program, and nothing reports it -
        # found on rigger's own installer, in its first release.
        #
        # So: read the raw value unexpanded, compare case-insensitively and
        # without a trailing slash, write it back as an expandable string, and
        # tell running shells about it. A PATH failure must not fail the install -
        # the binary is already in place and can be run by its full path.
        try {
            $key = Get-Item "HKCU:\Environment"
            $raw = [string]$key.GetValue("Path", "", "DoNotExpandEnvironmentNames")
            $entries = @($raw -split ";" | Where-Object { $_ })
            $wanted = $dir.TrimEnd("\")
            $present = $entries | Where-Object { $_.TrimEnd("\") -ieq $wanted }
            if (-not $present) {
                $value = if ($entries.Count -gt 0) { ($entries + $wanted) -join ";" } else { $wanted }
                Set-ItemProperty -Path "HKCU:\Environment" -Name Path -Value $value -Type ExpandString
                # Without the broadcast the new PATH reaches only processes
                # started after the next sign-in; Explorer picks it up here and
                # hands it to every terminal opened afterwards.
                if (-not ("SefyInstall.Env" -as [type])) {
                    Add-Type -Namespace SefyInstall -Name Env -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll", SetLastError = true, CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
public static extern System.IntPtr SendMessageTimeout(System.IntPtr hWnd, uint Msg, System.UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out System.UIntPtr lpdwResult);
'@
                }
                $result = [System.UIntPtr]::Zero
                # HWND_BROADCAST = 0xffff, WM_SETTINGCHANGE = 0x1A, SMTO_ABORTIFHUNG = 0x2
                [SefyInstall.Env]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero, "Environment", 0x2, 5000, [ref]$result) | Out-Null
                Write-Host "Added $dir to your user PATH - open a new terminal to pick it up."
            }
        } catch {
            Write-Host "Note: could not update the user PATH ($($_.Exception.Message)); add $dir to it yourself."
        }

        # The desktop app: one program, beside the command line.
        if (-not $archived) {
            Write-Host "Note: the desktop app of $tag is an installer of its own: $releases/download/$tag/sefy_$($tag.Substring(1))_x64-setup.exe"
            return
        }
        # A window that is open holds an unlocked vault, and replacing the
        # program under it is the person's to do.
        if (Get-Process sefy-gui -ErrorAction SilentlyContinue) {
            Write-Host "Note: the desktop app is open - lock it, close it and run the installer again to update it."
            return
        }
        # The system can refuse to start it: it is not code signed, and a security
        # program may stop a file few machines have seen. The command line above
        # works without the window, so that is said plainly and is not the end.
        $new = Join-Path $dir "sefy-gui.new.exe"
        Copy-Item (Join-Path $app "sefy-gui.exe") $new -Force -ErrorAction SilentlyContinue
        if (-not (Test-Path $new) -or -not (Test-Program $new)) {
            Remove-Item $new -Force -ErrorAction SilentlyContinue
            Write-Warning "The desktop app was not installed: Windows would not start it."
            Write-Warning "The command line is installed and works without it. See https://lacodda.github.io/sefy/guides/desktop-app/#if-windows-refuses-the-window"
            return
        }
        Move-IntoPlace $new $window

        # The Start menu, and whatever the installer of older releases left: it
        # had put the window in a directory of its own, with an uninstaller and an
        # entry in the list of installed apps. A shortcut someone keeps - on the
        # desktop, on the taskbar - goes on working: it leads to the new place.
        $before = Join-Path $env:LOCALAPPDATA "sefy"
        $old = Join-Path $before "sefy-gui.exe"
        $pinned = Join-Path $env:APPDATA "Microsoft\Internet Explorer\Quick Launch\User Pinned"
        $menu = [Environment]::GetFolderPath("Programs")
        $places = $menu, [Environment]::GetFolderPath("DesktopDirectory"), "$pinned\TaskBar", "$pinned\StartMenu"
        $entry = Join-Path $menu "sefy.lnk"
        $shell = New-Object -ComObject WScript.Shell
        $links = @(Get-ChildItem $places -Filter "*.lnk" -ErrorAction SilentlyContinue | ForEach-Object FullName |
            Where-Object { $shell.CreateShortcut($_).TargetPath -ieq $old })
        foreach ($link in @($links + $entry | Select-Object -Unique)) {
            try {
                $shortcut = $shell.CreateShortcut($link)
                $shortcut.TargetPath = $window
                $shortcut.WorkingDirectory = $dir
                $shortcut.IconLocation = "$window,0"
                $shortcut.Save()
            } catch {
                Write-Host "Note: could not write the shortcut $link ($($_.Exception.Message)); point it at $window yourself."
            }
        }
        $uninstall = Join-Path $before "uninstall.exe"
        if ((Test-Path $uninstall) -and ($before -ine $dir)) {
            Remove-Item $old, $uninstall -Force -ErrorAction SilentlyContinue
            # Only when nothing of anybody else's is in it.
            if (-not (Get-ChildItem $before -Force)) { Remove-Item $before }
            foreach ($key in "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\sefy", "HKCU:\Software\lacodda\sefy") {
                Remove-Item $key -Recurse -Force -ErrorAction SilentlyContinue
            }
            if (Test-Path $uninstall) { Write-Host "Note: could not delete $before; the desktop app is no longer there, and it can go." }
        }
        Write-Host "Installed the sefy desktop app $tag to $window - start it from the Start menu."

        # The page in the window is drawn by Microsoft Edge WebView2, which comes
        # with Windows 11 and with every Windows 10 that takes updates.
        $client = "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
        $drawn = "HKLM:\SOFTWARE\WOW6432Node\$client", "HKLM:\SOFTWARE\$client", "HKCU:\Software\$client" |
            ForEach-Object { (Get-ItemProperty $_ -ErrorAction SilentlyContinue).pv } | Where-Object { $_ -and $_ -ne "0.0.0.0" }
        if (-not $drawn) {
            Write-Warning "The desktop app needs Microsoft Edge WebView2, which this Windows does not have: https://go.microsoft.com/fwlink/p/?LinkId=2124703"
        }
    } finally {
        Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}
