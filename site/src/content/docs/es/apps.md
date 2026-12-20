---
title: Apps y despliegues
description: Configura Compose o un Dockerfile, pasa variables a los servicios, investiga fallos y entiende el rollback.
---

Empieza con [tu primer despliegue](/tatu/es/quickstart/) o [conecta un repositorio existente](/tatu/es/git/). Las plantillas de bases de datos tienen una [configuración aparte](/tatu/es/databases/).

## Compose

Pon uno de `compose.yaml`, `compose.yml`, `docker-compose.yaml` o `docker-compose.yml` en la raíz del repositorio. Compose tiene prioridad sobre un Dockerfile solo. Tatu ejecuta el proyecto con el slug de la app.

Este ejemplo construye un servicio a partir del Dockerfile de tu repositorio. La app debe escuchar en `0.0.0.0:3000` dentro del contenedor y servir `/health`. El health check supone que la imagen incluye `wget`.

```yaml
services:
  web:
    build: .
    restart: unless-stopped
    ports: ["127.0.0.1:8080:3000"]
    environment:
      PORT: "3000"
      DATABASE_URL: ${DATABASE_URL:?Set DATABASE_URL in Variables}
    healthcheck:
      test: ["CMD", "wget", "-q", "-O", "-", "http://127.0.0.1:3000/health"]
      interval: 5s
      timeout: 3s
      retries: 8
```

Usa **8080** en [Dominio](/tatu/es/domains/). Mantén los workers y otros servicios internos en la red de Compose sin publicar puertos extra. Cada servicio tiene su propio estado en la cabecera de la app.

![Estados de los servicios web, worker, db y de una migración terminada](../../../../../docs/services.webp)

## Solo Dockerfile

Con solo un `Dockerfile` en la raíz, Tatu genera un único servicio llamado `app` con `restart: unless-stopped` y el archivo de entorno de la app. Por ejemplo, un repositorio con un `index.html` puede usar este servidor mínimo de demostración.

```dockerfile
FROM python:3-alpine
WORKDIR /site
COPY index.html .
CMD ["sh", "-c", "exec python -m http.server ${PORT:-8080} --bind 0.0.0.0"]
```

Define un dominio y un puerto y **despliega de nuevo**. Solo cuando hay un puerto configurado Tatu define `PORT` y mapea el mismo puerto en el host y en el contenedor. Un servicio con un puerto interno fijo distinto del puerto del host necesita Compose. Usa un servidor web de producción para un sitio real.

## Variables

Guarda un `NOMBRE=valor` por línea en **Variables**. Tatu guarda el archivo fuera del checkout, en `/srv/tatu/env/<slug>.env`, con modo `0600`. Los cambios se aplican en el **siguiente despliegue**.

![Pestaña Variables con los valores ocultos](../../../../../docs/variables.webp)

En Compose, `${DATABASE_URL}` lee un valor de ese archivo. Asígnalo en `environment` para pasarlo a un servicio. Las apps con solo Dockerfile reciben el archivo como variables de entorno en tiempo de ejecución. Ninguna de las dos formas copia el archivo en la imagen. Mantén los secretos fuera de los build arguments del Dockerfile y de los logs de build.

Las conexiones con GitHub y GitLab inician un despliegue de inmediato. Si el build necesita un valor que falta, guárdalo y despliega de nuevo.

## Despliega y verifica

Haz push a la rama seguida o pulsa **Desplegar**. Espera a que termine cualquier despliegue en cola o en curso de esta app antes de iniciar otro. Tatu obtiene la rama, resetea el checkout a su head y ejecuta Compose con `up -d --build --remove-orphans --wait --wait-timeout 60`. Los cambios hechos directamente en archivos versionados del servidor pueden sobrescribirse. Tatu ejecuta un despliegue a la vez entre todas las apps, así que dos builds nunca compiten por memoria.

