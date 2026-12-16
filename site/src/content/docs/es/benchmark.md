---
title: Benchmark
description: Compara el uso medido de recursos en reposo de Tatu v0.12.0 y Dokploy v0.31.12 con una base solo con Docker.
---

El 14 de diciembre de 2026, el host de prueba en reposo usó **125 MiB con Tatu** y **729 MiB con Dokploy**. No se desplegó ninguna app de usuario. Estas cifras describen las versiones y el entorno de prueba de abajo. Consulta [Instalación](/tatu/es/install/) para los requisitos de la release actual.

## Resultados

| Medida | Tatu v0.12.0 | Dokploy v0.31.12 | Solo Docker |
|---|---:|---:|---:|
| Memoria del host | 125 MiB | 729 MiB | 41 MiB |
| CPU en reposo, un núcleo | 0,73% | 1,10% | 0,16% |
| Disco en las rutas medidas | 73 MiB | 5.965 MiB | 1 MiB |
| Imágenes Docker | 0 | 4 | 0 |
| Contenedores en ejecución | 0 | 3 | 0 |
| Procesos | 10 | 30 | 7 |
| Tiempo hasta que respondió el panel | 10 s | 50 s | — |
| Listeners TCP públicos | Ninguno | 80, 443, 3000, 2377, 7946 | Ninguno |

## ¿Qué significan 57 MiB?

El snapshot de procesos registró 23 MiB de memoria residente (RSS) para Tatu y 34 MiB para Caddy. Sumados dan **57 MiB**. El RSS puede incluir páginas compartidas. La medida del host usa la memoria del cgroup menos la caché de archivos inactiva. El host solo con Docker midió 233 MiB en una ejecución y 41 MiB en la siguiente con este motor, así que estos resultados no restan una base.

El Docker anidado informó memoria cero para los contenedores de Dokploy, así que no hay una cifra de procesos comparable para Dokploy. Usa las filas del host para comparar las dos instalaciones. Los campos brutos usan el sufijo `_mb`, pero el script divide la memoria entre 1.048.576 y usa `du -m` para el disco.

## Cómo se hizo la prueba

Cada ejecución usó su propio contenedor Ubuntu 24.04 privilegiado en Apple Silicon con el motor Kiri Docker, un daemon Docker privado, dos CPU y 4 GB de memoria. Las ejecuciones fueron secuenciales. El script esperó 120 segundos tras la instalación y luego promedió la CPU durante 300 segundos.

- **Instalación**: el archivo de la release de Tatu ya estaba descargado y la imagen principal de Dokploy ya estaba cargada. El cronómetro paró cuando una petición HTTP local tuvo éxito. Excluye DNS, emisión de certificados y primer despliegue.
- **Disco**: el script contó el almacenamiento de Docker, `/etc/dokploy`, `/srv/tatu` y el ejecutable de Caddy. No midió el sistema operativo completo.
- **Puertos**: la prueba registró los sockets TCP en escucha. Tatu tenía listeners loopback en 2019 y 5150. Activar un sitio de webhooks o un dominio de app cambia el resultado. Las reglas de firewall son aparte.
- **Arquitectura**: esta ejecución usó aarch64 y un build local del archivo v0.12.0. Las releases empaquetadas son para x86_64.
- **Cargas**: la prueba no mide picos de build, rendimiento de la aplicación ni capacidad de producción. Dimensiona tu servidor para tus propias apps y builds.

## Reproduce la medición

Revisa el [script del benchmark](https://github.com/candidosales/tatu/blob/main/bench/run.sh), el [JSON bruto](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-14-aarch64.json) y el [informe generado](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-14-aarch64.md). Usa una máquina de prueba dedicada con Docker, GitHub CLI, Bash, jq, bc y shasum. El script inicia contenedores privilegiados. Comprueba que la release elegida tenga un archivo para tu máquina.

Desde la raíz del repositorio, `bench/run.sh` elige la release más reciente de Tatu. Pasa una etiqueta de release para elegir otra versión. Define `TATU_TARBALL` con un archivo local cuando la release no tenga uno para tu CPU. El instalador de Dokploy descarga su versión actual, así que anota ambas versiones y guarda la salida antes de repetir una ejecución el mismo día.

## Comparación

La prueba cubre solo Tatu y Dokploy. Para una visión general de funciones que incluye Coolify, Openship y Temps, consulta la [comparación del proyecto](https://github.com/candidosales/tatu#compared). Los requisitos de RAM publicados y los tamaños de planes en la nube describen cargas distintas y no sustituyen al uso medido en reposo.
