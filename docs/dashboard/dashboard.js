"use strict";

/*
 * Static, reviewed snapshot. This file has no integration layer or write
 * actions. Update this object only after checking exact GitHub commit SHAs.
 */
const snapshot = {
  capturedOn: "2026-12-24",
  repositories: [
    {
      id: "guardian",
      name: "Syntra Guardian",
      description: "Bounded, deterministic, read-only GitHub review and policy verification.",
      pullRequests: [
        {
          number: 114,
          title: "feat(agent): add inert B8 authorization presentation renderer",
          state: "Open · Draft",
          url: "https://github.com/gd2bk1ng/syntra_guardian/pull/114",
          headSha: "0fbefc6ec4c95963e03e32e82214e680f3b4a372",
          baseSha: "e48154407e5ad8321ae326c197203714f3a5ad6c",
          note: "Isolated, inert renderer with Unicode 17 format-control escapes and a content-only SHA-256 label. Not connected to approval, credentials, grants, or side effects. Supported Debian 13 browser validation and independent review remain open.",
          checks: [
            ["CodeQL · 159388476914", "success"],
            ["CodeQL (actions) · 159388156353", "success"],
            ["CodeQL (rust) · 159388155903", "success"],
            ["Format, check, test, clippy · 159388156066", "success"],
            ["Rust 1.88 MSRV · 159388155582", "success"],
            ["License policy · 159388155585", "success"]
          ]
        },
        {
          number: 115,
          title: "feat: add isolated Phase B approval presentation preview",
          state: "Open · Draft",
          url: "https://github.com/gd2bk1ng/syntra_guardian/pull/115",
          headSha: "0367fddaa27082704a66d5b6fdd24769edeed0e4",
          baseSha: "e48154407e5ad8321ae326c197203714f3a5ad6c",
          note: "Private ASCII-only preview renderer. Not connected to approval, credential, grant, or operation paths. B8 remains partial; target approval-surface testing and independent review remain open.",
          checks: [
            ["CodeQL · 159249959301", "success"],
            ["CodeQL (actions) · 159249688310", "success"],
            ["CodeQL (rust) · 159249687855", "success"],
            ["Format, check, test, clippy · 159249586931", "success"],
            ["Rust 1.88 MSRV · 159249586462", "success"],
            ["License policy · 159249585291", "success"]
          ]
        },
        {
          number: 116,
          title: "docs: add Debian 13 physical FIDO2 B0 execution runbook",
          state: "Open · Draft",
          url: "https://github.com/gd2bk1ng/syntra_guardian/pull/116",
          headSha: "15aa18ad2ab767355f1b3079c774345b22563459",
          baseSha: "e2d8f9d34d6d39c497ac84ac3f82c61dec635075",
          note: "Preparation only. Read-only device discovery and ceremony evidence procedure; no key was accessed and no PIN or credential was handled. B0 remains blocked.",
          checks: [
            ["CodeQL · 159258270175", "success"],
            ["CodeQL (actions) · 159257951067", "success"],
            ["CodeQL (rust) · 159257950602", "success"],
            ["Format, check, test, clippy · 159257950869", "success"],
            ["Rust 1.88 MSRV · 159257951311", "success"],
            ["License policy · 159257951370", "success"]
          ]
        }
      ]
    },
    {
      id: "lang",
      name: "SyntraLang",
      description: "Provider-neutral intent, semantic verification, and Cognitive IR.",
      pullRequests: [
        {
          number: 59,
          title: "docs: define Claim Reference Graph v1 implementation and workload gates",
          state: "Open · Draft",
          url: "https://github.com/gd2bk1ng/syntra_lang/pull/59",
          headSha: "02ea258dd48e787eba5215ce9f35cd0040887c1b",
          baseSha: "46c5b16636bb24dd60ca4f1f8cebbbca5d8cf57a",
          note: "Design and partial source-workload census. Downstream inventory and semantic-versioning ratification remain open; cycle detection is not implemented by this PR.",
          checks: [
            ["SyntraLang CI / Format, check, test, clippy (1.95.0) · 159246763202", "success"],
            ["SyntraLang CI / Format, check, test, clippy (stable) · 159246762892", "success"],
            ["CodeQL · 159246574002", "success"],
            ["CodeQL / rust · 159246362985", "success"],
            ["CodeQL / actions · 159246362567", "success"],
            ["SyntraLang CI / Format, check, test, clippy (stable) · 159246362555", "success"],
            ["SyntraLang CI / Format, check, test, clippy (1.95.0) · 159246362254", "success"],
            ["Dependency advisories, licenses, and sources · 159246362217", "success"],
            ["SyntraLang CI / Format, check, test, clippy (1.95.0) · 159246284731", "success"],
            ["SyntraLang CI / Format, check, test, clippy (stable) · 159246284128", "success"]
          ]
        },
        {
          number: 60,
          title: "feat: add opt-in bounded Claim Reference Graph v1 verification",
          state: "Open · Draft",
          url: "https://github.com/gd2bk1ng/syntra_lang/pull/60",
          headSha: "147f98d70dcc0bd6371c15dece63515aca7643ce",
          baseSha: "02ea258dd48e787eba5215ce9f35cd0040887c1b",
          note: "Implementation draft. Current remains the default profile; ClaimReferenceGraphV1 is explicit opt-in. Fourteen targeted graph tests pass locally, including metadata/provenance parity, unchanged epistemic diagnostics, and a maximum 1,024-claim / 4,096-edge DAG. Exact-head hosted Rust 1.95 and stable checks pass; CodeQL, supply-chain review, profile ratification, downstream workload inventory, and independent review remain open.",
          checks: [
            ["SyntraLang CI / Format, check, test, clippy (1.95.0) · 159386181245", "success"],
            ["SyntraLang CI / Format, check, test, clippy (stable) · 159386180903", "success"]
          ]
        }
      ]
    }
  ],
  gates: [
    {
      title: "B8 · Trusted approval presentation",
      state: "PARTIAL / OPEN",
      detail: "PR #114 adds an isolated Unicode-safe renderer; PR #115 adds an isolated ASCII preview. Neither is integrated with approval, credential, grant, or side-effect paths. Supported Debian 13 browser validation, complete-scope/visual-order acceptance, and independent review remain open.",
      linkLabel: "Open Guardian #114",
      url: "https://github.com/gd2bk1ng/syntra_guardian/pull/114"
    },
    {
      title: "B0 · Physical authenticator evidence",
      state: "PARTIAL / BLOCKED",
      detail: "PR #116 provides the Debian 13 runbook. A real browser + Debian 13 + physical FIDO2 key Required-UV ceremony and independent third-party security review are still missing.",
      linkLabel: "Open Guardian #116",
      url: "https://github.com/gd2bk1ng/syntra_guardian/pull/116"
    },
    {
      title: "Claim Reference Graph v1",
      state: "IN PROGRESS",
      detail: "PR #60's current head passes exact-head Rust 1.95 and stable CI; fourteen targeted graph tests pass locally. Semantic-profile ratification, CodeQL/supply-chain coverage for this head, full supported/downstream workload inventory, measured resource evidence, and independent review remain merge gates.",
      linkLabel: "Open SyntraLang #60",
      url: "https://github.com/gd2bk1ng/syntra_lang/pull/60"
    }
  ]
};

