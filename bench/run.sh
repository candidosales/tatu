#!/usr/bin/env bash
# Idle footprint of a fresh Tatu install versus a fresh Dokploy install.
#
# Each candidate gets its own throwaway "server": an Ubuntu 24.04 container
# running its own Docker daemon (privileged, 2 CPUs, 4 GB). A third, empty one
# is the baseline, so the numbers below can subtract what Docker itself costs.
# The hosts run one at a time so they never compete for the CPU.
#
# usage: bench/run.sh [tatu-version]   (default: latest release)
#        TATU_TARBALL=path/to/tatu.tar.gz bench/run.sh vX.Y.Z   (a local build, when the
#        release has no archive for this CPU; the tag is only the label in the report)
# output: bench/results/<date>-<arch>.md and .json
set -euo pipefail
cd "$(dirname "$0")"

TATU_VERSION=${1:-$(gh release view -R candidosales/tatu --json tagName -q .tagName)}
SETTLE=${SETTLE:-120}   # seconds after install before measuring
WINDOW=${WINDOW:-300}   # seconds of idle CPU sampling
ARCH=$(docker info -f '{{.Architecture}}')
case $ARCH in x86_64|amd64) TARCH=x86_64 ;; *) TARCH=aarch64 ;; esac
OUT=results/$(date -u +%F)-$TARCH
mkdir -p results work
WORK=$PWD/work

