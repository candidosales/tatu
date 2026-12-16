---
title: Conecta Git y los webhooks
description: Conecta una GitHub App, autoriza GitLab o configura una URL de repositorio con deploy key.
---

Elige un origen en la pantalla vacía de apps o en **Nueva app**. Mantén el [túnel SSH](/tatu/es/install/#abre-el-panel) abierto durante la autorización. El navegador vuelve al panel por el túnel. Los eventos de push llegan por separado al [hostname público de webhooks](/tatu/es/install/#activa-los-webhooks).

| Origen | Primer despliegue | Endpoint de push |
|---|---|---|
| GitHub App | Al crearla | `/hooks/_github`, compartido por los repositorios conectados |
| GitLab OAuth | Al crearla | `/hooks/<slug>`, añadido por Tatu |
| URL del repositorio | Pulsa Desplegar tras configurarla | Configura tú mismo `/hooks/<slug>` en proveedores compatibles |

Elige un slug único de 1 a 63 letras minúsculas, dígitos o guiones, que empiece por letra o dígito. Tatu lo usa como nombre del proyecto Compose. Al migrar, busca proyectos existentes con ese nombre.

## GitHub

1. Selecciona **GitHub** y sigue las indicaciones de GitHub para crear la GitHub App privada.
2. Instálala en la cuenta dueña del repositorio. Elige qué repositorios puede leer Tatu.
3. De vuelta en Tatu, busca el repositorio. Revisa el slug propuesto y la rama por defecto y crea la app.
4. Abre el log del despliegue. Si falta un repositorio, revisa el acceso de la instalación desde el enlace de GitHub en **Servidor**.

Tatu usa tokens de instalación de corta duración para los clones. Un solo webhook asocia el repositorio y la rama con cada app conectada. Puedes desplegar dos ramas de un mismo repositorio con slugs distintos.

### Pasa un repositorio de GitHub existente

Para una app de GitHub con deploy key, da primero a la GitHub App acceso al mismo repositorio. Elige la acción **Pasar a la GitHub App** en la app. Tatu comprueba el acceso y elimina su deploy key local. Verifica el siguiente push por el webhook compartido y luego elimina en GitHub el hook manual obsoleto y la deploy key pública.

## GitLab

1. Elige **GitLab**. Deja `https://gitlab.com` o escribe la URL de tu instancia self-hosted.
2. Abre **Applications → Add new application** desde el formulario. Usa `tatu` como nombre y copia exactamente la redirect URI que aparece. Por ejemplo, `http://localhost:5150/api/gitlab/callback`.
3. Deja **Confidential** marcado. Selecciona `api` para gestionar los webhooks del proyecto y `read_repository` para clonar.
4. Escribe el application ID y el secret en Tatu, autoriza el acceso y elige un proyecto y una rama.

Tatu registra un webhook de push en el proyecto. Si la creación falla en este paso, comprueba que tu cuenta de GitLab pueda gestionar los webhooks del proyecto. Si desconectas GitLab antes, puede que tengas que eliminar tú mismo los hooks antiguos en GitLab.

## URL del repositorio y deploy key

Usa este flujo para preparar variables antes del primer despliegue o para conectar otro host Git.

1. Elige la opción de URL. Escribe el slug, la rama y la URL del repositorio, por ejemplo `git@github.com:owner/hello.git`.
2. Crea la app. Para SSH, añade la clave **pública** que aparece a este repositorio como deploy key de solo lectura. La clave privada se queda en el servidor.
3. Pulsa **Probar clone**. En hosts distintos de GitHub, comprueba que el usuario `tatu` del servidor ya confía en la clave verificada del host.
4. Guarda las [variables](/tatu/es/apps/#variables) y pulsa **Desplegar**.
5. Para despliegues automáticos, copia la URL del webhook y el secret de Tatu en la configuración de webhooks del repositorio. Elige eventos de push. En GitHub elige JSON y define el secret. En GitLab usa el campo secret token.

Otros hosts Git pueden usar despliegues manuales. Sus payloads de push deben seguir las convenciones de GitHub o GitLab para funcionar directamente con Tatu.

## Verifica un push

Haz push de un cambio pequeño en la rama seguida. Compara el commit en Tatu con el head de la rama. Tatu obtiene la rama configurada cuando se ejecuta el worker, así que varios push seguidos pueden desplegar el mismo head.

| Resultado de la entrega en el proveedor | Qué revisar |
|---|---|
| Ninguna entrega | Acceso al repositorio, eventos de push seleccionados y registro del webhook |
| Error de conexión o TLS | DNS, certificado y [activación de Caddy](/tatu/es/install/#activa-los-webhooks) |
| `401` | La URL, el slug y el secret deben ser de la misma integración |
| `ignored` en la respuesta | Revisa el evento, la rama y el origen. Los repositorios de GitHub App ignoran los hooks por app. |
| `202` | Revisa `deployment_id` o el `deployment_ids` del hook compartido. Una lista vacía significa que ningún repositorio y rama coincidieron. Sigue el build en Tatu. |

Estos hooks disparan despliegues. Los [webhooks de alertas](/tatu/es/configuration/#payload-del-webhook) envían notificaciones en sentido contrario.
