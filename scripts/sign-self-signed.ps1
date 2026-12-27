param(
    [string]$TargetPath = "",
    [string]$CertSubject = "CN=UwUpad Music Local Dev",
    [switch]$TrustCert
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

function Get-OrCreateCodeSigningCert {
    param([string]$Subject)

    $existing = Get-ChildItem -Path Cert:\CurrentUser\My -CodeSigningCert |
        Where-Object { $_.Subject -eq $Subject -and $_.NotAfter -gt (Get-Date) } |
        Sort-Object NotAfter -Descending |
        Select-Object -First 1

    if ($existing) {
        Write-Host "Using existing certificate: $($existing.Thumbprint) ($($existing.Subject))"
        return $existing
    }

    Write-Host "Creating self-signed code-signing certificate: $Subject"
    $cert = New-SelfSignedCertificate `
        -Type CodeSigningCert `
        -Subject $Subject `
        -KeyAlgorithm RSA `
        -KeyLength 2048 `
        -HashAlgorithm SHA256 `
        -CertStoreLocation "Cert:\CurrentUser\My" `
        -NotAfter (Get-Date).AddYears(3)

    Write-Host "Created certificate: $($cert.Thumbprint)"
    return $cert
}

$cert = Get-OrCreateCodeSigningCert -Subject $CertSubject

if ($TrustCert) {
    $cerPath = Join-Path $env:TEMP "uwupad-music-local-dev.cer"
    Export-Certificate -Cert $cert -FilePath $cerPath -Force | Out-Null
    Import-Certificate -FilePath $cerPath -CertStoreLocation "Cert:\CurrentUser\Root" | Out-Null
    Remove-Item $cerPath -Force -ErrorAction SilentlyContinue
    Write-Host "Trusted certificate in Cert:\CurrentUser\Root."
}

$targets = @()
if ($TargetPath) {
    if (-not (Test-Path $TargetPath)) {
        throw "Target file not found: $TargetPath"
    }
    $targets += (Resolve-Path $TargetPath).Path
} else {
    $exe = Join-Path $RepoRoot "src-tauri\target\release\uwupad-music.exe"
    if (Test-Path $exe) { $targets += $exe }

    $nsisDir = Join-Path $RepoRoot "src-tauri\target\release\bundle\nsis"
    if (Test-Path $nsisDir) {
        $targets += Get-ChildItem -Path $nsisDir -Filter "*.exe" | Select-Object -ExpandProperty FullName
    }
}

if ($targets.Count -eq 0) {
    throw "No built executables found to sign. Run 'cargo tauri build' first."
}

foreach ($file in $targets) {
    Write-Host "Signing $file ..."
    $sig = Set-AuthenticodeSignature -FilePath $file -Certificate $cert -HashAlgorithm SHA256
    Write-Host "  Status: $($sig.Status) ($($sig.StatusMessage))"
}

Write-Host "`nVerification summary:"
$targets | ForEach-Object { Get-AuthenticodeSignature -FilePath $_ } |
    Format-Table Path, Status, @{Label="Algorithm";Expression={$_.SignerCertificate.SignatureAlgorithm.FriendlyName}}, @{Label="Thumbprint";Expression={$_.SignerCertificate.Thumbprint}} -AutoSize
