# IbPortDown alerts always show a very recent `in_alert_since`: triage of issue 10247

| | |
|---|---|
| Issue | [bug: IbPortDown health alerts always have very recent in_alert_since values](https://github.com/dsx-ai-factory/infra-controller/issues/10247). Open, no comments, assigned to `hasayesh` |
| Version in the report | 2.0.14. The same code is in that release ([v2.0.14](https://github.com/dsx-ai-factory/infra-controller/blob/301d68b659666b1173a327ed88e48ab25f3264c0/crates/ib-fabric/src/lib.rs#L1104)) |
| Reviewed commit | [56227db37](https://github.com/dsx-ai-factory/infra-controller/commit/56227db3749088481ecf27840cc67deb9dd671e4), the tip of upstream main when this investigation started (2026-12-11). Anything merged later is not reflected |
| Tier | Small bug: one call site, and the repo already has a convention for it |
| Status | Draft for the DRI. Nothing is posted anywhere and no upstream code is changed |

## TL;DR

- **The bug is real.** The IB monitor builds a new `IbPortDown` alert on every pass, stamps it with the current time, and stores it over the previous one. Nothing carries the first timestamp forward. A regression test written for this triage reproduces it on unmodified main: after the stored alert is backdated by a day, the next pass with the port still down overwrites it with the current time.
- **Smallest correct fix**: in `set_ib_port_down_alert`, hand the stored report (already in memory in the snapshot the monitor loaded) to `HealthReport::update_in_alert_since` before inserting. About ten lines in one file, no new query, and it is how the other writers in the repo do it.
- **Not already being fixed**: no open pull request mentions it or touches the IB monitor, and no earlier fix was reverted. The issue is assigned to `hasayesh`, who wrote the `IbPortDown` alert originally, so coordinate before opening a PR.
- **Your decisions** are below (D1 to D5). My recommendations: D1 (a), D2 keep the timestamp, D3 ask the maintainers, D4 yes in a separate docs PR, D5 comment first.

## Decisions for the DRI

| # | Decision | Options | Recommendation |
|---|---|---|---|
| D1 | Where the age is retained | **(a)** at the call site in the IB monitor. **(b)** skip the write when the alert is unchanged. **(c)** centrally, in the database insert for every writer | **(a)**. See the scope table |
| D2 | Alert identity when the set of down ports changes while the alert stays | keep the first timestamp, or reset it when the GUID list changes | **Keep.** It matches the helper for every other alert, and "when did this host first lose a port" is the age an operator wants. Per-port alerts would change the alert's shape and its consumers |
| D3 | Backport to 2.0.x | yes or no | The release has the same code and the same helper, so it applies cleanly. The release owners decide |
| D4 | Documentation | add one sentence to the `IbPortDown` entry, as a separate docs PR | **Yes.** The NVLink monitors already document the rule and this entry is silent ([IbPortDown entry](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/docs/architecture/health/health_probe_ids.md#L525-L530)) |
| D5 | Coordination | comment on the issue first, offering a patch, or send the PR directly | **Comment first**, since there is an assignee (draft below) |

## Process flow

```mermaid
flowchart TD
  A["IB monitor iteration<br/>one owner at a time (work lock)"] --> B["Load all ManagedHost snapshots once"]
  B --> C["Per machine: read port state from UFM"]
  C --> D{"Any monitored port down?"}
  D -- yes --> E["set_ib_port_down_alert"]
  E --> F["Build alert: ib_port_down() stamps in_alert_since = now"]
  F --> G["insert_health_report: jsonb_set replaces the stored report"]
  G --> H[("stored report, source ib-port-down-monitor")]
  D -- "no, alert exists" --> I["clear_ib_port_down_alert: report removed"]
  D -- "no, no alert" --> J["nothing to do"]
  H -. "first timestamp is overwritten here" .-> F
  B -. "stored report is already in memory" .-> E
  classDef bug fill:#fde2e2,stroke:#c0392b,color:#000;
  class F,G bug;
```

| Stage | Code at the reviewed commit |
|---|---|
| Single owner per iteration | [run_single_iteration lock](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L168) |
| Snapshots loaded once | [get_all_snapshots](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L247) |
| Per machine | [record_machine_infiniband_status_observation](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L1200) |
| Ports down: raise or refresh | [the branch](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L1527-L1540) |
| Build a new alert | [HealthProbeAlert::ib_port_down](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/health-report/src/lib.rs#L482-L492) |
| Store over the previous one | [insert_health_report call](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L1659), which ends in [jsonb_set replacement](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/api-db/src/health_report.rs#L50) |
| Ports recovered | [clear_ib_port_down_alert](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L1672) |

## Ledger: every statement in the issue

The issue has no links to other issues, pull requests, commits or files. Each statement and the one implied requirement are accounted for here.

| Statement in the issue | Verdict | Evidence |
|---|---|---|
| "The InfiniBand monitor resets `IbPortDown.in_alert_since` on every successful pass that still finds a monitored port down" | **Confirmed**, by reading and by a test that fails on unmodified main | F1 and the Evidence section |
| "even when the affected ports haven't changed" | **True**, and also true when they do change (D2) | F1, F3 |
| "difficult to distinguish transient from persistent alerts" | **Confirmed**: the documented meaning of the field is lost for this alert | F2 |
| Version 2.0.14 | **Same code** in that release | F5 |
| Implied requirement: a continuously firing alert keeps its first timestamp, a re-raised one gets a new one | **Not met today**; what the fix delivers | F1, F4 |
| Boilerplate: no duplicates among open bugs | **Checked**: the in-repo search found no duplicate (only the closed issues in the related list) | Related discussion |

## Findings

**F1. Root cause.** On each pass with a port down, [set_ib_port_down_alert](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L1638) creates the alert with [HealthProbeAlert::ib_port_down](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/health-report/src/lib.rs#L482-L492), which sets `in_alert_since` to the current time and `target` to `None`. It then writes the report with [insert_health_report](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L1659), and the shared insert replaces the stored report for that source wholesale ([jsonb_set](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/api-db/src/health_report.rs#L50)). No step reads the stored alert's timestamp.

**F2. The repo's convention and what the docs promise.** [HealthReport::update_in_alert_since](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/health-report/src/lib.rs#L224) exists for exactly this: it keeps the previous timestamp of an alert that is still reported and stamps new ones. Writers that have the entity loaded call it themselves, for example [the machine health handler](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/api-core/src/handlers/health.rs#L132) and [the switch handler](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/api-core/src/handlers/switch.rs#L729). A comment in the database layer states the rule: [machine.rs comment](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/api-db/src/machine.rs#L2282). The health docs say the NVLink monitors' alerts carry "the first failed pass of the run that raised it" ([health_probe_ids.md](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/docs/architecture/health/health_probe_ids.md#L227)). The IB monitor is the exception.

**F3. Identity when the ports change.** The alert has `target: None`, so the helper keys it on the probe ID alone. With the fix the timestamp survives a change in the list of down GUIDs, and only the message changes. That is the first-failure meaning the docs give; a per-port alert would be a larger change to the alert's shape (D2).

**F4. Clearing and flapping.** When all ports are active, [clear_ib_port_down_alert](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L1672) removes the report, so a later failure is a new alert with a new timestamp. That is the right behaviour and needs no change.

**F5. Versions.** The release in the report has the same `set_ib_port_down_alert` ([v2.0.14](https://github.com/dsx-ai-factory/infra-controller/blob/301d68b659666b1173a327ed88e48ab25f3264c0/crates/ib-fabric/src/lib.rs#L1104)) and the same helper ([v2.0.14](https://github.com/dsx-ai-factory/infra-controller/blob/301d68b659666b1173a327ed88e48ab25f3264c0/crates/health-report/src/lib.rs#L222)), so the fix would backport as it is.

**F6. Who reads the field.** For `IbPortDown`, only display and debug paths do (the admin CLI and the debug bundle). The one decision that reads an alert's `in_alert_since` is the maintenance override ([health_override.rs](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/api-model/src/machine/health_override.rs#L41)), which is a different alert. The change is therefore visible to people, not to the state machine.

**F7. No extra cost.** The monitor loads every snapshot once per iteration ([get_all_snapshots](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L247)) and already holds the machine's snapshot when it writes the alert, which carries the stored reports. Reading the previous report from it adds no query and no write. The monitor already rewrites the report on every pass today; that stays as it is.

**F8. Existing coverage.** [test_ib_port_down_sets_prevent_allocations_alert](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/api-core/src/tests/ib_fabric_monitor.rs#L1006) runs one pass with a port down and then a recovery. No test runs two passes in a row with the port still down, which is the case in the report. The helper itself is unit-tested in `health-report`; what is missing is a test of the wiring.

## Related discussion in the repo

Only in-repo items; external links are context and were not followed.

- [issue 4537, health reports use now() for in_alert_since](https://github.com/dsx-ai-factory/infra-controller/issues/4537) (closed) is the same bug on the generic ingest path, fixed by [PR 4544](https://github.com/dsx-ai-factory/infra-controller/issues/4544) ([0ddf25c60](https://github.com/dsx-ai-factory/infra-controller/commit/0ddf25c60)), which passes the existing alert's age to the helper at the call sites. The IB monitor writes outside that path and was not covered.
- [PR 519](https://github.com/dsx-ai-factory/infra-controller/issues/519) (closed) added the `IbPortDown` alert, by the current assignee. The history of the IB file shows no retention ever existed, so nothing was reverted.
- [issue 4762, IB port monitor reports an active port as down](https://github.com/dsx-ai-factory/infra-controller/issues/4762) (closed, same assignee) is a different problem on the same monitor.
- [PR 7394](https://github.com/dsx-ai-factory/infra-controller/issues/7394) and [issue 6193, health probe ID pages](https://github.com/dsx-ai-factory/infra-controller/issues/6193) (both closed) are context for the alert family and its documentation.
- Searches for the issue number, `IbPortDown`, `in_alert_since` and `ib-port-down-monitor` found no open pull request on this. The assignee has no open pull request.
- The nearest analogue, the NVLink monitor, retains the timestamp by not rewriting an unchanged report ([the status comparison](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/nvlink-manager/src/lib.rs#L5134)). That is direction (b).

## Scope by direction

| | (a) retain at the call site | (b) skip unchanged writes | (c) retain centrally in the insert |
|---|---|---|---|
| Change | read the stored report from the snapshot, call `update_in_alert_since` | compare the new alert with the stored one and skip the write | read before every write inside `db::machine::insert_health_report` |
| Files | `crates/ib-fabric/src/lib.rs` and its test | same, plus a comparison helper | `crates/api-db` and every writer's tests |
| Review domains | Core | Core | Core and database |
| New queries | none | none | one read per write |
| Fixes other writers | no | no | yes, and could change a reset someone relies on |
| Main risk | none found | the stored `observed_at` stops advancing; I did not check who reads it | a read on every health write, and a behaviour change for all callers |
| Verdict | **recommended** | possible later cleanup | not for this issue |

### Tests for direction (a)

1. **Basic**: a continuously firing alert keeps its first `in_alert_since` across passes. Written; fails today, passes with the fix.
2. **Regressions**: the first raise stamps a recent time; a failure after a recovery gets a new, later timestamp. Both written; both pass today and must stay green. Recovery removing the alert is covered by the existing test.
3. **Unlikely edges**: the list of down ports changes while the alert stays (D2); a stored report whose alert has no timestamp is treated as new.
4. **Neighbours**: reports from other sources are untouched; the existing `test_ib_port_down_sets_prevent_allocations_alert` stays green.

The retention logic is already unit-tested in `health-report`, so the narrowest layer for the new test is the monitor test in `api-core`, which proves the wiring.

## Production and upgrade notes

- **Behaviour change**: alerts will show their real age. Nothing in the state machine reads it for `IbPortDown` (F6), so only people and tooling that display it see the difference.
- **Upgrade**: the first pass after upgrading keeps whatever timestamp is stored, which the old binary wrote one pass earlier. Ages therefore start from about the upgrade; earlier history cannot be recovered.
- **Rolling upgrade**: one replica owns the monitor at a time. If an old replica holds the lock it keeps resetting the timestamp until the rollout finishes.
- **Cost**: no extra query or write (F7). **Security**: none; the report's content is unchanged and no tenant input is involved.

## Draft comment for the issue (not posted)

> I looked at this against main (commit 56227db37). The monitor builds a new alert on every pass: [`HealthProbeAlert::ib_port_down`](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/health-report/src/lib.rs#L482) stamps `in_alert_since` with the current time, and [`set_ib_port_down_alert`](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/ib-fabric/src/lib.rs#L1638) stores it over the previous report, so the first timestamp is lost. The other writers carry it over with [`HealthReport::update_in_alert_since`](https://github.com/dsx-ai-factory/infra-controller/blob/56227db3749088481ecf27840cc67deb9dd671e4/crates/health-report/src/lib.rs#L224). The code in v2.0.14 is the same.
>
> Proposed fix: in `set_ib_port_down_alert`, pass the stored report from the snapshot the monitor already holds to `update_in_alert_since` before inserting. No new query, one file, plus a test that runs two passes with the port still down. The timestamp would survive changes to the list of down ports and reset only when the alert is cleared, which is how the other monitors behave.
>
> Two questions. (mention the assignee when posting) are you already working on this, or should I send a patch? And should this be backported to 2.0.x?

## Evidence and limits

- **Read**: every code location above, at the reviewed commit, with links resolved from git. The v2.0.14 tag was read the same way.
- **Run**: three tests, written by a test engineer who was given the report and not my conclusions, in a scratch branch that is not part of this PR (they ship with the fix). The reproduction, `ib_port_down_alert_keeps_in_alert_since_while_port_stays_down`, **fails on unmodified main** in two separate runs. In the second: first stamp `2026-12-12 00:07:55.286`, backdated by a day to `2026-12-11 00:07:55.299`, and after the second pass with the port still down `2026-12-12 00:07:55.321`, so the pass overwrote it with the current time. Two controls **pass** today: `ib_port_down_alert_is_stamped_when_first_raised` and `ib_port_down_alert_cleared_and_raised_again_gets_a_new_in_alert_since`. The file's 11 existing monitor tests pass beside them (17 passed, 1 failed, the failure being the reproduction). Run in a Linux container against a scratch Postgres, with the real exit code read from each log (a Mac cannot build these crates). The backdating rewrites the stored report with `jsonb_set` and the test reads the value back to prove the rewrite landed
- **Searched**: the repo's issues and pull requests through the public search for the issue number, the alert name, the field and the source name; the issue's timeline and the fix commit for the earlier bug.
- **Not done**: no fix is written. I did not look for other writers with the same flaw beyond the list of callers of the shared insert (the other writers either call the helper or write once on a state change). I did not check how the REST layer or the web UI render this alert. The HTML scope report was skipped for this tier.
