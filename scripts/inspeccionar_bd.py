#!/usr/bin/env python3
"""Muestra el contenido de las tres bases SQLite independientes del proyecto."""

from __future__ import annotations

import sqlite3
import sys
from pathlib import Path

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")

RAIZ = Path(__file__).resolve().parent.parent

BASES = [
    ("BD A - Micro A (Préstamos)", RAIZ / "data" / "micro-a.db", ["prestamos"]),
    ("BD B - Micro B (Catálogo)", RAIZ / "data" / "micro-b.db", ["libros"]),
    ("BD C - Micro C (Socios)", RAIZ / "data" / "micro-c.db", ["socios"]),
]


def mostrar_tabla(conexion: sqlite3.Connection, tabla: str) -> None:
    cursor = conexion.execute(f"SELECT * FROM {tabla}")
    columnas = [descripcion[0] for descripcion in cursor.description]
    filas = cursor.fetchall()

    print(f"  Tabla '{tabla}' ({len(filas)} fila(s))")
    print("  " + " | ".join(columnas))
    print("  " + "-+-".join("-" * len(columna) for columna in columnas))
    for fila in filas:
        valores = ["" if valor is None else str(valor) for valor in fila]
        print("  " + " | ".join(valores))
    print()


def main() -> int:
    for titulo, archivo, tablas in BASES:
        print("=" * 78)
        print(titulo)
        print(f"Archivo: {archivo.relative_to(RAIZ)}")
        print("=" * 78)

        if not archivo.exists():
            print("  [AVISO] La base de datos todavía no existe.\n")
            continue

        conexion = sqlite3.connect(archivo)
        try:
            for tabla in tablas:
                mostrar_tabla(conexion, tabla)
        finally:
            conexion.close()

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
