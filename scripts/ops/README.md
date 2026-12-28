# SyntraKey read-only Linux host preflight

Run the preflight before attempting a SyntraKey RP-service deployment:

```sh
python3 scripts/ops/syntrakey-host-preflight.py
```

The script uses only the Python standard library and makes no changes. It checks
the reference service account/group, root-owned trusted configuration and its
schema, that both configured client UIDs resolve to local accounts and have
effective primary/supplementary membership in the dedicated IPC group,
persistent/runtime directory ownership and modes, installed executable, and
presence of the systemd unit. It does not print configuration contents,
credentials, account names, or client UID values.

A missing prerequisite, unresolved client UID, missing IPC-group membership,
or unsafe resource is reported as a failure. An absent installed systemd unit
remains a warning because the preflight can be run before installation. Exit
status is 0 when no failures are found, 1 when one or more checks fail, and 2
when the host is unsupported.

This is a read-only diagnostic, not a provisioner or deployment proof. It does
not create or repair accounts, groups, directories, files, sockets, or unit
state; it does not start or stop services; it does not modify persistent data.
It does not replace the RP service's own configuration, filesystem, durable
store, socket, or kernel peer-credential checks. Run it with sufficient read
permissions to inspect the host; running as root may be necessary for a complete
inspection.

The reference mode and paths must be kept synchronized with the systemd unit
and `DeploymentPaths`. Any future alternate supervisor or distribution needs
its own explicit adapter and acceptance evidence. A successful preflight is
not evidence of native MAC enforcement, successful service startup, browser
acceptance, or production authorization readiness.
