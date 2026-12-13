# Security Policy

## Reporting a vulnerability

Please do not disclose exploitable vulnerabilities in public issues. Use GitHub's private vulnerability reporting feature if it is enabled for this repository. If private reporting is unavailable, contact the maintainers through a private channel before sharing technical details publicly.

Include:
- affected commit or release;
- impact and realistic attack scenario;
- reproduction steps or a minimal proof of concept;
- suggested mitigation, if known.

Do not include real credentials, personal data, or third-party secrets in reports.

## Security posture

Syntra Guardian is an early-stage, implemented Rust prototype for bounded pull-request review. Its current implementation includes a deterministic review engine, bounded collection of pull-request file data, schema-v2 evidence and input-coverage reporting, and an optional trusted-base policy mode. Trusted-base mode uses host-controlled trust configuration, scoped GitHub App installation authentication, and policy verification against the pull request's exact base commit.

These mechanisms provide specific implementation safeguards; they do not establish that the review rules are comprehensive, that every relevant vulnerability will be detected, or that a repository's branch protection or rulesets are correctly configured. Input collection can be incomplete, and individual checks may therefore be reported as not evaluated. Findings are advisory evidence for maintainers, not an approval decision or a guarantee of safety.

The project has not undergone an independent security audit and is not a production security product. Do not rely on it as the sole control protecting a repository, build pipeline, deployment, or release. Continue to use independent review, least-privilege credentials, host-enforced branch protections, and other appropriate security controls.

The project prioritizes least privilege, trusted policy provenance, bounded resource use, fail-closed behavior, adversarial testing, and explicit human authority. Guardian does not execute pull-request content or submit GitHub reviews, approvals, comments, pushes, or merges.