function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = String(text);
  return node;
}

function summarizeChecks(pullRequest) {
  const passed = pullRequest.checks.filter((check) => check[1] === "success").length;
  const running = pullRequest.checks.filter((check) => check[1] === "running").length;
  const failed = pullRequest.checks.filter((check) => check[1] === "failure").length;
  return { passed, running, failed, total: pullRequest.checks.length };
}

function renderPullRequest(pullRequest, repository) {
  const card = element("article", "pr-card");
  const top = element("div", "pr-topline");
  top.append(
    element("span", "repo-name", repository.name + " · #" + pullRequest.number),
    element("span", "state-chip", pullRequest.state)
  );
  card.append(top);

  const title = element("h3", "pr-title");
  const link = element("a", "", pullRequest.title);
  link.href = pullRequest.url;
  link.target = "_blank";
  link.rel = "noopener noreferrer";
  title.append(link);
  card.append(title);

  const meta = element("div", "pr-meta");
  for (const [label, value] of [["Head", pullRequest.headSha], ["Base", pullRequest.baseSha]]) {
    const row = element("div", "sha-row");
    row.append(element("span", "", label), element("code", "", value));
    meta.append(row);
  }
  card.append(meta);

  const summary = summarizeChecks(pullRequest);
  const pills = element("div", "check-summary");
  pills.append(
    element("span", "check-pill success", summary.passed + " passed"),
    element("span", "check-pill running", summary.running + " running")
  );
  if (summary.failed) pills.append(element("span", "check-pill failure", summary.failed + " failed"));
  card.append(pills);

  const list = element("div", "check-list");
  for (const [name, status] of pullRequest.checks) {
    const row = element("div", "check-row");
    const label = element("span", "", name);
    const value = element("span", "check-result " + status,
      status === "success" ? "PASS" : status === "running" ? "RUNNING" : "FAIL");
    row.append(label, value);
    list.append(row);
  }
  card.append(list);
  card.append(element("p", "pr-note", pullRequest.note));
  return card;
}

function render() {
  document.getElementById("snapshot-date").textContent = snapshot.capturedOn;

  const selected = document.getElementById("repo-filter").value;
  const repositories = snapshot.repositories.filter((repository) =>
    selected === "all" || repository.id === selected
  );
  const allPullRequests = repositories.flatMap((repository) =>
    repository.pullRequests.map((pullRequest) => ({ repository, pullRequest }))
  );
  const allChecks = allPullRequests.flatMap((item) => item.pullRequest.checks);
  const passed = allChecks.filter((check) => check[1] === "success").length;
  const running = allChecks.filter((check) => check[1] === "running").length;

  document.getElementById("pr-count").textContent = String(allPullRequests.length);
  document.getElementById("passed-count").textContent = String(passed);
  document.getElementById("running-count").textContent = String(running);
  document.getElementById("gate-count").textContent = String(snapshot.gates.length);

  const cards = document.getElementById("pull-requests");
  cards.replaceChildren();
  for (const item of allPullRequests) {
    cards.append(renderPullRequest(item.pullRequest, item.repository));
  }
  if (allPullRequests.length === 0) {
    cards.append(element("p", "empty-state", "No pull requests in this snapshot for the selected project."));
  }

  const gates = document.getElementById("security-gates");
  gates.replaceChildren();
  for (const gate of snapshot.gates) {
    const card = element("article", "gate-card");
    card.append(element("span", "gate-state", gate.state));
    card.append(element("h3", "", gate.title));
    card.append(element("p", "", gate.detail));
    const link = element("a", "gate-link", gate.linkLabel);
    link.href = gate.url;
    link.target = "_blank";
    link.rel = "noopener noreferrer";
    card.append(link);
    gates.append(card);
  }
}

document.getElementById("repo-filter").addEventListener("change", render);
render();
