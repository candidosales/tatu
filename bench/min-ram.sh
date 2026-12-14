#!/usr/bin/env bash
# Smallest host memory where Tatu installs, deploys examples/hello and keeps serving.
#
# Each step is a fresh tatu-bench-host container (built by run.sh) capped at that
# memory with no swap. A step passes when the deploy prints success, the app and
# the panel answer, and the kernel killed nothing for lack of memory.
# The container has no kernel or systemd of its own: a real VM needs more.
#
# usage: TATU_TARBALL=path/to/tatu.tar.gz bench/min-ram.sh   (LIMITS="1024 512 256" to choose steps, in MiB)
# output: bench/results/<date>-<arch>-min-ram.md
set -euo pipefail
cd "$(dirname "$0")"

LIMITS=${LIMITS:-"1024 512 384 256 192 128"}
ARCH=$(docker info -f '{{.Architecture}}')
case $ARCH in x86_64|amd64) TARCH=x86_64 ;; *) TARCH=aarch64 ;; esac
OUT=results/$(date -u +%F)-$TARCH-min-ram.md
docker image inspect tatu-bench-host >/dev/null || { echo "build the host image first: bench/run.sh"; exit 1; }
# Deploys run `docker compose`, which the idle benchmark never needed.
docker build -q -t tatu-bench-host-compose - <<'EOF' >/dev/null
FROM tatu-bench-host
RUN apt-get update -q && apt-get install -y -q docker-compose-v2 >/dev/null && rm -rf /var/lib/apt/lists/*
EOF
mkdir -p results work
cp "$TATU_TARBALL" work/tatu-min-ram.tar.gz
cp -r ../examples/hello work/hello-app

host() { docker exec bench-min-ram bash -c "$1"; }

rows=()
for mb in $LIMITS; do
  echo "== ${mb} MiB"
  docker rm -fv bench-min-ram >/dev/null 2>&1 || true
  docker run -d --privileged --cgroupns private --cpus 2 --memory "${mb}m" --memory-swap "${mb}m" \
    --name bench-min-ram -v /var/lib/docker -v "$PWD/work:/work:ro" tatu-bench-host-compose >/dev/null
  for _ in $(seq 60); do host 'docker info >/dev/null 2>&1' && break; sleep 1; done

  result=fail
  if host "set -e; apt-get update -q >/dev/null; cd /root && tar xzf /work/tatu-min-ram.tar.gz 2>/dev/null && cd tatu && ./deploy/install.sh >/dev/null
      sed -i 's/CHANGE_ME.example.com/hooks.example.com/; s/CHANGE_ME@example.com/ops@example.com/' /srv/tatu/tatu.env
      systemctl restart tatu
      for _ in \$(seq 60); do curl -sf -o /dev/null http://127.0.0.1:5150/ && break; sleep 1; done
      cp -r /work/hello-app /srv/hello && cd /srv/hello && git init -q -b main && git add -A
      git -c user.name=bench -c user.email=bench@localhost commit -qm hello && chown -R tatu:tatu /srv/hello
      tatu task app:create slug:hello repo:/srv/hello branch:main >/dev/null
      tatu task deploy slug:hello | tee /dev/stderr | grep -q ' success '
      sleep 30
      curl -sf http://127.0.0.1:8080/ >/dev/null && curl -sf -o /dev/null http://127.0.0.1:5150/" > "work/min-ram-$mb.log" 2>&1; then
    result=pass
  fi
  ooms=$(host 'awk "/^oom_kill /{print \$2}" /sys/fs/cgroup/memory.events' 2>/dev/null || echo "?")
  peak=$(host 'echo $(( $(cat /sys/fs/cgroup/memory.peak) / 1048576 ))' 2>/dev/null || echo "?")
  now=$(host 'echo $(( ($(cat /sys/fs/cgroup/memory.current) - $(awk "/^inactive_file/{print \$2}" /sys/fs/cgroup/memory.stat)) / 1048576 ))' 2>/dev/null || echo "?")
  [[ $ooms == 0 ]] || result=fail
  echo "   $result, peak ${peak} MiB, after deploy ${now} MiB, OOM kills ${ooms}"
  rows+=("| ${mb} MiB | ${result} | ${peak} MiB | ${now} MiB | ${ooms} |")
  docker rm -fv bench-min-ram >/dev/null
done

{
  echo "# Tatu minimum memory ($TARCH, $(date -u +%FT%TZ))"
  echo
  echo "Fresh Ubuntu 24.04 container with its own dockerd, 2 CPUs, memory capped with no swap. Install Tatu, deploy examples/hello (nginx:alpine build), wait 30 s, check the app and the panel answer. Peak includes file cache the kernel can reclaim."
  echo
  echo "| Memory cap | Result | Peak | In use after deploy | OOM kills |"
  echo "|---|---|---:|---:|---:|"
  printf '%s\n' "${rows[@]}"
} > "$OUT"
cat "$OUT"
