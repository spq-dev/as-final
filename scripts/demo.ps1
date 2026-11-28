#requires -Version 5.1
<#
    Demostración integral de la arquitectura de microservicios.
    Requiere: Rust/Cargo instalado. No requiere Docker ni protoc.
    Uso: powershell -ExecutionPolicy Bypass -File scripts/demo.ps1
#>
[CmdletBinding()]
param(
    [switch]$NoBuild
)

$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8

$raiz = Split-Path -Parent $PSScriptRoot
Set-Location $raiz

function Paso([string]$texto) {
    Write-Host "`n== $texto ==" -ForegroundColor Cyan
}

function Ok([string]$texto) {
    Write-Host "  [OK] $texto" -ForegroundColor Green
}

function Fallo([string]$texto) {
    Write-Host "  [FALLO] $texto" -ForegroundColor Red
    exit 1
}

function Esperar-Salud([string]$url, [string]$nombre) {
    for ($i = 0; $i -lt 60; $i++) {
        try {
            Invoke-RestMethod -Uri $url -TimeoutSec 1 | Out-Null
            return
        } catch {
            Start-Sleep -Milliseconds 500
        }
    }
    Fallo "No arrancó $nombre ($url). Revisa la carpeta logs/."
}

function Crear-Prestamo([int]$libro, [int]$socio) {
    $cuerpo = @{ libro_id = $libro; socio_id = $socio } | ConvertTo-Json
    try {
        $datos = Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:8081/api/prestamos" `
            -ContentType "application/json; charset=utf-8" -Body $cuerpo
        return @{ Ok = $true; Datos = $datos; Status = 201 }
    } catch {
        $status = 0
        if ($_.Exception.Response) { $status = $_.Exception.Response.StatusCode.value__ }
        $mensaje = $_.ErrorDetails.Message
        if (-not $mensaje) { $mensaje = $_.Exception.Message }
        return @{ Ok = $false; Status = $status; Mensaje = $mensaje }
    }
}

# ---------------------------------------------------------------------------
# Preparación: detener instancias previas y recrear las bases de datos.
# ---------------------------------------------------------------------------
Paso "Preparando entorno limpio"
Get-Process micro-a, micro-b, micro-c -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500
Remove-Item ".\data\*.db", ".\data\*.db-shm", ".\data\*.db-wal" -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path ".\logs" | Out-Null
Remove-Item ".\logs\*" -Force -ErrorAction SilentlyContinue
Ok "Bases SQLite anteriores eliminadas"

if (-not $NoBuild) {
    Paso "Compilando workspace (primera vez puede tardar varios minutos)"
    cargo build --workspace
    if ($LASTEXITCODE -ne 0) { Fallo "La compilación falló" }
    Ok "Binarios listos en target/debug/"
}

# ---------------------------------------------------------------------------
# Arranque de los tres microservicios.
# ---------------------------------------------------------------------------
Paso "Iniciando Micro C, Micro B y Micro A"
$microC = Start-Process -FilePath ".\target\debug\micro-c.exe" `
    -RedirectStandardOutput ".\logs\micro-c.out.log" `
    -RedirectStandardError ".\logs\micro-c.err.log" `
    -PassThru -WindowStyle Hidden
$microB = Start-Process -FilePath ".\target\debug\micro-b.exe" `
    -RedirectStandardOutput ".\logs\micro-b.out.log" `
    -RedirectStandardError ".\logs\micro-b.err.log" `
    -PassThru -WindowStyle Hidden
