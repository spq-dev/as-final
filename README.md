# Biblioteca

![Rust](https://img.shields.io/badge/Rust-1.94%2B-000000?logo=rust&logoColor=white)
![GraphQL](https://img.shields.io/badge/GraphQL-API-E10098?logo=graphql&logoColor=white)
![gRPC](https://img.shields.io/badge/gRPC-tonic%200.14-244C5A)
![SQLite](https://img.shields.io/badge/SQLite-3-003B57?logo=sqlite&logoColor=white)

Sistema de gestión de préstamos de biblioteca construido con tres microservicios en Rust. El cliente se comunica por REST con el servicio de préstamos, este consulta el catálogo mediante GraphQL y el catálogo valida al socio por gRPC. Cada microservicio mantiene su propia base de datos SQLite, de modo que los dominios quedan separados y pueden evolucionar de forma independiente.

| Microservicio           | Responsabilidad                              | Interfaz | Base de datos     | Puerto  |
| ----------------------- | -------------------------------------------- | -------- | ----------------- | ------- |
| **Micro A — Préstamos** | Registra préstamos, devoluciones e historial | REST     | `data/micro-a.db` | `8081`  |
| **Micro B — Catálogo**  | Libros, stock y disponibilidad               | GraphQL  | `data/micro-b.db` | `8082`  |
| **Micro C — Socios**    | Socios, límites y préstamos activos          | gRPC     | `data/micro-c.db` | `50051` |

```mermaid
flowchart LR
    Cliente([Cliente]) -->|REST| A[Micro A<br/>Préstamos]
    A -->|GraphQL| B[Micro B<br/>Catálogo]
    B -->|gRPC| C[Micro C<br/>Socios]
    A --- DBA[(BD A)]
    B --- DBB[(BD B)]
    C --- DBC[(BD C)]
```

## Cómo iniciarlo

Requisitos: Rust 1.94 o superior y Cargo. Para la demostración automatizada, PowerShell y Python 3.

```bash
cargo build --workspace
```

Inicia los servicios en tres terminales, en este orden:

```bash
# Terminal 1
cargo run -p micro-c

# Terminal 2
cargo run -p micro-b

# Terminal 3
cargo run -p micro-a
```

Cada servicio crea su base y carga datos de ejemplo: tres libros, tres socios y ningún préstamo inicial.

También se puede ejecutar la demostración completa, que recrea las bases y prueba todos los casos:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/demo.ps1
```

Al finalizar, los servicios quedan en ejecución. Para detenerlos:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/detener.ps1
```

## Ejemplos

### Crear un préstamo

```bash
curl -X POST http://127.0.0.1:8081/api/prestamos \
  -H "Content-Type: application/json" \
  -d '{"libro_id":1,"socio_id":2}'
```

Respuesta `201 Created`:

```json
{
  "id": "53c7f37f-1b0d-4481-a511-b9949ee2de32",
  "libro_titulo": "El principito",
  "socio_nombre": "Luis Pérez",
  "estado": "ACTIVO",
  "fecha_vencimiento": "2026-12-11T23:01:25+00:00"
}
```

Si el socio alcanzó su límite o el libro no tiene stock, responde `409 Conflict` con un mensaje explicativo.

### Consultar el catálogo

Abrir GraphiQL en `http://127.0.0.1:8082/graphiql` y ejecutar:

```graphql
{
  libros {
    titulo
    ejemplaresDisponibles
  }
  socio(id: 1) {
    nombre
    prestamosActivos
    maxPrestamos
  }
}
```

La consulta `socio` se resuelve por gRPC contra el Micro C. Para devolver un préstamo, usa el `id` obtenido al crearlo:

```bash
curl -X POST http://127.0.0.1:8081/api/prestamos/ID_DEL_PRESTAMO/devolucion
```

## Notas

- Las tres bases se generan en `data/` y pueden revisarse con `python scripts/inspeccionar_bd.py`.
- El contrato gRPC está en `proto/biblioteca.proto`.
- Los logs de la demo quedan en `logs/`.
- Si un puerto está ocupado o Cargo indica “Acceso denegado” al compilar, detén las instancias anteriores con `scripts/detener.ps1`.
