# Arquitectura C4

Los siguientes diagramas describen la arquitectura de la rama integrada. Las flechas indican comunicación o dirección de dependencia; las conexiones opcionales requieren configuración y red. El libro financiero personal permanece local. Las decisiones se explican en los [ADR](../adr/README.md).

## Nivel 1: contexto

```mermaid
flowchart LR
    U[Persona usuaria] --> APP[Cuentas Claras\nAplicación local]
    APP -->|Autenticación y gastos grupales| API[Servidor social\nHTTPS]
    APP -->|Lotes personales cifrados opcionales| SYNC[Repositorio Git o carpeta compartida]
    API --> DB[(PostgreSQL administrado)]
```

## Nivel 2: contenedores

```mermaid
flowchart LR
    U[Persona usuaria] --> UI[Interfaz Next.js\nen Tauri]
    UI -->|Comandos invoke| CORE[Cliente Rust\ncasos de uso y dominio]
    CORE --> LOCAL[(SQLite local\nlibro de eventos)]
    CORE --> KEY[Almacén de secretos del SO]
    CORE -->|Lotes cifrados| SYNC[Git o carpeta compartida]
    CORE -->|HTTPS: sesión, grupos, cambios| API[Servidor Axum en Render]
    API --> PG[(PostgreSQL en Neon)]
```

## Nivel 3: componentes del cliente

```mermaid
flowchart LR
    UI[Interfaz y comandos Tauri] --> APP[Crate aplicación\ncasos de uso y puertos]
    APP --> DOMAIN[Crate dominio\neventos y reglas]
    SQLITE[Adaptador SQLite] --> APP
    SOCIAL[Adaptador HTTP social] --> APP
    SYNC[Adaptadores Git, archivos y llavero] --> APP
    SQLITE --> DB[(SQLite)]
```

Las flechas de este último diagrama representan dependencias de código simplificadas; la aplicación ejecutable conecta los puertos con sus adaptadores. Algunos módulos históricos aún están en `app/src-tauri`, por lo que no se presenta el diagrama como una certificación de separación completa. El servidor tiene rutas, casos de uso y adaptadores PostgreSQL en `server/src`.

Para las entidades persistidas y sus relaciones, ver [modelo de datos](../modelo-datos.md).
