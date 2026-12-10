import json, datetime as dt
now = dt.datetime.now(dt.timezone.utc)
def d(i, status, mins):
    t = (now - dt.timedelta(minutes=mins)).isoformat()
    return dict(id=i, status=status, trigger="push", commit="a1b2c3d", created_at=t, started_at=t, finished_at=t)
def app(slug, domain, branch, hist):
    return dict(slug=slug, repo_url=f"https://github.com/acme/{slug}.git", branch=branch, domain=domain, port=3000,
                https=True, webhook_url=f"https://hooks.example.com/hooks/{slug}", github_repo=f"acme/{slug}",
                gitlab_repo=None, deployments=[d(i, s, m) for i, (s, m) in enumerate(hist)])
S, F = "success", "failed"
apps = [
    app("storefront", "shop.acme.dev", "main", [(S, 4), (S, 90), (S, 300), (F, 310), (S, 1500), (S, 3000), (S, 6000), (S, 9000)]),
    app("api", "api.acme.dev", "main", [(F, 12), (S, 200), (S, 800), (S, 2000), (S, 4000), (S, 7000)]),
    app("blog", "blog.acme.dev", "main", [(S, 60*26), (S, 60*72), (S, 60*200)]),
    app("status-page", "status.acme.dev", "production", [(S, 60*24*6), (S, 60*24*20)]),
    app("worker", None, "main", [(S, 35), (S, 400), (F, 410), (S, 900), (S, 1900)]),
]
for n, a in enumerate(apps):
    for i, x in enumerate(a["deployments"]): x["id"] = 100 * n + i
checks = [dict(level="ok", code=c, args=a, fix=None) for c, a in
          [("docker", ["27.3.1"]), ("caddy", ["2.8.4"]), ("disk", ["31"]), ("no_open_ports", [])]]
open("/tmp/readme-apps.json", "w").write(json.dumps(apps))
open("/tmp/readme-checks.json", "w").write(json.dumps(checks))
