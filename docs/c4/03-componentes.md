# Componentes

```mermaid
flowchart LR
    UI[Interfaz y comandos Tauri] --> APP["Crate aplicación<br/>casos de uso y puertos"]
    APP --> DOMAIN["Crate dominio<br/>eventos y reglas"]
    SQLITE[Adaptador SQLite] --> APP
    SOCIAL[Adaptador HTTP social] --> APP
    SYNC[Adaptadores Git, archivos y llavero] --> APP
    SQLITE --> DB[(SQLite)]
```

## Servidor social

```mermaid
flowchart LR
    HTTP[Axum y adaptadores HTTP] --> APP[Aplicación y puertos]
    APP --> DOMAIN[Dominio de división]
    PG[Adaptadores PostgreSQL] --> APP
    PG --> DB[(PostgreSQL)]
```

Las rutas de gastos y cambios se encuentran en `server/src/infraestructura/http`. Identidad, amistades y administración de grupos también tienen puertos, aunque sus módulos aún agrupan entradas HTTP y adaptadores concretos. Ver [ADR 033](../adr/033-fronteras-backend.md).