docker build -q -t tatu-bench-host - <<'EOF' >/dev/null
FROM mirror.gcr.io/library/ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update -q && apt-get install -y -q docker.io curl git openssh-client openssl \
      iproute2 procps jq ca-certificates sudo >/dev/null && rm -rf /var/lib/apt/lists/*
# No systemd in a container: this stub starts the two units the Tatu installer
# enables, with the same commands as deploy/tatu.service and caddy-override.conf.
RUN cat > /usr/local/sbin/systemctl <<'SH' && chmod +x /usr/local/sbin/systemctl
#!/bin/bash
case "$1 $2" in
  "restart caddy")
    pkill -x caddy || true; sleep 1
    nohup /usr/bin/caddy run --environ --config /srv/tatu/Caddyfile --adapter caddyfile >/var/log/caddy.log 2>&1 & ;;
  "restart tatu")
    pkill -f "tatu-cli start" || true; usermod -aG docker tatu
    (set -a; . /srv/tatu/tatu.env; set +a; cd /srv/tatu
     LOCO_ENV=production nohup runuser -u tatu -- /srv/tatu/bin/tatu-cli start >/var/log/tatu.log 2>&1 &) ;;
esac
exit 0
SH
# Anonymous Docker Hub pulls are capped at 10 an hour per IP, and Swarm retries
# a failed pull every few seconds. Google's Hub mirror serves the same digests.
RUN mkdir -p /etc/docker && echo '{"registry-mirrors":["https://mirror.gcr.io"]}' > /etc/docker/daemon.json
CMD ["bash", "-c", "rm -f /.dockerenv; dockerd >/var/log/dockerd.log 2>&1 & sleep infinity"]
EOF

host() { docker exec "bench-$1" bash -c "$2"; }

start_host() {
  docker rm -fv "bench-$1" >/dev/null 2>&1 || true
  # Its own volume for /var/lib/docker: overlay on overlay cannot unpack image layers.
  docker run -d --privileged --cgroupns private --cpus 2 --memory 4g --name "bench-$1" \
    -v /var/lib/docker -v "$WORK:/work:ro" tatu-bench-host >/dev/null
  until host "$1" 'docker info >/dev/null 2>&1'; do sleep 1; done
}

# dokploy/dokploy is only on Docker Hub, not on the mirror: pull it once here.
preload() { # host image
  docker pull -q "$2" >/dev/null && docker save "$2" | docker exec -i "bench-$1" docker load -q >/dev/null
}


# Memory as the kernel charges it to the whole host, minus reclaimable file cache
# (same rule `docker stats` uses).
mem_mb() { host "$1" 'echo $(( ($(cat /sys/fs/cgroup/memory.current) - $(awk "/^inactive_file/{print \$2}" /sys/fs/cgroup/memory.stat)) / 1048576 ))'; }
cpu_usec() { host "$1" 'awk "/^usage_usec/{print \$2}" /sys/fs/cgroup/cpu.stat'; }

measure() { # name -> json object
  local n=$1 c0 c1 mem
  sleep "$SETTLE"
  c0=$(cpu_usec "$n"); sleep "$WINDOW"; c1=$(cpu_usec "$n")
  mem=$(mem_mb "$n")
  jq -n --arg name "$n" --argjson mem "$mem" \
    --argjson cpu "$(echo "scale=2; ($c1-$c0)/($WINDOW*10000)" | bc)" \
    --argjson images "$(host "$n" 'docker image ls -q | wc -l')" \
    --argjson containers "$(host "$n" 'docker ps -q | wc -l')" \
    --argjson procs "$(host "$n" 'ps -e --no-headers | wc -l')" \
    --arg ports "$(host "$n" "ss -Htlnp | awk '{print \$4}' | sort -u | paste -sd' '")" \
    --arg parts "$(host "$n" "docker stats --no-stream --format '{{.Name}}={{.MemUsage}}' 2>/dev/null | sed 's| /.*||' | paste -sd' '; ps -C tatu-cli,caddy,dockerd,containerd -o comm=,rss= | awk '{printf \"%s=%dMiB \", \$1, \$2/1024}'")" \
    --argjson disk_mb "$(host "$n" 'du -smc /var/lib/docker /etc/dokploy /srv/tatu /usr/bin/caddy 2>/dev/null | tail -1 | cut -f1')" \
    '{name:$name, mem_mb:$mem, cpu_pct:$cpu, images:$images, containers:$containers, processes:$procs, disk_mb:$disk_mb, listening:$ports, parts:$parts}'
}

results=()

echo "== baseline"
start_host baseline
results+=("$(measure baseline | jq '. + {install_s: 0}')")
docker rm -fv bench-baseline >/dev/null

echo "== dokploy"
curl -sSL https://dokploy.com/install.sh -o "$WORK/dokploy-install.sh"
start_host dokploy
preload dokploy dokploy/dokploy:latest
t0=$(date +%s)
host dokploy 'bash /work/dokploy-install.sh' > "$WORK/dokploy-install.log" 2>&1
t1=$(date +%s)
until host dokploy 'curl -sf -o /dev/null http://127.0.0.1:3000'; do sleep 2; done
t2=$(date +%s)
ver=$(host dokploy "docker service inspect dokploy -f '{{.Spec.TaskTemplate.ContainerSpec.Image}}'" | cut -d@ -f1)
results+=("$(measure dokploy | jq --argjson i $((t1-t0)) --argjson r $((t2-t0)) --arg v "$ver" '. + {install_s:$i, ready_s:$r, version:$v}')")
docker rm -fv bench-dokploy >/dev/null

echo "== tatu $TATU_VERSION"
if [[ -n ${TATU_TARBALL:-} ]]; then
  cp "$TATU_TARBALL" "$WORK/tatu-$TARCH.tar.gz"
else
  gh release download "$TATU_VERSION" -R candidosales/tatu -p "tatu-$TARCH.tar.gz*" -D "$WORK" --clobber
  (cd "$WORK" && shasum -a 256 -c "tatu-$TARCH.tar.gz.sha256" >/dev/null)
fi
start_host tatu
t0=$(date +%s)
host tatu "set -e; apt-get update -q >/dev/null; cd /root && tar xzf /work/tatu-$TARCH.tar.gz && cd tatu && ./deploy/install.sh >/dev/null
  sed -i 's/CHANGE_ME.example.com/hooks.example.com/; s/CHANGE_ME@example.com/ops@example.com/' /srv/tatu/tatu.env
  systemctl restart tatu" > "$WORK/tatu-install.log" 2>&1
t1=$(date +%s)
until host tatu 'curl -sf -o /dev/null http://127.0.0.1:5150/'; do sleep 1; done
t2=$(date +%s)
results+=("$(measure tatu | jq --argjson i $((t1-t0)) --argjson r $((t2-t0)) --arg v "$TATU_VERSION" '. + {install_s:$i, ready_s:$r, version:$v}')")
docker rm -fv bench-tatu >/dev/null

printf '%s\n' "${results[@]}" | jq -s --arg arch "$TARCH" --arg date "$(date -u +%FT%TZ)" \
  --argjson settle "$SETTLE" --argjson window "$WINDOW" \
  '{date:$date, arch:$arch, host:"Ubuntu 24.04 container, own dockerd, 2 CPU, 4 GB", settle_s:$settle, cpu_window_s:$window, runs:.}' > "$OUT.json"

jq -r '
  (.runs | map({(.name): .}) | add) as $r
  | def row(name; f; unit): "| \(name) | \($r.tatu | f)\(unit) | \($r.dokploy | f)\(unit) | \($r.baseline | f)\(unit) |";
  "# Tatu vs Dokploy, idle footprint (\(.arch), \(.date))\n",
  "Fresh install of each on its own \(.host). Measured \(.settle_s)s after install, CPU averaged over \(.cpu_window_s)s. Baseline is the same host with only Docker running.\n",
  "| | Tatu \($r.tatu.version) | Dokploy \($r.dokploy.version | sub(".*:"; "")) | Docker only |",
  "|---|---|---|---|",
  row("RAM, whole host"; .mem_mb; " MB"),
  row("RAM above Docker baseline"; .mem_mb - $r.baseline.mem_mb; " MB"),
  row("CPU at idle (% of one core)"; .cpu_pct; "%"),
  row("Disk (images + data + binaries)"; .disk_mb; " MB"),
  row("Docker images"; .images; ""),
  row("Running containers"; .containers; ""),
  row("Processes"; .processes; ""),
  row("Install (s)"; .install_s; ""),
  row("Install until panel answers (s)"; (.ready_s // 0); ""),
  "",
  "Listening sockets:\n",
  ($r | to_entries[] | "- \(.key): `\(.value.listening)`"),
  "",
  "Per component:\n",
  ($r | to_entries[] | "- \(.key): \(.value.parts | gsub("\n"; " ") | ltrimstr(" "))")
' "$OUT.json" > "$OUT.md"
cat "$OUT.md"
