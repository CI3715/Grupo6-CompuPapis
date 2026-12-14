# ADR 022: despliegue del servidor con HTTPS en Render y Neon

## Estado

Aceptada e implementada para el cierre del proyecto (`v1.2.0`, publicada el 14 de diciembre de 2026). El servicio en Render respondió `ok` en `GET /ping` por HTTPS (desplegado inicialmente desde `integration/e10-final`, commit `41b4f0e`), Neon respondió `SELECT 1` por HTTPS, `CUENTAS_CLARAS_API_URL` se configuró en GitHub Actions y la aplicación Tauri en desarrollo verificó el ping HTTPS. Queda pendiente acreditar el registro e inicio de sesión contra Neon desde los instaladores publicados de `v1.2.0`. Ver también [ADR 030](030-empaquetado-distribucion-appimage.md).

## Contexto

La [ADR 002](002-servidor-rust-axum.md) definió el servidor HTTP en Rust con Axum y la [ADR 003](003-base-datos-postgresql-neon.md) previó a Neon como proveedor administrado de PostgreSQL. A su vez, la [ADR 010](010-autenticacion-servidor-tauri.md) estableció el uso de `CUENTAS_CLARAS_API_URL` con valor local por defecto y la necesidad de HTTPS en un despliegue remoto.

Hasta ahora el servidor escuchaba de forma fija en `127.0.0.1:8000` y los instaladores de Tauri dependían de esa misma dirección local, lo que impedía conectar dispositivos remotos de manera segura sin exponer credenciales en el cliente.

## Decisión

Se separa el cómputo de la base de datos y se inyecta la URL pública del servidor en tiempo de compilación para los instaladores:

- **Cómputo en Render (`render.yaml` y `server/Dockerfile`)**: se despliega el binario Rust empaquetado en Docker en el plan gratuito de Render (plan gratuito y HTTPS automático). El servidor lee `HOST` y `PORT` desde el entorno (por defecto `0.0.0.0` y `8000`) y expone `GET /ping` como verificación de salud. Los secretos `DATABASE_URL` y `JWT_SECRET` se configuran únicamente en el panel de Render (`sync: false`).
- **Base de datos en Neon**: se utiliza PostgreSQL administrado en Neon según la [ADR 003](003-base-datos-postgresql-neon.md), con conexión cifrada (`sslmode=require`). La imagen final de Docker (`debian:bookworm-slim`) incluye `ca-certificates` para que `sqlx` con `rustls` valide los certificados TLS sin depender de OpenSSL.
- **Configuración de clientes Tauri (`config_servidor.rs` y `.github/workflows/release.yml` y `.github/workflows/release-app.yml`)**: la aplicación resuelve la URL del servidor priorizando la variable en ejecución `CUENTAS_CLARAS_API_URL`, luego el valor incrustado al compilar mediante `option_env!("CUENTAS_CLARAS_API_URL")` y finalmente el respaldo local `http://127.0.0.1:8000`. Ambos workflows toman `CUENTAS_CLARAS_API_URL` del secreto o, en su defecto, de la variable de Actions; el flujo de publicación exige esquema `https://` y nunca recibe `DATABASE_URL` ni `JWT_SECRET`.

La dirección pública actual es `https://cuentas-claras-server-dbo7.onrender.com`. El secreto de Actions contiene esta URL pública; `DATABASE_URL` y `JWT_SECRET` permanecen en Render. La respuesta de `/ping` no acredita por sí sola la conexión del servidor con Neon.

## Alternativas consideradas

- **Fly.io**: exige registrar tarjeta de crédito incluso para el nivel gratuito.
- **Railway**: solo ofrece un crédito de prueba limitado antes de requerir pago.
- **Koyeb / Supabase**: imponen restricciones de tarjeta en ciertos planes o pausan proyectos tras periodos de inactividad.
- **Configurar la URL solo en tiempo de ejecución en los instaladores**: obligaría a los usuarios finales a definir variables de entorno o editar configuraciones locales manualmente.

## Consecuencias

- **Ventajas**: permite publicar el servidor con HTTPS automático y PostgreSQL administrado sin costo monetario inicial, manteniendo el desarrollo local aislado con Docker Compose y valores por defecto simples.
- **Limitaciones operativas**: el plan gratuito de Render suspende el servicio tras 15 minutos sin tráfico (generando arranques en frío de aproximadamente 30 a 60 segundos en la primera petición); las cuotas y condiciones dependen del proveedor.
- **Mitigación en la aplicación**: los timeouts HTTP en Tauri se ajustaron a 15 segundos de conexión y 45 segundos por petición, con mensajes claros en español cuando el servidor se está iniciando o no responde. Además, el diseño *local-first* garantiza que cuentas, movimientos, tasas, presupuestos e informes funcionen sin conexión en SQLite local.
