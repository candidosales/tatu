#!/usr/bin/env bash
# Memory headroom while Tatu builds a heavy app next to apps already running.
#
# One fresh tatu-bench-host container (built by run.sh), capped at MEM MiB of RAM
# plus SWAP MiB of swap. Tatu deploys two copies of examples/hello, then a
# Next.js app whose `npm install` and `next build` run inside `docker compose up
# --build`. Every second during that deploy it samples the host's cgroup.
# "Available" is the cgroup's version of MemAvailable: the cap minus memory in
# use, counting inactive file cache as free because the kernel reclaims it.
# The container has no kernel or systemd of its own: a real VM needs more.
#
# usage: TATU_TARBALL=path/to/tatu.tar.gz bench/build-ram.sh   (MEM=1024 SWAP=1024 by default)
# output: bench/results/<date>-<arch>-build-ram.md
set -euo pipefail
cd "$(dirname "$0")"

MEM=${MEM:-1024}
SWAP=${SWAP:-1024}
ARCH=$(docker info -f '{{.Architecture}}')
case $ARCH in x86_64|amd64) TARCH=x86_64 ;; *) TARCH=aarch64 ;; esac
OUT=results/$(date -u +%F)-$TARCH-build-ram.md
docker image inspect tatu-bench-host >/dev/null || { echo "build the host image first: bench/run.sh"; exit 1; }
docker build -q -t tatu-bench-host-compose - <<'EOF' >/dev/null
FROM tatu-bench-host
RUN apt-get update -q && apt-get install -y -q docker-compose-v2 >/dev/null && rm -rf /var/lib/apt/lists/*
EOF
mkdir -p results work
cp "$TATU_TARBALL" work/tatu-build-ram.tar.gz
rm -rf work/hello-app work/next-app
cp -r ../examples/hello work/hello-app
mkdir work/next-app
cat > work/next-app/Dockerfile <<'EOF'
FROM node:22-alpine
WORKDIR /app
RUN npx -y create-next-app@15 . --yes --use-npm
RUN npm run build
CMD ["npm", "start"]
EOF
cat > work/next-app/compose.yaml <<'EOF'
services:
  web:
    build: .
    restart: unless-stopped
    ports: ["127.0.0.1:3000:3000"]
EOF

host() { docker exec bench-build-ram bash -c "$1"; }
# MiB: cap minus (memory in use minus inactive file cache).
available() {
  host 'm=/sys/fs/cgroup; echo $(( ($(cat $m/memory.max) - $(cat $m/memory.current) + $(awk "/^inactive_file/{print \$2}" $m/memory.stat)) / 1048576 ))'
}
swap() { host 'echo $(( $(cat /sys/fs/cgroup/memory.swap.current) / 1048576 ))'; }

docker rm -fv bench-build-ram >/dev/null 2>&1 || true
docker run -d --privileged --cgroupns private --cpus 2 --memory "${MEM}m" --memory-swap "$((MEM + SWAP))m" \
  --name bench-build-ram -v /var/lib/docker -v "$PWD/work:/work:ro" tatu-bench-host-compose >/dev/null
trap 'docker rm -fv bench-build-ram >/dev/null 2>&1 || true' EXIT
for _ in $(seq 60); do host 'docker info >/dev/null 2>&1' && break; sleep 1; done

echo "== install Tatu, deploy two hello apps"
host "set -e; apt-get update -q >/dev/null; cd /root && tar xzf /work/tatu-build-ram.tar.gz 2>/dev/null && cd tatu && ./deploy/install.sh >/dev/null
  sed -i 's/CHANGE_ME.example.com/hooks.example.com/; s/CHANGE_ME@example.com/ops@example.com/' /srv/tatu/tatu.env
  systemctl restart tatu
  for _ in \$(seq 60); do curl -sf -o /dev/null http://127.0.0.1:5150/ && break; sleep 1; done
  for app in hello-a:8081 hello-b:8082 next:3000; do
    slug=\${app%:*}; port=\${app#*:}
    src=/work/hello-app; [[ \$slug == next ]] && src=/work/next-app
    cp -r \$src /srv/\$slug && cd /srv/\$slug && sed -i \"s/8080:80/\$port:80/\" compose.yaml
    git init -q -b main && git add -A && git -c user.name=bench -c user.email=bench@localhost commit -qm \$slug
    chown -R tatu:tatu /srv/\$slug
    tatu task app:create slug:\$slug repo:/srv/\$slug branch:main >/dev/null
  done
  tatu task deploy slug:hello-a | grep -q ' success '
  tatu task deploy slug:hello-b | grep -q ' success '" > work/build-ram-setup.log 2>&1
sleep 30
before_avail=$(available); before_swap=$(swap)
echo "   before: available ${before_avail} MiB, swap ${before_swap} MiB"

echo "== deploy the Next.js app"
host 'tatu task deploy slug:next' > work/build-ram-deploy.log 2>&1 &
deploy_pid=$!
t0=$(date +%s); min_avail=$before_avail; max_swap=$before_swap
while kill -0 $deploy_pid 2>/dev/null; do
  a=$(available); s=$(swap)
  (( a < min_avail )) && min_avail=$a
  (( s > max_swap )) && max_swap=$s
  sleep 1
done
t1=$(date +%s)
result=fail
wait $deploy_pid && grep -q ' success ' work/build-ram-deploy.log && host 'curl -sf -o /dev/null http://127.0.0.1:3000/ && curl -sf -o /dev/null http://127.0.0.1:8081/ && curl -sf -o /dev/null http://127.0.0.1:8082/' && result=pass
sleep 30
after_avail=$(available); after_swap=$(swap)
ooms=$(host 'awk "/^oom_kill /{print \$2}" /sys/fs/cgroup/memory.events')
[[ $ooms == 0 ]] || result=fail
echo "   $result in $((t1 - t0)) s, lowest available ${min_avail} MiB, swap peak ${max_swap} MiB, after ${after_avail} MiB / swap ${after_swap} MiB, OOM kills ${ooms}"

{
  echo "# Tatu build memory ($TARCH, $(date -u +%FT%TZ))"
  echo
  echo "Fresh Ubuntu 24.04 container with its own dockerd, 2 CPUs, ${MEM} MiB RAM plus ${SWAP} MiB swap. Tatu runs two nginx apps (examples/hello), then deploys a fresh create-next-app@15 project: \`npm install\` and \`next build\` inside \`docker compose up --build\`. Available is the cap minus memory in use, counting inactive file cache as free. Sampled every second during the deploy; settled values 30 s after it."
  echo
  echo "| | Available | Swap used |"
  echo "|---|---:|---:|"
  echo "| Before the deploy, two apps running | ${before_avail} MiB | ${before_swap} MiB |"
  echo "| Worst point during the build | ${min_avail} MiB | ${max_swap} MiB |"
  echo "| After the deploy, three apps running | ${after_avail} MiB | ${after_swap} MiB |"
  echo
  echo "Result: **${result}**, deploy took $((t1 - t0)) s, OOM kills ${ooms}."
} > "$OUT"
cat "$OUT"
