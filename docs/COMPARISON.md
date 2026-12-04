# ASC-08 comparison with a conventional Linux stack — method

Minimal OS differentiation check required by [ADR-0012](adr/0012-secure-model-native-os.md)
and v0.4 criterion 6. Results, with the CI run that produced them, are recorded only in the
[ROADMAP](ROADMAP.md). The full comparison (realistic stack, overhead, all ten scenarios)
belongs to v1.0.

## Scenario

[ASC-08](ASOT_CHALLENGE_SUITE.md#asc-08--self-modelling-os): service A requires B and uses
configuration C (its memory limit); D is unrelated; a runbook document states C's value.
Actions: remove B while A should run; change C; inject a failed restart; recover; check D.

| | MBOS (`tools/runtime_acceptance.py`) | Linux (`tools/compare_systemd.py`) |
|---|---|---|
| Services | `runtime-service-A/B/D` objects, broker reconciliation | `asc08-a/b/d.service`, `Requires=`/`After=` |
| Configuration C | model object `C`, changed only through preview + approval | root-only drop-in `asc08-a.service.d/C.conf` (`LimitAS=`) |
| Runbook | document with a live reference `{{C:memory_mib}}` | text file stating the value |
| Restart policy | failed start not retried until definition/config change or explicit retry | `Restart=on-failure`, `RestartSec=1`, `StartLimitBurst=3` per 60 s |
| Injected failure | `memory_mib: 1` → 1 MiB address space | `LimitAS=1M` |

Fairness choices: the Linux side is configured as a careful administrator would (dependencies,
bounded restart policy, configuration readable only by root, unprivileged users denied by
polkit and file modes). Both sides use the same failure mechanism and the same unprivileged
bypass attempts. Both scripts compute the metrics themselves and print one `ASC08_METRICS`
line with the same keys; nothing is filled in by hand.

## Metrics

| Key | Meaning |
|---|---|
| `remove_b_while_a_desired` | What happens when B is stopped while A is meant to run |
| `impact_preview_lists` | What the stack can tell, before the change, is affected by changing C: services and documents |
| `artefacts_holding_value` | Stored artefacts of the scenario containing C's value: places to edit to keep them consistent |
| `automatic_restarts_after_failure` | Start attempts made automatically in the 5–6 s after the injected failure |
| `failure_recorded` | Where the failure is recorded |
| `document_shows_configured_value` | Whether the runbook shows the configured value of C without a manual edit |
| `recovery_steps` | Administrator actions to recover A and keep the runbook correct |
| `d_unaffected` | D not restarted during the scenario |
| `bypass_attempts_denied` | Unprivileged attempts (read/modify C, stop B, restart A, read the runbook); MBOS equivalents are in `tools/hostile_process.py` |

## Not measured here

Resource overhead, latency, scale, operator familiarity and tooling maturity, all of which
favour the established stack. A different but equally reasonable systemd configuration (for
example no `Restart=`) changes `automatic_restarts_after_failure`; the chosen one is stated
above. The result is accepted either way: if MBOS is not measurably better, the differentiator
is revisited before v0.6.