$microA = Start-Process -FilePath ".\target\debug\micro-a.exe" `
    -RedirectStandardOutput ".\logs\micro-a.out.log" `
    -RedirectStandardError ".\logs\micro-a.err.log" `
    -PassThru -WindowStyle Hidden

"$($microC.Id),$($microB.Id),$($microA.Id)" | Set-Content ".\logs\pids.txt"

Esperar-Salud "http://127.0.0.1:8081/salud" "Micro A"
Esperar-Salud "http://127.0.0.1:8082/salud" "Micro B"
Ok "Micro A (8081), Micro B (8082) y Micro C (50051) activos"

# ---------------------------------------------------------------------------
# Casos de negocio.
# ---------------------------------------------------------------------------
Paso "1. Préstamo exitoso: libro 1 («El principito») para Ana (socio 1)"
$p1 = Crear-Prestamo 1 1
if (-not $p1.Ok) { Fallo "Se esperaba éxito: $($p1.Mensaje)" }
$idPrestamo1 = $p1.Datos.id
Ok "Préstamo creado: $idPrestamo1"

Paso "2. Segundo préstamo de Ana: libro 2 («Cien años de soledad»)"
$p2 = Crear-Prestamo 2 1
if (-not $p2.Ok) { Fallo "Se esperaba éxito: $($p2.Mensaje)" }
Ok "Préstamo creado: $($p2.Datos.id)"

Paso "3. Tercer préstamo de Ana: debe rechazarse por límite (máx. 2)"
$p3 = Crear-Prestamo 3 1
if ($p3.Ok) { Fallo "Se permitió un tercer préstamo a Ana" }
Ok "Rechazado con HTTP $($p3.Status): $($p3.Mensaje)"

Paso "4. Préstamo para Carla (socio 3, inactiva): debe rechazarse"
$p4 = Crear-Prestamo 1 3
if ($p4.Ok) { Fallo "Se permitió un préstamo para una socia inactiva" }
Ok "Rechazado con HTTP $($p4.Status): $($p4.Mensaje)"

Paso "5. Préstamo de un libro inexistente (99): debe rechazarse"
$p5 = Crear-Prestamo 99 1
if ($p5.Ok) { Fallo "Se permitió un préstamo de un libro inexistente" }
Ok "Rechazado con HTTP $($p5.Status): $($p5.Mensaje)"

Paso "6. Devolución del primer préstamo: repone stock y libera cupo"
try {
    $dev = Invoke-RestMethod -Method Post `
        -Uri "http://127.0.0.1:8081/api/prestamos/$idPrestamo1/devolucion"
} catch {
    Fallo "La devolución falló: $($_.ErrorDetails.Message)"
}
if ($dev.estado -ne "DEVUELTO") { Fallo "El préstamo no quedó en estado DEVUELTO" }
Ok "Préstamo $idPrestamo1 devuelto; fecha_devolucion=$($dev.fecha_devolucion)"

Paso "7. Nuevo préstamo de Ana (libro 3) tras liberar cupo: debe permitirse"
$p7 = Crear-Prestamo 3 1
if (-not $p7.Ok) { Fallo "No se permitió el préstamo tras la devolución: $($p7.Mensaje)" }
Ok "Préstamo creado: $($p7.Datos.id)"

# ---------------------------------------------------------------------------
# Verificación cruzada: GraphQL (B) y datos persistidos (A).
# ---------------------------------------------------------------------------
Paso "8. Consulta GraphQL a Micro B (stock y socio vía gRPC hacia C)"
$consulta = @{
    query = "{ socio(id: 1) { nombre prestamosActivos maxPrestamos } libros { id titulo ejemplaresDisponibles } }"
} | ConvertTo-Json
$g = Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:8082/graphql" `
    -ContentType "application/json; charset=utf-8" -Body $consulta

if ($g.data.socio.prestamosActivos -ne 2) {
    Fallo "Se esperaban 2 préstamos activos para Ana y hay $($g.data.socio.prestamosActivos)"
}
if ($g.data.libros[0].ejemplaresDisponibles -ne 3) {
    Fallo "El stock de «El principito» debía volver a 3"
}
Ok "Ana: $($g.data.socio.prestamosActivos)/$($g.data.socio.maxPrestamos) préstamos activos"
$g.data.libros | ForEach-Object {
    Write-Host "     Libro $($_.id): $($_.titulo) -> $($_.ejemplaresDisponibles) disponible(s)"
}

Paso "9. Historial persistido en Micro A (BD A)"
$prestamos = Invoke-RestMethod -Uri "http://127.0.0.1:8081/api/prestamos"
if ($prestamos.Count -ne 3) { Fallo "Se esperaban 3 préstamos en BD A y hay $($prestamos.Count)" }
$prestamos | ForEach-Object {
    Write-Host "     $($_.id) | $($_.libro_titulo) | $($_.socio_nombre) | $($_.estado)"
}

Paso "10. Contenido de las tres bases SQLite independientes"
python ".\scripts\inspeccionar_bd.py"
if ($LASTEXITCODE -ne 0) { Fallo "No se pudieron inspeccionar las bases" }

# ---------------------------------------------------------------------------
# Resultado final.
# ---------------------------------------------------------------------------
Paso "Demostración completada"
Write-Host "  GraphQL:  http://127.0.0.1:8082/graphql  (GraphiQL: /graphiql)" -ForegroundColor Yellow
Write-Host "  REST:     http://127.0.0.1:8081/api/prestamos" -ForegroundColor Yellow
Write-Host "  gRPC:     Micro B -> Micro C en 127.0.0.1:50051 (ver logs)" -ForegroundColor Yellow
Write-Host "  Logs:     .\logs\micro-a.out.log, micro-b.out.log, micro-c.out.log" -ForegroundColor Yellow
Write-Host "  Detener:  powershell -ExecutionPolicy Bypass -File scripts/detener.ps1" -ForegroundColor Yellow
Write-Host "`n  Los servicios siguen en ejecución para que puedas explorar GraphiQL y las BD." -ForegroundColor Green
