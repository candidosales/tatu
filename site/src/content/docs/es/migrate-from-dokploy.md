---
title: Migrar desde Dokploy
description: Prepara las apps en el mismo servidor, mueve los datos persistentes y pasa el tráfico de Traefik a Caddy con un plan de recuperación.
---

Esta guía supone que Dokploy y Tatu comparten host. Puedes preparar contenedores web independientes uno al lado del otro. Programa una ventana de mantenimiento para la transferencia final de datos, el cambio de proxy y la emisión de certificados. Ensaya antes con una copia para estimar el tiempo de inactividad.

:::caution[Antes de crear una app]
Las conexiones con GitHub App y GitLab inician un despliegue de inmediato. Guardar un dominio pide de inmediato a Caddy que ocupe los puertos públicos. Usa el flujo de URL manual del repositorio durante la preparación y no definas dominios hasta que Traefik libere los puertos 80 y 443.
:::

## Inventario y backup

1. Anota cada repositorio, commit desplegado, rama, entorno, dominio, puerto del host y puerto del contenedor. Incluye versiones de bases de datos, nombres de volúmenes, bind mounts, workers y tareas programadas.
2. [Haz backup de los datos](/tatu/es/backups/) y demuestra que puedes restaurarlos. Anota cómo reiniciar el proxy y las apps originales. Conserva la configuración antigua hasta verificar el reemplazo.
3. Congela los despliegues durante la mudanza. Desactiva los despliegues automáticos en Dokploy y pospón nuevos hooks de push. Planifica qué workers, cron jobs e integraciones externas deben seguir en pausa para evitar acciones duplicadas.

## Prepara las apps

1. [Instala Tatu](/tatu/es/install/) e inicia sesión. **Omite la activación de webhooks** mientras Traefik sirva los sitios antiguos.
2. Elige [URL del repositorio y deploy key](/tatu/es/git/#url-del-repositorio-y-deploy-key). Usa un slug único para cada app. Guarda las variables antes de pulsar Desplegar.
3. Prepara una rama de staging si hace falta. Asigna cada servicio web a un puerto loopback libre, por ejemplo `127.0.0.1:18080:3000`. Quita entradas fijas de `container_name` que choquen con contenedores existentes. Mantén desactivados los workers y las tareas programadas.
4. Usa una base de datos restaurada y aislada para las pruebas. Verifica en local la versión en ejecución, los datos y las respuestas de las páginas, por ejemplo con `curl -i http://127.0.0.1:18080/`. No toques la pestaña **Dominio**.

## Mueve los datos persistentes

Tatu usa el slug como nombre del proyecto Compose. Por eso un volumen llamado `data` puede convertirse en un volumen nuevo y vacío. Comprueba el mount real antes de permitir escrituras.

Prefiere una restauración probada en un volumen separado. Si reutilizas un volumen local compatible, detén el servicio antiguo y todo lo que escriba en él **antes** de iniciar el reemplazo. Nunca ejecutes dos servidores de base de datos sobre el mismo directorio de datos. Declara el volumen existente de forma explícita en el Compose final, cambiando el nombre del ejemplo por su nombre real en Docker.

```yaml
volumes:
  data:
    external: true
    name: existing_production_data
```

Mantén la ruta de mount actual del servicio. Confirma que las versiones del motor y el propietario de los datos coinciden. Si el nuevo servicio aparece vacío, detenlo y revisa el volumen montado y las credenciales antes de inicializar nada.

## Cambio

1. Pausa las escrituras de usuarios, los workers y las tareas programadas. Haz un último backup consistente. Restaura los datos más recientes o completa el traspaso exclusivo del volumen. Verifica los recuentos de filas esperados y los archivos subidos.
2. Detén el Traefik de Dokploy y asegúrate de que siga detenido. Con los puertos 80 y 443 libres, guarda el [dominio y el puerto local](/tatu/es/domains/) de cada app. Cada guardado recarga Caddy. `tatu task caddy:sync` puede volver a aplicar los sitios guardados y el host de webhooks.
3. Comprueba cada certificado HTTPS, una petición real a la aplicación y la versión desplegada. Prueba la conexión a la base de datos antes de reabrir las escrituras.
4. Activa solo los nuevos workers y tareas programadas. Mueve los webhooks manuales a la nueva URL y el nuevo secret y luego [verifica un push](/tatu/es/git/#verifica-un-push).

## Si el cambio falla

Mantén las escrituras en pausa. Detén los nuevos workers y cualquier base de datos de reemplazo que comparta el volumen original. Libera los puertos 80 y 443 deteniendo Caddy en este host dedicado. Restaura los datos originales si hace falta y reinicia el stack antiguo y Traefik. Verifica peticiones y datos antes de reanudar las escrituras. Si el reemplazo aceptó escrituras, concilia esos cambios antes de volver atrás.

## Retira Dokploy

Tras un periodo de observación estable y un backup nuevo verificado, elimina hooks y accesos obsoletos solo después de identificar a sus dueños. Busca otras cargas de Swarm antes de desmantelar Dokploy. Conserva la copia de recuperación según tu política de retención.
