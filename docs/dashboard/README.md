# Syntra Guardian Read-only Dashboard Foundation

## Open locally

Open \`docs/dashboard/index.html\` in a modern browser. The dashboard is a static page with local CSS and JavaScript assets. It has no build step and no third-party dependencies.

## Data refresh contract

The content is a dated snapshot, not a live integration. The snapshot data lives in \`dashboard.js\`. Before changing it:

1. Read each current PR's exact head and base SHA.
2. Retrieve the check runs attached to that exact head SHA.
3. Record every check as \`success\`, \`running\`, or \`failure\`; do not count queued or running checks as passed.
4. Reconcile the PR draft/open/merged state and all relevant security gates.
5. Update the snapshot date and note any missing data as unknown rather than guessing.

Never present an old snapshot as live status. A future live adapter would need a separately reviewed read-only data contract, host-controlled credentials, rate-limit behavior, stale-data indicators, and a trust boundary outside this static prototype.

## Security properties

- No \`fetch\`, XHR, WebSocket, service worker, browser storage, cookies, credential prompt, token, or API key.
- No remote scripts, styles, fonts, images, analytics, telemetry, or third-party package dependencies.
- A restrictive Content Security Policy allows only the local JavaScript and stylesheet and denies network connections.
- Dynamic content is created with DOM APIs and assigned through \`textContent\`; no \`innerHTML\`, \`eval\`, or HTML parsing of status values.
- External links are ordinary public GitHub links using \`noopener noreferrer\`.
- Repository and PR state is read-only. There are no approve, merge, release, deploy, comment, or settings controls.
- A successful hosted check is not equivalent to closure of B8, B0, or other manual/security gates.

## Current snapshot contents

The snapshot captures Guardian PRs #115 and #116 and SyntraLang PRs #59 and #60 as of 2026-12-24. It includes exact head/base SHAs, hosted check states, and explicit B8/B0/Claim Graph gate descriptions.

The snapshot is illustrative of the first dashboard data model. It is not a replacement for rechecking GitHub before operational decisions.

## Automated static check

Run `sh scripts/check-dashboard-static.sh` from the repository root. The dashboard pull request also includes a path-filtered GitHub Actions check that runs `node --check` and rejects network, storage, HTML-injection, and remote-asset APIs in the local dashboard assets. This is a static guardrail, not a browser accessibility or penetration test.
