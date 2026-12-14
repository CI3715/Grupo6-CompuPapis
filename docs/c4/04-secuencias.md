# Secuencias de integración

## Gasto grupal y aplicación al libro

```mermaid
sequenceDiagram
    participant A as Cliente que registra
    participant S as Servidor social
    participant P as PostgreSQL
    participant B as Cliente participante
    participant L as SQLite personal
    A->>S: POST gasto con clave de idempotencia
    S->>P: Validar membresía y guardar gasto, partes y eventos
    P-->>S: Operación confirmada
    S-->>A: Gasto y partes
    B->>S: GET /cambios con el último cursor
    S->>P: Consultar eventos del usuario autenticado
    S-->>B: Lote y nuevo cursor
    B->>L: Aplicar o dejar pendiente la parte y guardar el cursor
```

## Sincronización entre dispositivos propios

```mermaid
sequenceDiagram
    participant A as Cliente A
    participant D as Git o carpeta compartida
    participant B as Cliente B
    participant L as SQLite de B
    A->>D: Publicar lote cifrado e inmutable
    B->>D: Listar y leer lotes nuevos
    D-->>B: Lotes cifrados
    B->>B: Descifrar y validar
    B->>L: Fusionar eventos y registrar lotes procesados
    B->>D: Publicar sus propios eventos pendientes
```

## Solicitud de cobro aceptada · diseño del enunciado

La Guía Técnica pide este diagrama. Describe ESC-07 de la Especificación de Requerimientos y queda como diseño de una función pendiente. El servidor actual implementa amistades, invitaciones de grupo y gastos compartidos.

```mermaid
sequenceDiagram
    participant A as Solicitante
    participant S as Servidor social
    participant B as Destinatario
    participant LA as Libro de A
    participant LB as Libro de B
    A->>S: Enviar solicitud de cobro
    B->>S: Aceptar solicitud
    S->>S: Autorizar y registrar una única aceptación
    A->>S: Sincronizar eventos propios
    S-->>A: Evento de cobro
    A->>LA: Aplicar evento una vez
    B->>S: Sincronizar eventos propios
    S-->>B: Evento de pago
    B->>LB: Aplicar evento una vez
```
