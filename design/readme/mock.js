// Fictional panel for README screenshots: fakes the API, the log streams and
// the terminal so every page renders without a server, apps or Docker.
;(() => {
  const now = Date.now()
  const ago = (m) => new Date(now - m * 60000).toISOString()
  const dep = (id, status, mins, trigger = 'push', commit = 'a1b2c3d') => ({
    id, status, trigger, commit,
    created_at: ago(mins), started_at: ago(mins), finished_at: status === 'running' ? null : ago(mins - 1),
  })
  const app = (slug, domain, deployments, port = 3000) => ({
    slug, repo_url: `git@github.com:acme/${slug}.git`, branch: 'main', domain, port, https: true,
    webhook_url: `https://hooks.acme.dev/hooks/${slug}`, source: { kind: 'github', repo: `acme/${slug}` },
    deployments,
  })
  const apps = [
    app('storefront', 'shop.acme.dev', [dep(118, 'failed', 3, 'push', 'f4e5d6c'), dep(117, 'success', 95), dep(116, 'success', 300), dep(115, 'success', 1500), dep(114, 'success', 3000)]),
    app('api', 'api.acme.dev', [dep(208, 'running', 0), dep(207, 'success', 200), dep(206, 'success', 800), dep(205, 'failed', 805), dep(204, 'success', 2000)], 8080),
    app('blog', 'blog.acme.dev', [dep(305, 'success', 60 * 26), dep(304, 'success', 60 * 72)]),
    app('status-page', 'status.acme.dev', [dep(402, 'success', 60 * 24 * 6), dep(401, 'success', 60 * 24 * 20)]),
  ]
  const services = {
    storefront: [
      { name: 'web', state: 'running', exit_code: null, port: 3000 },
      { name: 'worker', state: 'running', exit_code: null, port: null },
      { name: 'db', state: 'running', exit_code: null, port: null },
      { name: 'migrate', state: 'exited', exit_code: null, port: null },
    ],
  }
  const t = (s) => new Date(now - s * 1000).toISOString().replace('Z', '123456Z')
  const deployLog = {
    118: [
      '$ git -C /srv/tatu/apps/storefront fetch origin main',
      'From github.com:acme/storefront',
      '   9c8b7a6..f4e5d6c  main -> origin/main',
      '$ git -C /srv/tatu/apps/storefront reset --hard f4e5d6c',
      'HEAD is now at f4e5d6c Checkout: pay with Pix',
      '$ docker compose -p storefront up -d --build --wait',
      '#7 [web 4/6] RUN npm ci',
      '#7 DONE 14.2s',
      '#8 [web 5/6] RUN npm run build',
      '#8 DONE 21.7s',
      ' Container storefront-db-1  Running',
      ' Container storefront-web-1  Started',
      'web crashed after start: Error: PIX_KEY is not set (exit 1)',
      'rolling back to 9c8b7a6',
      '$ docker compose -p storefront up -d --build --wait',
      ' Container storefront-web-1  Healthy',
      'rollback to 9c8b7a6: ok',
    ],
    208: [
      '$ git -C /srv/tatu/apps/api fetch origin main',
      '   3d2c1b0..7e6f5a4  main -> origin/main',
      '$ git -C /srv/tatu/apps/api reset --hard 7e6f5a4',
      'HEAD is now at 7e6f5a4 Rate limit per token',
      '$ docker compose -p api up -d --build --wait',
      '#5 [api 2/5] COPY Cargo.toml Cargo.lock ./',
      '#5 DONE 0.1s',
      '#6 [api 3/5] RUN cargo build --release',
      '#6 41.3    Compiling tower-http v0.6.2',
      '#6 44.8    Compiling api v0.9.0 (/src)',
    ],
  }
  const appLog = [
    `web-1     | ${t(64)} INFO  listening on :3000`,
    `worker-1  | ${t(60)} INFO  queue ready, 3 jobs waiting`,
    `web-1     | ${t(52)} INFO  GET /products 200 18ms`,
    `web-1     | ${t(47)} INFO  GET /cart 200 9ms`,
    `worker-1  | ${t(41)} INFO  sent order confirmation #48213`,
    `web-1     | ${t(33)} WARN  slow query: products.search took 812ms`,
    `web-1     | ${t(28)} INFO  POST /checkout 201 142ms`,
    `db-1      | ${t(25)} LOG:  checkpoint complete: wrote 213 buffers`,
    `worker-1  | ${t(19)} ERROR payment webhook retry 2/5: timeout`,
    `web-1     | ${t(12)} INFO  GET /products/42 200 11ms`,
    `worker-1  | ${t(6)} INFO  payment webhook delivered`,
    `web-1     | ${t(2)} INFO  GET /health 200 1ms`,
  ]
  const checks = [
    { level: 'ok', code: 'docker', args: ['27.3.1'], fix: null },
    { level: 'ok', code: 'caddy', args: ['2.8.4'], fix: null },
    { level: 'ok', code: 'disk', args: ['41'], fix: null },
    { level: 'ok', code: 'no_open_ports', args: [], fix: null },
  ]
  const security = {
    os: 'Ubuntu 24.04.1 LTS', host: 'vps-1',
    ports: [
      { port: 22, process: 'sshd', reach: 'public', expected: true },
      { port: 80, process: 'caddy', reach: 'public', expected: true },
      { port: 443, process: 'caddy', reach: 'public', expected: true },
      { port: 5150, process: 'tatu', reach: 'local', expected: true },
    ],
    ufw: 'active',
    ssh: { port: 22, password: false, root: 'no', max_tries: 3, keys: [{ kind: 'ED25519', fingerprint: 'SHA256:q8Xv…9fK', comment: 'laptop' }], revert_in: null },
    fail2ban: { active: true, configured: true, max_retry: 5, find_min: 10, ban_min: 60, ignore: [], banned: [{ ip: '203.0.113.7', until: ago(-40) }] },
    updates: [
      { name: 'openssl', current: '3.0.13-0ubuntu3.4', new: '3.0.13-0ubuntu3.5', security: true },
      { name: 'curl', current: '8.5.0-2ubuntu10.5', new: '8.5.0-2ubuntu10.6', security: false },
    ],
    reboot: false, auto_updates: true,
    sessions: [{ user: 'deploy', tty: 'pts/0', from: '198.51.100.24', since: ago(20) }],
    failed: [{ ip: '203.0.113.7', count: 214, users: ['root', 'admin'] }, { ip: '192.0.2.55', count: 37, users: ['ubuntu'] }],
  }
  const rule = (key, now, firing = []) => ({ key, on: true, now, firing })
  const alerts = {
    recipient: 'ops@acme.dev', sender: 'alerts@acme.dev', provider: 'resend', key_hint: 'x9Qa',
    cloudflare_account: '', cpu_pct: 90, mem_pct: 90, every_secs: 60,
    rules: [rule('cpu', 23), rule('memory', 61), rule('disk', 41), rule('services', null), rule('apps', null), rule('deploy', null), rule('ports', null)],
  }
  const env = 'DATABASE_URL=postgres://storefront@db/storefront\nREDIS_URL=redis://cache:6379\nPIX_KEY=\nSTRIPE_SECRET=sk_live_51N…\nNODE_ENV=production\n'

  // Next runs at 03:00 UTC from tomorrow, so the dates never look stale.
  const at3 = (d) => { const x = new Date(now); x.setUTCDate(x.getUTCDate() + d); x.setUTCHours(3, 0, 0, 0); return x.toISOString() }
  const run = (id, status, ms, mins, body = null, trigger = 'schedule') => ({ id, status, ok: status < 400, ms, body, trigger, created_at: ago(mins) })
  const cron = {
    target: '127.0.0.1:3000',
    jobs: [
      { id: 1, title: 'Nightly sales report', path: '/cron/report', schedule: '0 3 * * *', timezone: 'UTC', enabled: true,
        next: [at3(1), at3(2), at3(3)],
        runs: [run(42, 200, 182, 60 * 9, '{"orders":318,"sent":"finance@acme.dev"}'), run(41, 500, 2041, 60 * 33), run(40, 200, 176, 60 * 57)] },
      { id: 2, title: 'Expire abandoned carts', path: '/cron/carts', schedule: '*/15 * * * *', timezone: 'UTC', enabled: true,
        next: [at3(1), at3(1), at3(1)], runs: [run(90, 200, 41, 6)] },
      { id: 3, title: 'Rebuild sitemap', path: '/cron/sitemap', schedule: '0 4 * * 1', timezone: 'UTC', enabled: false,
        next: [at3(7), at3(14), at3(21)], runs: [] },
    ],
  }

  const routes = [
    [/^\/api\/apps\/([^/]+)\/cron$/, () => cron],
    [/^\/api\/cron\/preview$/, () => ({ next: cron.jobs[0].next })],
    [/^\/api\/templates$/, () => [['postgres', 'Postgres', '17'], ['mysql', 'MySQL', '8.4'], ['mariadb', 'MariaDB', '11.4'], ['mongodb', 'MongoDB', '8'], ['redis', 'Redis', '7']].map(([id, name, version]) => ({ id, name, version }))],
    [/^\/api\/apps$/, () => apps],
    [/^\/api\/apps\/([^/]+)\/services$/, (m) => services[m[1]] ?? [{ name: 'web', state: 'running', exit_code: null, port: 3000 }]],
    [/^\/api\/apps\/([^/]+)\/env$/, () => env],
    [/^\/api\/apps\/([^/]+)$/, (m) => apps.find((a) => a.slug === m[1])],
    [/^\/api\/server$/, () => checks],
    [/^\/api\/server\/security$/, () => security],
    [/^\/api\/alerts$/, () => alerts],
    [/^\/api\/github$/, () => ({ connected: true, manage_url: 'https://github.com/settings/installations', account: 'acme', repos: 4 })],
    [/^\/api\/gitlab$/, () => ({ connected: false, username: null, base_url: null })],
    [/^\/api\/session$/, (m, init) => (init?.method === 'POST' ? { step: 'code' } : { user: 'deploy', tty: 'pts/0', from: '198.51.100.24', since: ago(20) })],
  ]
  const real = window.fetch
  window.fetch = async (input, init) => {
    const url = new URL(typeof input === 'string' ? input : input.url, location.href)
    if (!url.pathname.startsWith('/api/')) return real(input, init)
    for (const [re, f] of routes) {
      const m = url.pathname.match(re)
      if (m) {
        const body = f(m, init)
        return typeof body === 'string'
          ? new Response(body, { headers: { 'Content-Type': 'text/plain' } })
          : new Response(JSON.stringify(body ?? {}), { headers: { 'Content-Type': 'application/json' } })
      }
    }
    return new Response(null, { status: 204 })
  }

  window.EventSource = class extends EventTarget {
    constructor(url) {
      super()
      const dep = url.match(/deployments\/(\d+)\/log/)
      const lines = dep ? deployLog[dep[1]] ?? ['$ docker compose up -d --build --wait', ' Container web-1  Healthy'] : appLog
      setTimeout(() => {
        this.onopen?.()
        this.onmessage?.({ data: JSON.stringify(lines.join('\n') + '\n') })
        if (dep && dep[1] !== '208') this.dispatchEvent(new Event('end'))
      }, 50)
    }
    close() {}
  }

  window.WebSocket = class {
    static OPEN = 1
    readyState = 1
    constructor() {
      const out = [
        '/app # ls',
        'Dockerfile  dist  node_modules  package.json  src',
        '/app # node -v',
        'v22.11.0',
        '/app # npm run db:status',
        '',
        '> storefront@2.4.0 db:status',
        '> prisma migrate status',
        '',
        '14 migrations found in prisma/migrations',
        'Database schema is up to date!',
        '/app # ',
      ].join('\r\n')
      setTimeout(() => {
        this.onopen?.()
        this.onmessage?.({ data: new TextEncoder().encode(out).buffer })
      }, 50)
    }
    send() {}
    close() {}
  }
})()
