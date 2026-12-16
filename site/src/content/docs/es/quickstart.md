---
title: Despliega tu primera app
description: Publica un sitio pequeño desde Git, pruébalo en local y verifica los despliegues automáticos por HTTPS.
---

Empieza con un [panel funcionando y un hostname de webhook](/tatu/es/install/), un repositorio de GitHub o GitLab al que puedas hacer push y un registro DNS de `hello.example.com` que apunte a tu servidor. Sustituye tu propio dominio en toda la guía.

## 1. Añade tres archivos

Copia los tres archivos de [examples/hello](https://github.com/candidosales/tatu/tree/main/examples/hello) en la raíz de un repositorio vacío, o créalos a continuación. Mantén los archivos juntos en la raíz para que Tatu encuentre `compose.yaml`. El ejemplo construye un sitio estático y lo publica en el puerto `8080` de la interfaz loopback del servidor. Elige otro puerto libre del host si hace falta.

**index.html**

```html
<!doctype html>
<html lang="en">
  <title>Hello from Tatu</title>
  <h1>First deploy</h1>
</html>
```

**Dockerfile**

```dockerfile
FROM nginx:alpine
COPY index.html /usr/share/nginx/html/index.html
```

**compose.yaml**

```yaml
services:
  web:
    build: .
    restart: unless-stopped
    ports:
      - "127.0.0.1:8080:80"
```

Si Docker está instalado en tu equipo, puedes probar el ejemplo antes del push. Ejecuta estos comandos en el nuevo repositorio y espera que el HTML contenga `First deploy`.

```sh
docker compose up -d --build --wait --wait-timeout 60
curl -fsS http://127.0.0.1:8080/
docker compose down
```

Haz commit y push de los tres archivos a tu rama por defecto. Con Compose presente, Tatu usa el puerto publicado en este archivo. Nginx escucha en el puerto 80 dentro del contenedor.

## 2. Conecta y despliega

1. Abre el panel por el túnel SSH. Elige **GitHub** o **GitLab** en la pantalla vacía de apps, o pulsa **Nueva app**.
2. [Conecta tu proveedor Git](/tatu/es/git/) y da acceso al repositorio.
3. Elige el repositorio, confirma la rama y usa `hello` como slug de la app. Crear la app inicia el primer despliegue.
4. Sigue el log del build. Espera un despliegue correcto y un servicio `web` en ejecución.

![Un despliegue transmitiendo su log de build](../../../../../docs/apps.webp)

En el **servidor**, prueba el sitio antes de añadir un dominio.

```sh
curl -fsS http://127.0.0.1:8080/
```

Busca `First deploy` en el HTML. Si no aparece, revisa [problemas de build y de puertos](/tatu/es/troubleshooting/) antes de cambiar el DNS.

## 3. Publica el sitio

Abre **Dominio**, escribe `hello.example.com` y el puerto local `8080`, deja HTTPS activado y guarda. Cuando Caddy obtenga el certificado, abre el dominio en tu equipo. Deberías ver **First deploy**.

![Pestaña Dominio con el puerto del host y la configuración de Caddy](../../../../../docs/domain.webp)

## 4. Comprueba que los push funcionan

Cambia el título a `Second deploy`, haz commit y push a la misma rama. No toques el botón Desplegar. Debe aparecer un despliegue nuevo con el nuevo commit. Recarga la página pública y confirma el nuevo título.

Si un despliegue manual funciona pero un push no hace nada, [revisa la entrega del webhook](/tatu/es/git/#verifica-un-push).

## Siguientes pasos

- [Configura variables, health checks y rollback](/tatu/es/apps/).
- [Conecta una base de datos](/tatu/es/databases/) o [programa un job HTTP](/tatu/es/cron/).
- [Configura alertas](/tatu/es/alerts/) y [planifica backups](/tatu/es/backups/) antes de guardar datos reales.
- ¿Terminaste de probar? [Elimina la app de demostración](/tatu/es/apps/#elimina-una-app) y su registro DNS.
