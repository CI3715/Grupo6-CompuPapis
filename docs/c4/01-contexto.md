# Contexto

```mermaid
flowchart LR
    U[Persona usuaria] --> APP["Cuentas Claras<br/>Aplicación local"]
    APP -->|Autenticación y gastos grupales| API["Servidor social<br/>HTTPS"]
    APP -->|Lotes personales cifrados opcionales| SYNC[Repositorio Git o carpeta compartida]
    API --> DB[(PostgreSQL administrado)]
```
