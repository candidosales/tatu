# Tatu

A self-hosted panel that deploys git repositories as Docker apps on one server.

## Language

**App**:
One repository branch deployed on the server under a unique slug.
_Avoid_: project, site

**Source**:
Where an App's code comes from: a Deploy key, GitHub, or GitLab. An App has exactly one Source.
_Avoid_: forge, origin, connection mode

**Git host**:
A connection the panel holds to GitHub (as a GitHub App) or GitLab (over OAuth), used by Apps whose Source is that host.
_Avoid_: forge, provider, integration

**Deploy key**:
An SSH key generated for one App and added by hand to its repository. An App on github.com with a Deploy key Source is not a GitHub Source.

**Deployment**:
One attempt to bring an App to a commit.
_Avoid_: build, release, run

**Trigger**:
What started a Deployment: a push, a person, or an agent over MCP.
_Avoid_: source

**Rollback**:
Returning an App to the commit and images of its last successful Deployment after a failed one, without rebuilding.

**Service**:
One container definition inside an App's Compose project.
_Avoid_: container

**Runtime**:
The containers running an App's Services right now.
_Avoid_: stack
