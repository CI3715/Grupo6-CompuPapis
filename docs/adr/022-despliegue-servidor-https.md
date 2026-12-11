# ADR 022: despliegue del servidor con HTTPS en Render y Neon

## Estado

Aceptada e implementada la configuración de despliegue, empaquetado Docker y resolución de URL HTTPS en clientes. La publicación efectiva en Render y Neon depende de configurar la base de datos y las variables de entorno en cada proveedor.

## Contexto

La [ADR 002](002-servidor-rust-axum.md) definió el servidor HTTP en Rust con Axum y la [ADR 003](003-base-datos-postgresql-neon.md) previó a Neon como proveedor administrado de PostgreSQL. A su vez, la [ADR 010](010-autenticacion-servidor-tauri.md) estableció el uso de `CUENTAS_CLARAS_API_URL` con valor local por defecto y la necesidad de HTTPS en un despliegue remoto.

Hasta ahora el servidor escuchaba de forma fija en `127.0.0.1:8000` y los instaladores de Tauri dependían de esa misma dirección local, lo que impedía conectar dispositivos remotos de manera segura sin exponer credenciales en el cliente.

## Decisión

Se separa el cómputo de la base de datos y se inyecta la URL pública del servidor en tiempo de compilación para los instaladores:

- **Cómputo en Render (`render.yaml` y `server/Dockerfile`)**: se despliega el binario Rust empaquetado en Docker en el plan gratuito de Render (sin tarjeta de crédito obligatoria, 750 horas al mes y HTTPS automático). El servidor lee `HOST` y `PORT` desde el entorno (por defecto `0.0.0.0` y `8000`) y expone `GET /ping` como verificación de salud. Los secretos `DATABASE_URL` y `JWT_SECRET` se configuran únicamente en el panel de Render (`sync: false`).
- **Base de datos en Neon**: se utiliza PostgreSQL administrado en Neon según la [ADR 003](003-base-datos-postgresql-neon.md), con 0.5 GB gratuitos, sin tarjeta obligatoria y conexión cifrada obligatoria (`sslmode=require`). La imagen final de Docker (`debian:bookworm-slim`) incluye `ca-certificates` para que `sqlx` con `rustls` valide los certificados TLS sin depender de OpenSSL.
- **Configuración de clientes Tauri (`config_servidor.rs` y `.github/workflows/release.yml` y `.github/workflows/release-app.yml`)**: la aplicación resuelve la URL del servidor priorizando la variable en ejecución `CUENTAS_CLARAS_API_URL`, luego el valor incrustado al compilar mediante `option_env!("CUENTAS_CLARAS_API_URL")` y finalmente el respaldo local `http://127.0.0.1:8000`. Ambos workflows toman `CUENTAS_CLARAS_API_URL` del secreto o, en su defecto, de la variable de Actions; el flujo de publicación exige esquema `https://` y nunca recibe `DATABASE_URL` ni `JWT_SECRET`.

## Alternativas consideradas

- **Fly.io**: exige registrar tarjeta de crédito incluso para el nivel gratuito.
- **Railway**: solo ofrece un crédito de prueba limitado antes de requerir pago.
- **Koyeb / Supabase**: imponen restricciones de tarjeta en ciertos planes o pausan proyectos tras periodos de inactividad.
- **Configurar la URL solo en tiempo de ejecución en los instaladores**: obligaría a los usuarios finales a definir variables de entorno o editar configuraciones locales manualmente.

## Consecuencias

- **Ventajas**: permite publicar el servidor con HTTPS automático y PostgreSQL administrado sin costo monetario inicial, manteniendo el desarrollo local aislado con Docker Compose y valores por defecto simples.
- **Limitaciones operativas**: el plan gratuito de Render suspende el servicio tras 15 minutos sin tráfico (generando arranques en frío de aproximadamente 30 a 60 segundos en la primera petición) y limita el cómputo a 750 horas mensuales.
- **Mitigación en la aplicación**: los timeouts HTTP en Tauri se ajustaron a 15 segundos de conexión y 45 segundos por petición, con mensajes claros en español cuando el servidor se está iniciando o no responde. Además, el diseño *local-first* garantiza que cuentas, movimientos, tasas, presupuestos e informes funcionen sin conexión en SQLite local.
