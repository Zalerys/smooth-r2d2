# Remplace le smooth.exe du fork par celui qui vient d'être compilé et relance l'essai, sans toucher à la config.
$ErrorActionPreference = 'Stop'
$dir = 'C:\r2d2-smooth'
$new = "$dir\src\target\release\smooth.exe"
if (-not (Test-Path $new)) { throw 'pas de smooth.exe compile' }
$tourne = @(Get-Process smooth -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq "$dir\fork\smooth.exe" })
$tourne | Stop-Process -Force
Get-Process r2d2-panneau -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2
New-Item -ItemType Directory -Force "$dir\fork" | Out-Null
Copy-Item $new "$dir\fork\smooth.exe" -Force
Copy-Item "$dir\src\target\release\r2d2-panneau.exe" "$dir\fork\r2d2-panneau.exe" -Force
if ($tourne.Count -gt 0) {
  schtasks /run /tn 'R2D2 Smooth essai' | Out-Null
  Start-Sleep -Seconds 6
  if (Get-Process smooth -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq "$dir\fork\smooth.exe" }) { 'relance' } else { 'PAS RELANCE' }
} else { 'copie (Smooth ne tournait pas)' }
