---
title: Connect Git and webhooks
description: Connect a GitHub App, authorize GitLab or set up a repository URL and deploy key.
---

Choose a source on the empty apps screen or under **New app**. Keep your [SSH tunnel](/tatu/install/#open-the-panel) open during authorization. The browser returns to the panel through the tunnel. Push events arrive separately on the [public webhook hostname](/tatu/install/#activate-webhooks).

| Source | First deployment | Push endpoint |
|---|---|---|
| GitHub App | On creation | `/hooks/_github` shared by connected repos |
| GitLab OAuth | On creation | `/hooks/<slug>` added by Tatu |
| Repository URL | Press Deploy after setup | Configure `/hooks/<slug>` yourself for compatible providers |

Choose a unique slug of 1–63 lowercase letters, digits or dashes, starting with a letter or digit. Tatu uses it as the Compose project name. Check for existing projects with that name when migrating.

## GitHub

1. Select **GitHub** and follow GitHub's prompts to create the private GitHub App.
2. Install it on the account that owns the repository. Choose which repositories Tatu may read.
3. Back in Tatu, search for the repository. Check the proposed slug and default branch, then create the app.
4. Open the deployment log. If a repository is missing, check the installation's repository access from the GitHub link on **Server**.

Tatu uses short-lived installation tokens for clones. One webhook matches the repository and branch to every connected app. You can deploy two branches of one repository under different slugs.

### Switch an existing GitHub repository

For a deploy-key app on GitHub, grant the GitHub App access to the same repository first. Choose the GitHub App migration action on the app. Tatu checks access and removes its local deploy key. Verify the next push through the shared webhook, then remove the obsolete manual hook and public deploy key on GitHub.

## GitLab

1. Pick **GitLab**. Keep `https://gitlab.com` or enter your self-hosted instance URL.
2. Open **Applications → Add new application** from the form. Use `tatu` as the name and copy the exact redirect URI shown. For example, `http://localhost:5150/api/gitlab/callback`.
3. Keep **Confidential** checked. Select `api` to manage project webhooks and `read_repository` to clone.
4. Enter the application ID and secret in Tatu, authorize access and choose a project and branch.

Tatu registers a push webhook for the project. If creation fails at this step, check that your GitLab account can manage project webhooks. If you disconnect GitLab first, you may need to remove old hooks in GitLab yourself.

## Repository URL and deploy key

Use this flow to prepare variables before the first deploy or to connect another Git host.

1. Choose the URL option. Enter the slug, branch and repository URL, for example `git@github.com:owner/hello.git`.
2. Create the app. For SSH, add the displayed **public** key to this repository as a read-only deploy key. The private key stays on the server.
3. Press **Test clone**. For hosts other than GitHub, check that the server's `tatu` user already trusts the verified host key.
4. Save any [variables](/tatu/apps/#variables) and press **Deploy**.
5. For automatic deployments, copy the webhook URL and secret from Tatu into the repository's webhook settings. Choose push events. On GitHub choose JSON and set the secret. On GitLab use the secret token field.

Other Git hosts can use manual deploys. Their push payloads must follow GitHub or GitLab conventions to work directly with Tatu.

## Verify a push

Push a small change to the tracked branch. Compare the commit in Tatu with the branch head. Tatu fetches the configured branch when the worker runs, so rapid pushes can deploy the same head.

| Provider delivery result | What to check |
|---|---|
| No delivery | Repository access, selected push events and webhook registration |
| Connection or TLS error | DNS, certificate and [Caddy activation](/tatu/install/#activate-webhooks) |
| `401` | The URL, slug and secret must belong to the same integration |
| `ignored` in the response | Check the event, branch and source. GitHub App repositories ignore per-app hooks. |
| `202` | Check `deployment_id` or the shared hook's `deployment_ids`. An empty list means no repository and branch matched. Follow the build in Tatu. |

These hooks trigger deployments. [Alert webhooks](/tatu/configuration/#webhook-payload) send notifications in the opposite direction.