La comprobación de arranque pasa cuando, en 60 segundos, todos los contenedores están en ejecución y cada uno con health check aparece como sano. Un contenedor que termina con error, queda unhealthy o sigue arrancando después de 60 segundos hace fallar el despliegue. Diez segundos después, Tatu vuelve a buscar caídas y reinicios. Sin health check, un proceso en ejecución pasa aunque todavía no sepa responder peticiones, por ejemplo mientras corren migraciones. Añade un health check que solo pase cuando la app atienda peticiones. Verifica también una petición real por el dominio.

![Pantalla de apps con un despliegue transmitiendo su log de build](../../../../../docs/apps.webp)

## Rollback

Tras un build o una comprobación de arranque fallidos, Tatu escribe en el log del despliegue las últimas 50 líneas de salida de cada servicio que falló. Después busca el despliegue correcto más reciente con commit, resetea el checkout a él y arranca las imágenes que ese despliegue ejecutó. No se reconstruye nada, así que el rollback funciona aunque la versión anterior ya no compile. Los contenedores restaurados pasan la misma comprobación de caídas. Lee el final del log del despliegue para ver `rollback to …: ok` o `failed`. El despliegue original sigue marcado como fallido incluso tras una recuperación correcta.

![Despliegue fallido seguido de un rollback](../../../../../docs/rollback.webp)

No hay commit anterior en el primer despliegue ni en una plantilla de base de datos. Un rollback reutiliza las variables actuales y los datos persistentes. No deshace migraciones de esquema ni recupera archivos borrados. Planifica [backups](/tatu/es/backups/) y migraciones compatibles hacia atrás. Corrige o revierte el cambio en Git antes de desplegar de nuevo.

Tras cada despliegue correcto, Tatu etiqueta sus imágenes como `tatu-pin/<app>:<servicio>-<commit>` y quita las etiquetas de despliegues anteriores. Después ejecuta `docker image prune -f` y `docker builder prune -f --filter until=168h`. Estos comandos eliminan imágenes sin etiqueta y caché de build sin uso desde hace una semana en todo el servidor, no solo las de Tatu. Un despliegue hecho antes de Tatu 0.16 no tiene etiquetas, así que un rollback a él reconstruye el commit.

## Logs y terminal

Usa el log del despliegue para errores de clone, build y arranque. Usa **Logs** para la salida de un servicio en ejecución. Selecciona el servicio antes de abrir **Terminal**. Los archivos escritos solo dentro del contenedor pueden desaparecer cuando se reemplaza.

![Logs del contenedor con contadores de errores y avisos](../../../../../docs/logs.webp)

![Terminal dentro del contenedor web](../../../../../docs/terminal.webp)

## Volúmenes

**Volúmenes** lista los volúmenes con nombre y las carpetas del servidor (bind mounts) de la app, con su tamaño y los servicios que montan cada uno y en qué ruta. `ro` marca un montaje de solo lectura. Docker nombra un volumen `<slug>_<nombre>`; la pestaña muestra `<nombre>`. Solo los datos en esas rutas sobreviven a un redeploy.

## Cron jobs

[Programa una petición HTTP](/tatu/es/cron/) al puerto local de la app, revisa los resultados recientes o ejecuta un job manualmente.

## Paleta de comandos

Ábrela con **⌘K** o **Ctrl+K**. Busca una app, pulsa → para ver acciones y ⌫ para volver. En la página de una app, **⇧⌘D** despliega y **⇧⌘L** abre los logs. Las acciones de base de datos incluyen **Conexión**.

![Paleta de comandos con las acciones de la app](../../../../../docs/palette.webp)

## Elimina una app

Espera a que terminen los despliegues activos y [haz backup de los datos](/tatu/es/backups/). Eliminar una app detiene sus contenedores y elimina su sitio en Caddy, el checkout, las variables, la deploy key, los logs y los registros. Los volúmenes con nombre se conservan salvo que elijas eliminar los volúmenes. Los volúmenes externos se conservan en cualquier caso. Anota los nombres de los volúmenes listados en **Volúmenes** y la configuración de conexión antes de eliminar la app. Elimina los webhooks manuales y registros DNS que ya no necesites.
