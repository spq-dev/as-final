$ErrorActionPreference = "SilentlyContinue"
$raiz = Split-Path -Parent $PSScriptRoot
Set-Location $raiz

$detenidos = 0
if (Test-Path ".\logs\pids.txt") {
    $contenido = Get-Content ".\logs\pids.txt" -Raw
    foreach ($idTexto in ($contenido -split ",")) {
        $numero = 0
        if ([int]::TryParse($idTexto.Trim(), [ref]$numero)) {
            $proceso = Get-Process -Id $numero -ErrorAction SilentlyContinue
            if ($proceso) {
                Stop-Process -Id $numero -Force
                $detenidos++
            }
        }
    }
}

Get-Process micro-a, micro-b, micro-c -ErrorAction SilentlyContinue | ForEach-Object {
    Stop-Process -Id $_.Id -Force
    $detenidos++
}

Write-Host "Servicios detenidos ($detenidos proceso(s))." -ForegroundColor Green
