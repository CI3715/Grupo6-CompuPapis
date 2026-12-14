# Contenedores

```mermaid
flowchart LR
    U[Persona usuaria] --> UI["Interfaz Next.js<br/>en Tauri"]
    UI -->|Comandos invoke| CORE["Cliente Rust<br/>casos de uso y dominio"]
    CORE --> LOCAL["(SQLite local<br/>libro de eventos)"]
    CORE --> KEY[Almacén de secretos del SO]
    CORE -->|Lotes cifrados| SYNC[Git o carpeta compartida]
    CORE -->|HTTPS: sesión, grupos, cambios| API[Servidor Axum en Render]
    API --> PG[(PostgreSQL en Neon)]
```
