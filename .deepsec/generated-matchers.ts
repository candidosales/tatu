import { compileDeclarativeMatchers, type DeepsecPlugin } from "deepsec/config";

const specs = [
  {
    "version": 1,
    "slug": "loco-dto-ts-export",
    "description": "ts_rs-exported DTO structs that define the JSON body the session-authenticated panel API serializes to the SPA.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/dtos/*.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "loco-rs"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "#\\[ts\\(export, export_to = \"\\.\\./frontend/src/bindings/\"\\)\\]",
        "label": "ts-rs exported panel DTO"
      },
      {
        "source": "#\\[derive\\([^)]*Serialize[^)]*TS[^)]*\\)\\]",
        "label": "serde + TS derive on a response type"
      }
    ],
    "examples": [
      "#[ts(export, export_to = \"../frontend/src/bindings/\")]",
      "#[derive(Serialize, TS)]"
    ],
    "closesSurfaceIds": [
      "panel-json-api"
    ]
  },
  {
    "version": 1,
    "slug": "dto-secret-field-exposure",
    "description": "Response DTO fields that carry webhook signing secrets or stored-key hints out of the server.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/dtos/*.rs",
      "src/models/alerts.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "pub webhook_secret: Option<String>",
        "label": "webhook secret in a serialized struct"
      },
      {
        "source": "pub (key_hint|slack_hint): Option<String>",
        "label": "credential hint field"
      }
    ],
    "examples": [
      "pub webhook_secret: Option<String>,",
      "pub key_hint: Option<String>,",
      "pub slack_hint: Option<String>,"
    ],
    "closesSurfaceIds": [
      "panel-json-api"
    ]
  },
  {
    "version": 1,
    "slug": "totp-code-verification",
    "description": "RFC 6238 TOTP secret generation and code verification used by the second sign-in step.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/data/totp.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "ring"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "HMAC_SHA1_FOR_LEGACY_USE_ONLY",
        "label": "TOTP HMAC key construction"
      },
      {
        "source": "pub fn verify\\(secret: &str, code: &str, unix: i64\\)",
        "label": "TOTP verify entry point"
      },
      {
        "source": "otpauth://totp/",
        "label": "enrollment URI carrying the shared secret"
      }
    ],
    "examples": [
      "let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, &key);",
      "pub fn verify(secret: &str, code: &str, unix: i64) -> Option<i64> {",
      "let uri = format!(\"otpauth://totp/Tatu:{label}?secret={secret}&issuer=Tatu\");"
    ],
    "closesSurfaceIds": [
      "session-sign-in"
    ]
  },
  {
    "version": 1,
    "slug": "user-credential-primitives",
    "description": "User model credential primitives: password check, TOTP confirmation, API-key lookup and rotation.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/models/users.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "loco-rs",
        "sea-orm"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "pub fn verify_password\\(&self, password: &str\\) -> bool",
        "label": "password verification"
      },
      {
        "source": "pub async fn confirm_totp\\(",
        "label": "TOTP enrollment confirmation"
      },
      {
        "source": "pub async fn find_by_api_key\\(",
        "label": "bearer API-key lookup"
      },
      {
        "source": "self\\.api_key = ActiveValue::set\\(format!\\(\"lo-\\{\\}\", Uuid::new_v4\\(\\)\\)\\)",
        "label": "API key rotation"
      }
    ],
    "excludeFilePatterns": [
      "src/models/_entities/**"
    ],
    "examples": [
      "pub fn verify_password(&self, password: &str) -> bool {",
      "pub async fn confirm_totp(",
      "pub async fn find_by_api_key(db: &DatabaseConnection, api_key: &str) -> ModelResult<Self> {",
      "self.api_key = ActiveValue::set(format!(\"lo-{}\", Uuid::new_v4()));"
    ],
    "closesSurfaceIds": [
      "session-sign-in",
      "mcp-agent-tools"
    ]
  },
  {
    "version": 1,
    "slug": "git-source-webhook-routing",
    "description": "Source enum that decides which webhook transport may trigger a deploy for an app.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/models/source.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "pub fn accepts\\(&self, via: &Via\\) -> bool",
        "label": "webhook acceptance check"
      },
      {
        "source": "pub enum Via<'a>",
        "label": "webhook transport enum"
      },
      {
        "source": "Via::GitHubApp \\{ repo: pushed \\}",
        "label": "pushed-repo match against stored repo"
      }
    ],
    "examples": [
      "pub fn accepts(&self, via: &Via) -> bool {",
      "pub enum Via<'a> {",
      "(Self::GitHub { repo }, Via::GitHubApp { repo: pushed }) => {"
    ],
    "closesSurfaceIds": [
      "git-push-webhooks"
    ]
  },
  {
    "version": 1,
    "slug": "docker-compose-shellout",
    "description": "Docker CLI invocations that read or act on one app's containers, with the app slug as the compose project.",
    "noiseTier": "normal",
    "filePatterns": [
      "src/data/runtime.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "docker"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "tokio::process::Command::new\\(\"docker\"\\)",
        "label": "docker process spawn"
      },
      {
        "source": "\\.args\\(\\[\"compose\", \"-p\", slug",
        "label": "compose project scoped by slug"
      }
    ],
    "examples": [
      "let mut child = tokio::process::Command::new(\"docker\")",
      ".args([\"compose\", \"-p\", slug, \"logs\", \"--tail\", &tail])"
    ],
    "closesSurfaceIds": [
      "container-terminal-ws"
    ]
  },
  {
    "version": 1,
    "slug": "root-socket-action-line",
    "description": "Unix-socket client that serializes a server-page action into one text line for the root-owned helper.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/data/security.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "tokio"
      ],
      "sentinelFiles": [
        "Cargo.toml",
        "deploy/tatu-root"
      ]
    },
    "patterns": [
      {
        "source": "UnixStream::connect\\(socket\\)",
        "label": "connect to tatu-root socket"
      },
      {
        "source": "let socket = &settings\\.root_socket;",
        "label": "root socket path"
      },
      {
        "source": "#\\[serde\\(tag = \"action\", rename_all = \"kebab-case\"\\)\\]",
        "label": "deserialized privileged action enum"
      }
    ],
    "examples": [
      "let mut s = UnixStream::connect(socket).await.map_err(|e| {",
      "let socket = &settings.root_socket;",
      "#[serde(tag = \"action\", rename_all = \"kebab-case\")]"
    ],
    "closesSurfaceIds": [
      "server-root-helper"
    ]
  },
  {
    "version": 1,
    "slug": "tatu-root-arg-allowlist",
    "description": "Root helper's argument allowlist: per-action regex checks, arity check and unknown-action rejection.",
    "noiseTier": "precise",
    "filePatterns": [
      "deploy/tatu-root"
    ],
    "requires": {
      "tech": [
        "bash"
      ],
      "sentinelFiles": [
        "deploy/tatu-root"
      ]
    },
    "patterns": [
      {
        "source": "want\\(\\) \\{ \\[\\[ \\$1 =~ \\$2 \\]\\]",
        "label": "regex argument guard"
      },
      {
        "source": "only [0-9]+; want \"\\$a\"",
        "label": "arity plus value check at an action"
      },
      {
        "source": "out=\"unknown_action",
        "label": "action allowlist fallthrough"
      }
    ],
    "examples": [
      "want() { [[ $1 =~ $2 ]] || die \"bad_value: $1\"; }",
      "only 1; want \"$a\" '^SHA256:[A-Za-z0-9+/]{43}$'",
      "*) out=\"unknown_action: ${action:-}\"; false ;;"
    ],
    "closesSurfaceIds": [
      "server-root-helper"
    ]
  },
  {
    "version": 1,
    "slug": "host-probe-command",
    "description": "Host inspection helper that shells out to system binaries and parses their output for the server page.",
    "noiseTier": "normal",
    "filePatterns": [
      "src/data/server.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "tokio"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "pub async fn output\\(cmd: &str, args: &\\[&str\\]\\)",
        "label": "generic host command runner"
      },
      {
        "source": "output\\(\"docker\", &\\[\"ps\"",
        "label": "published-port probe"
      }
    ],
    "examples": [
      "pub async fn output(cmd: &str, args: &[&str]) -> Option<String> {",
      "let ps = output(\"docker\", &[\"ps\", \"--format\", \"{{.Names}}\\t{{.Ports}}\"])"
    ],
    "closesSurfaceIds": [
      "server-root-helper"
    ]
  },
  {
    "version": 1,
    "slug": "loco-background-worker",
    "description": "Loco BackgroundWorker implementations: the queue entry point that runs a deploy outside any request.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/workers/*.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "loco-rs"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "impl BackgroundWorker<\\w+> for \\w+",
        "label": "worker registration impl"
      },
      {
        "source": "async fn perform\\(&self, args: \\w+\\) -> Result<\\(\\)>",
        "label": "queue job body"
      }
    ],
    "examples": [
      "impl BackgroundWorker<DeployWorkerArgs> for DeployWorker {",
      "async fn perform(&self, args: DeployWorkerArgs) -> Result<()> {"
    ],
    "closesSurfaceIds": [
      "deploy-pipeline"
    ]
  },
  {
    "version": 1,
    "slug": "deploy-serialization-lock",
    "description": "Deploy enqueue and the process-wide mutex that serializes compose builds.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/models/deployments.rs",
      "src/models/apps.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "loco-rs"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "static DEPLOY_LOCK: tokio::sync::Mutex<\\(\\)>",
        "label": "global deploy lock"
      },
      {
        "source": "DEPLOY_LOCK\\.lock\\(\\)\\.await",
        "label": "lock acquisition around a deploy"
      },
      {
        "source": "DeployWorker::perform_later\\(",
        "label": "deploy enqueue"
      }
    ],
    "excludeFilePatterns": [
      "src/models/_entities/**"
    ],
    "examples": [
      "pub(crate) static DEPLOY_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());",
      "let _guard = DEPLOY_LOCK.lock().await;",
      "DeployWorker::perform_later("
    ],
    "closesSurfaceIds": [
      "deploy-pipeline"
    ]
  },
  {
    "version": 1,
    "slug": "app-input-validator-regex",
    "description": "Validator regexes that constrain slug, repo URL, branch and domain before they reach git and Caddy.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/models/apps.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "validator"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "static (SLUG|BRANCH|REPO|DOMAIN)_RE: LazyLock<Regex>",
        "label": "app field regex"
      },
      {
        "source": "#\\[validate\\(regex\\(path = \\*",
        "label": "validator regex binding"
      }
    ],
    "excludeFilePatterns": [
      "src/models/_entities/**"
    ],
    "examples": [
      "static SLUG_RE: LazyLock<Regex> =",
      "#[validate(regex(path = *SLUG_RE, message = \"lowercase letters, digits and dashes\"))]"
    ],
    "closesSurfaceIds": [
      "deploy-pipeline"
    ]
  },
  {
    "version": 1,
    "slug": "caddyfile-render-reload",
    "description": "Caddyfile rendering from app rows and the reload that makes it live, including the reserved-port guard.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/data/caddy.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "caddy"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "pub fn is_reserved_port\\(ctx: &AppContext, port: i64\\)",
        "label": "reserved upstream port guard"
      },
      {
        "source": "reverse_proxy 127\\.0\\.0\\.1:",
        "label": "generated reverse_proxy upstream"
      },
      {
        "source": "Command::new\\(\"caddy\"\\)",
        "label": "caddy reload"
      }
    ],
    "examples": [
      "pub fn is_reserved_port(ctx: &AppContext, port: i64) -> bool {",
      "\"\\n# {}\\n{scheme}{domain} {{\\n\\treverse_proxy 127.0.0.1:{port}\\n}}\\n\",",
      "let out = tokio::process::Command::new(\"caddy\")"
    ],
    "closesSurfaceIds": [
      "deploy-pipeline"
    ]
  },
  {
    "version": 1,
    "slug": "app-deploy-key-material",
    "description": "Per-app SSH deploy key generation and the GIT_SSH_COMMAND that selects it for clones.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/data/keys.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "Command::new\\(\"ssh-keygen\"\\)",
        "label": "key pair generation"
      },
      {
        "source": "\\.env\\(\"GIT_SSH_COMMAND\", git_ssh\\(settings, &app\\.slug\\)\\)",
        "label": "per-app git SSH command"
      }
    ],
    "examples": [
      "let out = tokio::process::Command::new(\"ssh-keygen\")",
      ".env(\"GIT_SSH_COMMAND\", git_ssh(settings, &app.slug))"
    ],
    "closesSurfaceIds": [
      "deploy-pipeline"
    ]
  },
  {
    "version": 1,
    "slug": "compose-template-credentials",
    "description": "Bundled database templates and the generated .env passwords a new database app starts with.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/data/templates.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "docker-compose"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "include_str!\\(\"\\.\\./templates/",
        "label": "template compose file embedded in the binary"
      },
      {
        "source": "hash::random_string\\(PASSWORD_LENGTH\\)",
        "label": "generated database password"
      }
    ],
    "examples": [
      "(\"postgres\", include_str!(\"../templates/postgres.yaml\")),",
      ".replace(\"{password}\", &hash::random_string(PASSWORD_LENGTH));"
    ],
    "closesSurfaceIds": [
      "deploy-pipeline"
    ]
  },
  {
    "version": 1,
    "slug": "cron-minute-loop",
    "description": "Minute scheduler loop that selects enabled cron jobs and spawns their runs.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/data/cron.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "tokio"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "cron_jobs::Model::enabled\\(&db\\)",
        "label": "enabled-job selection"
      },
      {
        "source": "job\\.when\\(\\)\\.is_ok_and\\(\\|w\\| w\\.due\\(minute\\)\\)",
        "label": "crontab due check"
      }
    ],
    "examples": [
      "for job in cron_jobs::Model::enabled(&db).await.unwrap_or_default() {",
      "if !job.when().is_ok_and(|w| w.due(minute)) {"
    ],
    "closesSurfaceIds": [
      "cron-scheduler"
    ]
  },
  {
    "version": 1,
    "slug": "cron-loopback-target-check",
    "description": "Cron job target resolution to a loopback port, the HTTP call built from the stored path, and the path check.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/models/cron_jobs.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "reqwest"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "port\\.map\\(\\|p\\| format!\\(\"127\\.0\\.0\\.1:\\{p\\}\"\\)\\)",
        "label": "loopback-only target"
      },
      {
        "source": "\\.get\\(format!\\(\"http://\\{base\\}\\{\\}\", self\\.path\\)\\)",
        "label": "URL built from a stored path"
      },
      {
        "source": "fn check\\(p: CronParams\\) -> Result<CronParams>",
        "label": "cron params validation"
      }
    ],
    "excludeFilePatterns": [
      "src/models/_entities/**"
    ],
    "examples": [
      "port.map(|p| format!(\"127.0.0.1:{p}\"))",
      ".get(format!(\"http://{base}{}\", self.path))",
      "fn check(p: CronParams) -> Result<CronParams> {"
    ],
    "closesSurfaceIds": [
      "cron-scheduler"
    ]
  },
  {
    "version": 1,
    "slug": "alert-webhook-signature",
    "description": "Alert fan-out loop and the HMAC-SHA256 signature header on outbound alert webhooks.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/data/alerts.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "ring",
        "reqwest"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "ring::hmac::Key::new\\(ring::hmac::HMAC_SHA256",
        "label": "webhook signing key"
      },
      {
        "source": "\\.header\\(\"X-Tatu-Signature\", format!\\(\"sha256=\\{sig\\}\"\\)\\)",
        "label": "signature header"
      },
      {
        "source": "pub fn start\\(ctx: &AppContext\\) -> Result<\\(\\)>",
        "label": "alert loop entry point"
      }
    ],
    "examples": [
      "let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());",
      ".header(\"X-Tatu-Signature\", format!(\"sha256={sig}\"))",
      "pub fn start(ctx: &AppContext) -> Result<()> {"
    ],
    "closesSurfaceIds": [
      "alert-dispatch"
    ]
  },
  {
    "version": 1,
    "slug": "alert-channel-config-validation",
    "description": "Alert destination validation: URL scheme check and the webhook-secret requirement before a URL is stored.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/models/alerts.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "sea-orm"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "if self\\.webhook_url\\.is_some\\(\\) && self\\.webhook_secret\\.is_none\\(\\)",
        "label": "secret required with webhook URL"
      },
      {
        "source": "reqwest::Url::parse\\(u\\)\\.is_ok_and\\(\\|u\\| matches!\\(u\\.scheme\\(\\), \"http\" \\| \"https\"\\)\\)",
        "label": "destination scheme check"
      }
    ],
    "excludeFilePatterns": [
      "src/models/_entities/**"
    ],
    "examples": [
      "if self.webhook_url.is_some() && self.webhook_secret.is_none() {",
      "reqwest::Url::parse(u).is_ok_and(|u| matches!(u.scheme(), \"http\" | \"https\"))"
    ],
    "closesSurfaceIds": [
      "alert-dispatch"
    ]
  },
  {
    "version": 1,
    "slug": "alert-letter-rendering",
    "description": "Alert letter rendering into HTML email, Slack blocks and webhook JSON, with its escaping helper.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/data/alert_mail.rs"
    ],
    "requires": {
      "tech": [
        "rust"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "pub fn html\\(&self\\) -> String",
        "label": "HTML body build"
      },
      {
        "source": "fn esc\\(s: &str\\) -> String",
        "label": "HTML escaping helper"
      },
      {
        "source": "pub fn slack\\(&self\\) -> serde_json::Value",
        "label": "Slack payload build"
      }
    ],
    "examples": [
      "pub fn html(&self) -> String {",
      "fn esc(s: &str) -> String {",
      "pub fn slack(&self) -> serde_json::Value {"
    ],
    "closesSurfaceIds": [
      "alert-dispatch"
    ]
  },
  {
    "version": 1,
    "slug": "github-app-jwt-auth",
    "description": "GitHub App outbound auth: RS256 app JWT, installation bearer tokens, repo regex and the git credential env.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/data/github.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "ring",
        "reqwest"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "Auth::App\\(app\\) => req\\.bearer_auth\\(jwt\\(app\\)\\?\\)",
        "label": "app JWT bearer"
      },
      {
        "source": "&RSA_PKCS1_SHA256,",
        "label": "RS256 signing"
      },
      {
        "source": "pub static REPO_RE: LazyLock<Regex>",
        "label": "owner/name validation"
      },
      {
        "source": "pub fn git_auth_env\\(host: &str, user: &str, token: &str\\)",
        "label": "token passed to git out of argv"
      }
    ],
    "examples": [
      "Auth::App(app) => req.bearer_auth(jwt(app)?),",
      "&RSA_PKCS1_SHA256,",
      "pub static REPO_RE: LazyLock<Regex> = LazyLock::new(|| {",
      "pub fn git_auth_env(host: &str, user: &str, token: &str) -> Vec<(String, String)> {"
    ],
    "closesSurfaceIds": [
      "provider-api-clients"
    ]
  },
  {
    "version": 1,
    "slug": "gitlab-oauth-token-exchange",
    "description": "GitLab OAuth: authorize URL state parameter, token exchange call and the base-URL allowlist regex.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/data/gitlab.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "reqwest"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "\\.post\\(format!\\(\"\\{\\}/oauth/token\", g\\.base_url\\)\\)",
        "label": "token endpoint call"
      },
      {
        "source": "\\.append_pair\\(\"state\"",
        "label": "OAuth state parameter"
      },
      {
        "source": "pub static BASE_RE: LazyLock<Regex>",
        "label": "GitLab base URL regex"
      }
    ],
    "examples": [
      ".post(format!(\"{}/oauth/token\", g.base_url))",
      ".append_pair(\"state\", g.state.as_deref().unwrap_or_default())",
      "pub static BASE_RE: LazyLock<Regex> = LazyLock::new(|| {"
    ],
    "closesSurfaceIds": [
      "provider-api-clients"
    ]
  },
  {
    "version": 1,
    "slug": "loco-task-registration",
    "description": "Loco Task implementations and their CLI argument reads: privileged operations reachable from the shell.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/tasks/*.rs",
      "src/app.rs",
      "src/bin/main.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "loco-rs"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "impl Task for \\w+",
        "label": "task implementation"
      },
      {
        "source": "\\.cli_arg\\(\"",
        "label": "CLI argument read"
      },
      {
        "source": "tasks\\.register\\(tasks::",
        "label": "task registration"
      },
      {
        "source": "cli::main::<App, Migrator>\\(\\)",
        "label": "CLI entry point"
      }
    ],
    "examples": [
      "impl Task for UserCreate {",
      ".cli_arg(\"email\")",
      "tasks.register(tasks::user_create::UserCreate);",
      "cli::main::<App, Migrator>().await"
    ],
    "closesSurfaceIds": [
      "cli-tasks"
    ]
  },
  {
    "version": 1,
    "slug": "loco-app-hooks-wiring",
    "description": "Loco Hooks wiring: which controller route groups, queue workers and tasks the binary registers.",
    "noiseTier": "precise",
    "filePatterns": [
      "src/app.rs"
    ],
    "requires": {
      "tech": [
        "rust",
        "loco-rs"
      ],
      "sentinelFiles": [
        "Cargo.toml"
      ]
    },
    "patterns": [
      {
        "source": "fn routes\\(ctx: &AppContext\\) -> AppRoutes",
        "label": "route table"
      },
      {
        "source": "\\.add_route\\(controllers::",
        "label": "controller route group registration"
      },
      {
        "source": "queue\\.register\\(DeployWorker::build\\(ctx\\)\\)",
        "label": "queue worker registration"
      }
    ],
    "examples": [
      "fn routes(ctx: &AppContext) -> AppRoutes {",
      ".add_route(controllers::hooks::routes())",
      "queue.register(DeployWorker::build(ctx)).await?;"
    ],
    "closesSurfaceIds": [
      "deploy-pipeline",
      "cli-tasks"
    ]
  },
  {
    "version": 1,
    "slug": "cloudflare-docs-mcp-worker",
    "description": "Public documentation MCP Worker: handler construction, its rate limit on a client-IP header, and the worker entrypoint.",
    "noiseTier": "precise",
    "filePatterns": [
      "site/worker/index.mjs",
      "site/worker/cloudflare.config.ts"
    ],
    "requires": {
      "tech": [
        "cloudflare-workers"
      ],
      "sentinelFiles": [
        "site/worker/cloudflare.config.ts"
      ]
    },
    "patterns": [
      {
        "source": "createMcpHandler\\(\\{",
        "label": "MCP handler construction"
      },
      {
        "source": "memoryRateLimit\\(\\{ limit: [0-9]+, trustedHeader: 'cf-connecting-ip' \\}\\)",
        "label": "rate limit keyed on a trusted header"
      },
      {
        "source": "with \\{ type: 'cf-worker' \\}",
        "label": "worker entrypoint binding"
      }
    ],
    "examples": [
      "const docs = createMcpHandler({",
      "rateLimit: memoryRateLimit({ limit: 60, trustedHeader: 'cf-connecting-ip' }),",
      "import * as entrypoint from './index.mjs' with { type: 'cf-worker' };"
    ],
    "closesSurfaceIds": [
      "docs-mcp-worker"
    ]
  }
];

export const generatedMatchersPlugin: DeepsecPlugin = {
  name: "deepsec-generated-matchers",
  matchers: compileDeclarativeMatchers(specs),
};
