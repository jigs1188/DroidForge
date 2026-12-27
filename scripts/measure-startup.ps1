[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$ExecutablePath,
    [ValidateRange(1, 30)]
    [int]$Runs = 5,
    [ValidateRange(0, 5)]
    [int]$WarmupRuns = 1,
    [ValidateRange(5, 120)]
    [int]$TimeoutSeconds = 45
)

$ErrorActionPreference = 'Stop'
$resolvedExe = (Resolve-Path -LiteralPath $ExecutablePath).Path
if ([System.IO.Path]::GetExtension($resolvedExe) -ne '.exe') {
    throw 'ExecutablePath must point to a Windows .exe file.'
}

if (-not ('DroidForgeWindowProbe' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class DroidForgeWindowProbe
{
    private delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")]
    private static extern bool EnumWindows(EnumWindowsProc callback, IntPtr lParam);
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int maxCount);
    [DllImport("user32.dll")]
    private static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")]
    private static extern bool PostMessage(IntPtr hWnd, uint message, IntPtr wParam, IntPtr lParam);

    public static IntPtr FindMainWindow(int expectedProcessId, string expectedTitle)
    {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam)
        {
            uint processId;
            GetWindowThreadProcessId(hWnd, out processId);
            if (processId != (uint)expectedProcessId || !IsWindowVisible(hWnd))
                return true;

            StringBuilder title = new StringBuilder(512);
            GetWindowText(hWnd, title, title.Capacity);
            string actual = title.ToString();
            if (String.Equals(actual, expectedTitle, StringComparison.Ordinal) ||
                actual.StartsWith(expectedTitle, StringComparison.Ordinal))
            {
                found = hWnd;
                return false;
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static void RequestClose(IntPtr hWnd)
    {
        if (hWnd != IntPtr.Zero)
            PostMessage(hWnd, 0x0010, IntPtr.Zero, IntPtr.Zero);
    }
}
'@
}

function Measure-OneLaunch {
    $timer = [System.Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process -FilePath $resolvedExe -WorkingDirectory (Split-Path -Parent $resolvedExe) -PassThru
    $window = [IntPtr]::Zero
    $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)

    try {
        while ([DateTime]::UtcNow -lt $deadline) {
            $process.Refresh()
            if ($process.HasExited) {
                throw "DroidForge exited before its main window appeared (exit code $($process.ExitCode))."
            }

            $window = [DroidForgeWindowProbe]::FindMainWindow($process.Id, 'DroidForge')
            if ($window -ne [IntPtr]::Zero) {
                $timer.Stop()
                return [pscustomobject]@{ Milliseconds = [math]::Round($timer.Elapsed.TotalMilliseconds, 1); ProcessId = $process.Id }
            }
            Start-Sleep -Milliseconds 50
        }
        throw "Timed out after $TimeoutSeconds seconds waiting for a visible DroidForge window."
    }
    finally {
        if ($window -ne [IntPtr]::Zero) {
            [DroidForgeWindowProbe]::RequestClose($window)
        }
        if ($process -and -not $process.HasExited) {
            if (-not $process.WaitForExit(5000)) {
                Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
            }
        }
        $process.Dispose()
    }
}

Write-Host "Executable: $resolvedExe"
Write-Host "SHA-256: $((Get-FileHash -LiteralPath $resolvedExe -Algorithm SHA256).Hash)"
Write-Host "Warm-up runs: $WarmupRuns; measured runs: $Runs"

for ($i = 1; $i -le $WarmupRuns; $i++) {
    Write-Host "Warm-up $i/$WarmupRuns ..."
    $null = Measure-OneLaunch
}

$samples = @()
for ($i = 1; $i -le $Runs; $i++) {
    Write-Host "Measured run $i/$Runs ..."
    $result = Measure-OneLaunch
    $samples += $result.Milliseconds
    Write-Host ("  Time to window: {0} ms" -f $result.Milliseconds)
}

$sorted = @($samples | Sort-Object)
$median = if ($sorted.Count % 2 -eq 1) {
    $sorted[[int][math]::Floor($sorted.Count / 2)]
} else {
    ($sorted[($sorted.Count / 2) - 1] + $sorted[$sorted.Count / 2]) / 2
}
$average = ($samples | Measure-Object -Average).Average

Write-Host ''
Write-Host ("Samples (ms): {0}" -f ($samples -join ', '))
Write-Host ("Median time to first visible window: {0} ms" -f [math]::Round($median, 1))
Write-Host ("Mean time to first visible window: {0} ms" -f [math]::Round($average, 1))
Write-Host 'Note: this measures window visibility, not completion of background SDK/ADB discovery.'