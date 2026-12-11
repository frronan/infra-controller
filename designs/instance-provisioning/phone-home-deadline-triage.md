# Triage of issue 8240: bounded wait for phone-home

> **Review request.** This is an analysis, not a code change. Approve it if you agree with the findings and the recommended next step. Dispute any finding with a review comment on its line. Merging this PR records "triage accepted" and releases the design stage. Nothing here is implemented, and nothing has been posted to the upstream repository.

| | |
|---|---|
| Issue | [#8240](https://github.com/dsx-ai-factory/infra-controller/issues/8240) "feat: enforce a deadline on pending phone-home so a hung OS install fails instead of staying in Provisioning" (open, Enhancement, priority High, filed 2026-10-27, no comments, no assignee) |
| Code snapshot ("reviewed commit") | [45894f754](https://github.com/dsx-ai-factory/infra-controller/commit/45894f7545ef411d78d5f09d168bf36ef49c5f9c): the last commit on upstream `main` when this investigation started (2026-12-11, 17:44 UTC). Every code link in this document is pinned to it, so the links stay correct as `main` moves. Full SHA `45894f7545ef411d78d5f09d168bf36ef49c5f9c`. |
| Drift since the snapshot | Three commits have landed on `main` since ([88432b7d8](https://github.com/dsx-ai-factory/infra-controller/commit/88432b7d8714e37eeb8913fc511d3b15219ae359), [b81298069](https://github.com/dsx-ai-factory/infra-controller/commit/b81298069d353095dadf100efd936a133c428567), [52f82cedc](https://github.com/dsx-ai-factory/infra-controller/commit/52f82cedc56b24d137f8be42912343c1ff379312)): a docs change and two test-fixture refactors. No production file this analysis cites has changed. Two cited test files have (`instance_reboot.rs` +20/-2, `machine_states.rs` +120/-166, fixture refactors); the three tests cited from them still exist at the new tip, and the links here still point at the snapshot. Checked 2026-12-11, 20:30 UTC; repeat before the design stage starts. |
| Commit the issue cites (comparison base) | `b88d14ce8ca86c568c987f2c221d5b4fae66a65a` (upstream `main`, 2026-10-01). The issue's code references were accurate there; all have since moved (section 4.1). Used to show what changed in each definition since the issue was filed. |
| Evidence tags | **[verified]** the orchestrator read the cited lines at the reviewed commit. **[reported]** an investigator reported it and it was not re-read. |
| Method | Three independent read-only investigators (state machine and SLA; phone-home, API and config surface; premises and prior art), an adversarial pass aimed at their gaps, orchestrator re-verification of load-bearing lines, a search of the repo's issues and PRs for linked and keyword-related discussion, and a prior-fix check (GitHub's link data, mention and keyword searches, and a file-overlap scan of every open PR; section 6.1). Every link below is resolved from git at the pinned commit. |

## 1. TL;DR

The need is real: after Core serves the tenant iPXE script, a hung installer produces no failure signal anywhere. No deadline, SLA or alert covers it, and the TODO the issue cites is still open at [tenant.rs:L96](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status/tenant.rs#L96). The proposal cannot be implemented as written, and it overlaps work maintainers are already discussing.

1. **Wrong sequencing.** `Ready` is declared right after the restart request, and the tenant iPXE is served later, from inside `Ready` (F1). "Time since entering Ready" is therefore not "time since the installer started", and no timestamp exists for either moment.
2. **The proposed clock misfires on healthy instances.** Enabling phone-home on a live instance, a custom-iPXE reboot, and other paths that re-enter `Ready` all change the pending condition without restarting the clock (F2).
3. **`Failed` is a poor target.** It is a dead end for non-BIOS causes, ignores a pending delete, and the tenant sees no reason (F3).
4. **It conflicts with documented behaviour.** The FAQ says NICo does not auto-fail provisioning and SLAs only observe (F4).
5. **"Pending phone-home" measures more than the installer.** Phone-home is injected into the target OS, so a deadline cannot tell an installer hang from a first-boot or cloud-init problem (F6).
6. **There is prior art and live discussion.** A draft PR, [#5087](https://github.com/dsx-ai-factory/infra-controller/issues/5087), already proposed a state, stored timestamps, a deadline and a `Failed` cause, and was auto-closed as stale, not rejected (F7). [#10091](https://github.com/dsx-ai-factory/infra-controller/issues/10091) (phone-home disabled) and [#8325](https://github.com/dsx-ai-factory/infra-controller/issues/8325) (`state_details`) are open with maintainers asking for decisions, so the design should be settled with them (section 6).
7. **No open PR already fixes this.** None of the issue and its twins has a linked PR, no open PR matches by mention or keyword, and of 175 open PRs none changes the tenant status mapping, the iPXE handler, the SLA or config code, or the REST instance mapping (section 6.1). The closest in-flight work is open PR [#10330](https://github.com/dsx-ai-factory/infra-controller/issues/10330), which is groundwork at most.

## 2. What I need from you

Approve this PR, or dispute findings in review. The decisions below shape the design stage.

0. **Unit of design.** A standalone deadline, or one part of a shared readiness model with [#10091](https://github.com/dsx-ai-factory/infra-controller/issues/10091) (handoff vs verified guest readiness) and [#8325](https://github.com/dsx-ai-factory/infra-controller/issues/8325) (how granular tenant-facing detail should be)? Maintainers ajf and thossain-nv are on both; this should be settled with them first.
1. **Stance.** (a) observability only: an SLA and alert for `Ready` with pending phone-home, no transition (fits the FAQ); (b) operator escalation, extending the existing manual-intervention signal; (c) transition to `Failed` as proposed, which needs recovery semantics first.
2. **Clock.** What anchors "installer started" or "pending since"? PR [#5087](https://github.com/dsx-ai-factory/infra-controller/issues/5087) stored `custom_pxe_serve_count` and `custom_pxe_last_served_at` in a migration; that is a ready-made starting point.
3. **Where configured.** A site default only for the first slice, or per-OS from the start (several PRs, section 7)?
4. **If `Failed`.** Can a late phone-home recover it, can a tenant release it, how is the reason shown? PR [#5087](https://github.com/dsx-ai-factory/infra-controller/issues/5087) allowed custom-iPXE reboot and deletion from its failed state.
5. **Rollout.** Gate a new persisted cause behind a default-off flag, or follow the ungated `MeasurementsNotReceived` precedent?
6. **Related work.** How this fits [#8241](https://github.com/dsx-ai-factory/infra-controller/issues/8241) (installer progress events), [#5100](https://github.com/dsx-ai-factory/infra-controller/issues/5100), open PR [#10330](https://github.com/dsx-ai-factory/infra-controller/issues/10330), and the 3-minute REST status lag in [#9542](https://github.com/dsx-ai-factory/infra-controller/issues/9542).
7. **Revive PR 5087's approach?** Its author and reviewer thread raised one concern (collision with unmanaged-network allocation, which maps to today's operator-managed networking exclusion).

Recommended order: 0, then 1 and 2 together, then 4, then the rest.

## 3. Process flow

![Process flow: provisioning to Ready to phone-home, with candidate change points](phone-home-deadline-triage-flow.svg)

Verified against the code at the reviewed commit. Three lanes are kept apart on purpose: the controller state in Core, the tenant status derived from it, and the REST status mapped from that. They are independent decisions and can disagree. Orange dashed boxes are candidate change points, tagged with the directions that would need them (a, b, c, or os for a per-OS deadline). The dashed orange arrow from Ready to Failed is the proposal in the issue; it does not exist today.

| Stage | Lane | What happens today | Candidate change | Production code |
|---|---|---|---|---|
| Host PXE boots | Host and guest | Core serves tenant iPXE while already Ready; clears pxe-pending flag | a, b, c | [get_pxe_instructions](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/ipxe.rs#L297-L694) |
| Installer runs | Host and guest | NICo has no view; a hang gives no signal; no start time stored | a, b, c | (planned) "phone-home pending since" anchor |
| Guest phones home | Host and guest | cloud-init to FMDS/agent then a Core RPC | - | [update_phone_home_last_contact](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/handlers/instance.rs#L948-L1040) |
| Allocate and set up | Core controller | pxe-pending flag set (unless external OS); phone-home flag stored | os | [batch_persist (instance allocation)](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-db/src/instance.rs#L1934-L2135); [allocate](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-db/src/instance.rs#L1934-L2135); [states](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L2954-L2992) |
| WaitingForRebootToReady | Core controller | ForceRestart, then Ready with no verification (reverted in #5961) | - | [WaitingForRebootToReady arm](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L10240-L10272) |
| Ready (steady state) | Core controller | arm: delete, reprovision, custom PXE, reboot, retry; else do nothing | b, c | [Ready arm of the instance handler](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L10273-L10627); [retry #5225](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L6948-L7160); [SLA: none](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L3676-L3950) |
| Failed (dead end today) | Core controller | only force-delete or reprovision; ignores a pending delete | c | [Failed arm of the instance handler](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L11096-L11125) |
| Contact recorded | Core controller | last_contact = now(); cleared by a custom- iPXE reboot | - | [update_phone_home_last_contact](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/handlers/instance.rs#L948-L1040); [cleared by](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/handlers/instance.rs#L1042-L1347) |
| Provisioning | Tenant status | Ready + phone-home pending; TODO: no time window | c | [instance_status_tenant_state](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status/tenant.rs#L26-L164) |
| Failed (tenant) | Tenant status | details dropped; state_details is empty | c | [instance_status_from_config_and_observation](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status.rs#L63-L204) |
| Ready / Configuring | Tenant status | no pending contact, or phone-home disabled | - | [instance_status_tenant_state](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status/tenant.rs#L26-L164) |
| Provisioning | REST status | "being provisioned on Site" | - | [getNICoInstanceStatus](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/workflow/pkg/activity/instance/instance.go#L2682-L2710) |
| Error | REST status | "Instance is in error state"; no reason | c | [getNICoInstanceStatus](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/workflow/pkg/activity/instance/instance.go#L2682-L2710) |
| Ready | REST status | "ready for use" | - | [getNICoInstanceStatus](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/workflow/pkg/activity/instance/instance.go#L2682-L2710) |

Qualifications and fallbacks:

- Operator-managed networking skips the phone-home wait (tenant status is Ready at once, [tenant.rs:L92](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status/tenant.rs#L92)) and the pre-iPXE retry ([handler.rs:L10556](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L10556)). [verified]
- External OS instances never get the pre-iPXE retry: the pxe-pending flag is false from creation ([instance.rs:L1990](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-db/src/instance.rs#L1990)). [verified]
- With phone-home disabled the tenant status is Ready as soon as the host is handed off; this is the [#10091](https://github.com/dsx-ai-factory/infra-controller/issues/10091) case. [verified]
- The pre-iPXE retry restarts the host every `failure_retry_time` ([90 min default](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/config/controller.rs#L213-L215)) for up to 15 periods, then returns `ManualInterventionRequired`, an operator metric; the tenant stays `Provisioning`. It only runs while the pxe-pending flag is set, so it never covers a hang after iPXE was served. [verified]
- Failed is reached today only through other failure causes. [reported]

## 4. The issue, accounted for

### 4.1 Every reference the issue makes

Scope: the issue's references to this repository (code, docs, issues, PRs, commits). External references are listed once and not analysed.

| Reference in the issue | What the issue says | At the issue's commit | Now | Verdict |
|---|---|---|---|---|
| `crates/api-model/src/machine/mod.rs:3448` | `InstanceState::Ready` has no SLA | [mod.rs:L3448](https://github.com/dsx-ai-factory/infra-controller/blob/b88d14ce8ca86c568c987f2c221d5b4fae66a65a/crates/api-model/src/machine/mod.rs#L3448) | [mod.rs:L3825](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L3825) | Supported. Pinned by a unit test. |
| `crates/rpc/src/model/instance/status/tenant.rs:86-108` | Tenant state stays `Provisioning` until `phone_home_last_contact` is set, nothing bounds the wait | [tenant.rs:L86-110](https://github.com/dsx-ai-factory/infra-controller/blob/b88d14ce8ca86c568c987f2c221d5b4fae66a65a/crates/rpc/src/model/instance/status/tenant.rs#L86-L110) (range was slightly short) | [tenant.rs:L93-115](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status/tenant.rs#L93-L115) | Supported, with limits: not for operator-managed networking, only with phone-home enabled. |
| `// TODO phone_home_last_contact window?` (`tenant.rs:88`) | The code already notes the missing window | [tenant.rs:L89](https://github.com/dsx-ai-factory/infra-controller/blob/b88d14ce8ca86c568c987f2c221d5b4fae66a65a/crates/rpc/src/model/instance/status/tenant.rs#L89) (the issue is off by one) | [tenant.rs:L96](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status/tenant.rs#L96) | Supported. Still open; the line came from the initial import. |
| `crates/machine-controller/src/handler.rs:9149-9157` | The [#5225](https://github.com/dsx-ai-factory/infra-controller/issues/5225) retry only runs while `use_custom_pxe_on_boot` is set | [handler.rs:L9148-9158](https://github.com/dsx-ai-factory/infra-controller/blob/b88d14ce8ca86c568c987f2c221d5b4fae66a65a/crates/machine-controller/src/handler.rs#L9148-L9158) | [handler.rs:L10547-10557](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L10547-L10557) | Supported and narrower: it needs four conditions (flag, phone-home enabled, no contact, NICo-managed network). |
| `use_custom_pxe_on_boot` | "Once Core serves the tenant iPXE script, the instance moves to Ready" | n/a | Set at creation: [instance.rs:L1990](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-db/src/instance.rs#L1990). Cleared when served: [ipxe.rs:L583-590](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/ipxe.rs#L583-L590) | **Contradicted on sequencing**: Ready comes first (F1). |
| `InstanceState::Ready` | The steady state with no SLA | [mod.rs:L2643](https://github.com/dsx-ai-factory/infra-controller/blob/b88d14ce8ca86c568c987f2c221d5b4fae66a65a/crates/api-model/src/machine/mod.rs#L2643) | [InstanceState](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L2954-L2992) | Orientation; `Ready` is also a long-lived running state. |
| `Provisioning`, `Ready`, `Failed`, `FAILED` | Tenant-visible states; a timeout would show as `FAILED` | n/a | Tenant mapping: [tenant.rs:L136](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status/tenant.rs#L136). REST mapping: [instance.go:L2697-2698](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/workflow/pkg/activity/instance/instance.go#L2697-L2698) | Partly contradicted: details dropped, REST shows `Error` (F3). |
| `phone_home_last_contact` | Unset until the guest phones home; never bounded | n/a | Written by [update_phone_home_last_contact](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/handlers/instance.rs#L948-L1040); cleared by [instance.rs:L1243-1248](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/handlers/instance.rs#L1243-L1248) | Supported; clearing without a state change is a hazard (F2). |
| `phoneHomeEnabled` | Per-OS setting; the deadline should be per OS | n/a | Stored per instance at creation: [instance.rs:L1965](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-db/src/instance.rs#L1965); applied to user-data by [insertPhoneHome](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/api/pkg/api/model/util/util.go#L302-L349) | Feasible, costly (F10). |
| `Failed` (state to transition to) | Move the instance to `Failed` with a timeout detail | n/a | Failed arm: [handler.rs:L11096-11125](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L11096-L11125) | Poor target as it stands (F3). |
| [#5225](https://github.com/dsx-ai-factory/infra-controller/issues/5225) | Existing retry for boots that never reach tenant iPXE | closed, implemented by [f0bf5b67a](https://github.com/dsx-ai-factory/infra-controller/commit/f0bf5b67a) (PR [#5258](https://github.com/dsx-ai-factory/infra-controller/issues/5258), v2.1 backport [#5425](https://github.com/dsx-ai-factory/infra-controller/issues/5425)) | n/a | Related. Budget and limits in F5. |
| [#5100](https://github.com/dsx-ai-factory/infra-controller/issues/5100) | "Which signal should control the transition to Ready" | open (reopened) | n/a | Fix PR [#5283](https://github.com/dsx-ai-factory/infra-controller/issues/5283) was merged, then reverted by [3fe675591](https://github.com/dsx-ai-factory/infra-controller/commit/3fe675591) (PR [#5961](https://github.com/dsx-ai-factory/infra-controller/issues/5961), issue [#5951](https://github.com/dsx-ai-factory/infra-controller/issues/5951), v2.2 backport [#7676](https://github.com/dsx-ai-factory/infra-controller/issues/7676)). See F1. |
| [#8241](https://github.com/dsx-ai-factory/infra-controller/issues/8241) | Companion: installer progress events | open | not referenced in code | Complement, not a replacement. |
| `b88d14ce8ca86c568c987f2c221d5b4fae66a65a` | The commit the code references are pinned to | main, 2026-10-01 | ancestor of the reviewed commit [verified] | Used as the comparison base for every definition. |
| "Today the only way to find this is to open the BMC KVM by hand" | No in-product signal for a hung install | n/a | After iPXE is served no metric, alert, UI flag or REST status marks the instance; the admin UI shows the tenant state only. [reported] | Supported for post-iPXE hangs (F5). |
| External context (not analysed): the GB300 incident, the kernel bug in `7.0.0-14-generic-64k` (`ovl_iterate_merged`, `stage-extract/cmd-extract`, rsync oops about 143-149 s after boot), LP #2150640, the fix in Ubuntu `7.0.0-28.28`, upstream commit `1711b6ed6953` | The cause of the observed hang; the issue itself says the kernel bug is tracked separately | n/a | n/a | Not analysed: it concerns guest software we do not fix. It is the motivating example only. |

### 4.2 What the issue asks for, requirement by requirement

| Requested | Assessment |
|---|---|
| **R1.** When `Ready`, phone-home enabled, contact unset and "time since entering Ready" exceeds a deadline, transition to `Failed` with a timeout detail visible as `FAILED` through the API | Not implementable as written: wrong clock (F1, F2), `Failed` has no recovery and drops details (F3), REST shows only `Error` (F3, F11). |
| **R2.** A configurable deadline, per OS definition with a site default | Feasible. Site default is a small change (F9); per-OS spans Core, schema, REST and UI and ships as several PRs (F10). |
| **R3.** Give `Ready` with pending phone-home an SLA so existing metrics and alerts cover it | Feasible without a transition (direction a): `state_sla` takes no instance data today, so it needs a new input and about ten call sites (F4). |
| **R4.** Optionally retry the provisioning reboot N times first, configured separately | A retry exists but covers only pre-iPXE hangs, uses fixed 15 periods of `failure_retry_time`, and is not separately configurable (F5). |
| **R5.** Leave instances without phone-home and with operator-managed networking unchanged | Operator-managed networking is already excluded in the tenant mapping and the retry. Phone-home-disabled instances are unchanged but see [#10091](https://github.com/dsx-ai-factory/infra-controller/issues/10091). External-OS instances are not excluded from the new trigger unless stated (F5). |
| **Alternative:** timeouts in downstream consumers | They cover only their callers; REST has no provisioning timeout [reported]. |
| **Alternative:** manual BMC KVM checks | Does not scale; the only option today after iPXE is served (F5). |
| **Alternative:** install-progress events | Filed as [#8241](https://github.com/dsx-ai-factory/infra-controller/issues/8241); complementary. |
| **Priority: High** | A maintainer decision; the issue has no assignee or labels. |

## 5. Findings, with the production code

### F1. `Ready` is declared before the host boots, and the tenant iPXE is served from inside `Ready` (high)

The issue says the instance moves to `Ready` once Core serves the tenant iPXE script. The code does the opposite: `WaitingForRebootToReady` sends `ForceRestart` and declares `Ready` immediately ([handler.rs:L10240-10272](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L10240-L10272), comment: "We can not determine if machine is rebooted successfully or not"). The iPXE script is served later, from within `Ready` ([ipxe.rs:L564-590](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/ipxe.rs#L564-L590)). This was already true at the commit the issue cites ([handler.rs:L8900-8932](https://github.com/dsx-ai-factory/infra-controller/blob/b88d14ce8ca86c568c987f2c221d5b4fae66a65a/crates/machine-controller/src/handler.rs#L8900-L8932)). [verified]

It is deliberate: gating `Ready` on restart verification (PR [#5283](https://github.com/dsx-ai-factory/infra-controller/issues/5283)) left instance creation, custom-iPXE boots and termination stuck where BMC or Scout verification is unavailable, and was reverted ([3fe675591](https://github.com/dsx-ai-factory/infra-controller/commit/3fe675591), issue [#5951](https://github.com/dsx-ai-factory/infra-controller/issues/5951), backported to v2.2 as [#7676](https://github.com/dsx-ai-factory/infra-controller/issues/7676)). [verified from the commit message]

**Impact.** "Time since entering Ready" includes reboot, firmware and PXE time, and is not "time since the installer started". Moving `Ready` later is a known hazard; an earlier unmerged design used a separate state that re-serves iPXE (F7).

### F2. The proposed clock misfires on healthy instances (high)

The deadline is anchored on entering `Ready`, but the pending condition changes without a state change:

- **Phone-home enabled on a live instance** (a supported operation): the update paths touch neither state nor timestamp ([instance.rs:L1056](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-db/src/instance.rs#L1056), [instance.rs:L1132](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-db/src/instance.rs#L1132)). The existing test enables it on a running instance and expects `Provisioning` until the guest calls home ([instance_config_update.rs:L2263-2265](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/tests/instance_config_update.rs#L2263-L2265)). With a months-old `Ready` timestamp the deadline would fire immediately. [reported for the update paths; the test is verified]
- **Custom-iPXE reboot** clears the recorded contact at API time while the state is still `Ready` with an old timestamp ([instance.rs:L1243-1248](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/handlers/instance.rs#L1243-L1248)). A check placed ahead of the custom-PXE handling would fail a healthy instance. [verified]
- **`Ready` is re-entered** after network-config update, host firmware and DPU reprovision completion, each re-stamping the entry time: [handler.rs:L11506-11509](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L11506-L11509), [handler.rs:L11925-11928](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L11925-L11928), [handler.rs:L12004-12007](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L12004-L12007). [verified that they exist; the meaning of each is reported]
- **OSes that never phone home** are documented as staying in `Provisioning` ([tenant_management.md:L933](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/docs/configuration/tenant_management.md#L933)); the trigger would convert them to `Failed`. [verified]

**Impact.** A deadline needs its own anchor, re-armed by custom-iPXE reboots and phone-home changes. No such timestamp is stored today: the iPXE handler only clears a boolean ([ipxe.rs:L583-590](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/ipxe.rs#L583-L590)).

### F3. `Failed` is a poor target state (high)

- For non-BIOS causes the `Failed` arm only logs "stuck in failed state" and does nothing; recovery is force-delete or reprovision ([handler.rs:L11096-11125](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L11096-L11125)). It has no reference to a pending delete. Release has no state check ([release_one_instance](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/handlers/instance.rs#L822-L946)), so a released instance shows `Terminating` to the tenant and does not progress. [arm verified; release behaviour reported]
- A late phone-home only writes a timestamp ([instance.rs:L972-975](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-db/src/instance.rs#L972-L975)); it cannot recover the instance. [reported]
- The tenant sees `Failed` with no reason: the mapping drops the detail ([tenant.rs:L136](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status/tenant.rs#L136)) and `state_details` is hard-coded empty ([status.rs:L191](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status.rs#L191)), although the proto documents it as "An optional message which can contain details about the state" ([forge.proto:L5641-5643](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/proto/forge.proto#L5641-L5643)). [verified]
- REST maps `FAILED` to `Error` with the fixed text "Instance is in error state" ([instance.go:L2697-2698](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/workflow/pkg/activity/instance/instance.go#L2697-L2698)) and never reads `StateDetails` outside generated code and tests. [verified]

**Impact.** The issue's "failure detail visible through the API" needs new plumbing in Core and REST, and the failure state needs a recovery and release path. See [#8325](https://github.com/dsx-ai-factory/infra-controller/issues/8325) and PR [#5087](https://github.com/dsx-ai-factory/infra-controller/issues/5087).

### F4. The documented stance and the SLA mechanism both argue against an automatic failure (medium)

- "NICo does not impose a hard timeout on the provisioning workflow... The platform does not automatically fail a provisioning workflow" ([faq.md:L228](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/docs/faq.md#L228)); "NICo does not directly detect OS boot failures" ([faq.md:L203](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/docs/faq.md#L203)). [verified]
- SLAs are observability: a breach rewrites a `Wait` or `DoNothing` outcome into an error and never transitions ([processor.rs:L840-849](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/state-controller/src/controller/processor.rs#L840-L849)), and `Ready` is documented as a state that "can never fire" ([per-object-state-metrics.md:L99](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/docs/design/per-object-state-metrics.md#L99)). `Ready` returns `no_sla()` ([mod.rs:L3825](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L3825)) and [state_sla](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L3685-L3690) takes no instance data. [verified]

**Impact.** Direction (a) fits the documented stance and needs only a new `state_sla` input. Direction (c) contradicts the FAQ and would need it updated.

### F5. What signals exist today (medium)

- **After iPXE is served: none.** The flag clears ([ipxe.rs:L583-590](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/ipxe.rs#L583-L590)) and the `Ready` arm falls through to doing nothing. No health probe, alert, metric or REST status covers a pending phone-home. [verified for the code path; the "nothing else" search is reported]
- **Before iPXE is served:** the [#5225](https://github.com/dsx-ai-factory/infra-controller/issues/5225) retry ([handler.rs:L10547-10557](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L10547-L10557)) restarts every 90 minutes ([controller.rs:L213-215](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/config/controller.rs#L213-L215)) for 15 periods ([handler.rs:L7053](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L7053)), then `ManualInterventionRequired`, an operator metric that does not cover `Assigned/Failed` ([io.rs:L447-468](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/io.rs#L447-L468)). [verified; the io.rs coverage is reported]
- **Excluded cases:** operator-managed networking and External OS (see section 3). [verified]

### F6. "Pending phone-home" measures the whole guest, not the installer (medium)

Phone-home is injected into the target OS's user-data, not the installer's (PR [#3859](https://github.com/dsx-ai-factory/infra-controller/issues/3859), merged; the injection is [insertPhoneHome](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/api/pkg/api/model/util/util.go#L302-L349)). It therefore completes only after install, first boot and the cloud-init final stage. Issue [#7455](https://github.com/dsx-ai-factory/infra-controller/issues/7455) (closed) shows another cause of an endless wait: images whose cloud-init was never seeded never phone home. [verified for the injection comment; the issue and PR are read from their descriptions]

**Impact.** A deadline cannot tell an installer hang from a first-boot or cloud-init failure, so a failure message should say "no phone-home received", not "installer hung". Installer-level signals are [#8241](https://github.com/dsx-ai-factory/infra-controller/issues/8241). The earlier fix for clearing the contact on reinstall is [#1935](https://github.com/dsx-ai-factory/infra-controller/issues/1935).

### F7. Prior art: a draft PR proposed most of this and was auto-closed as stale (opportunity)

PR [#5087](https://github.com/dsx-ai-factory/infra-controller/issues/5087) ("gate Assigned/Ready on provisioning-completion evidence for custom iPXE boots", draft, 20 files) proposed: a new state `Assigned/WaitingForProvisioningComplete` that re-serves the tenant script instead of declaring `Ready`; stored serve tracking (`custom_pxe_serve_count`, `custom_pxe_last_served_at`, migration `20260817154233_custom_pxe_serve_tracking.sql`); completion evidence of a fresh phone-home or a 15-minute quiet window; bounded attempts (`max_provisioning_serves`, `provisioning_deadline`) ending in `Failed { ProvisioningFailed }`; and recovery by custom-iPXE reboot or deletion from both states. A reviewer raised one concern (collision with allocation into unmanaged networks). It was marked stale on 2026-09-18 and auto-closed by the bot on 2026-09-26, with no human rejection. [reported from the PR page; the file diffs were not read]

**Impact.** It answers the anchor (F2), the "state that also serves iPXE" question (F1) and the recovery question (F3). Its author and reviewers should be asked before a new design starts.

### F8. A new persisted failure cause has a rollout-compatibility cost (medium)

Failure causes are stored as JSON in the controller state ([mod.rs:L2476](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L2476)); an older binary cannot decode an unknown variant, a per-object error that leaves the object stuck [reported]. The repo has both precedents: gated ([mod.rs:L2048-2060](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L2048-L2060) with [controller.rs:L120](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/config/controller.rs#L120)) and ungated ([waiting_for_measurements_outcome](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/lib.rs#L127-L150)). Downgrade is unsupported by policy; the exposure is mixed-version rolling updates. [reported]

### F9. Configuration conventions (low)

New controller settings live in [MachineStateControllerConfig](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/config/controller.rs#L39-L153) (`deny_unknown_fields`), are read at startup, and are documented in several places; unknown keys only warn by default ([README.md:L8-11](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/cfg/README.md#L8-L11)), so a new key does not break rollback as feared. [verified]

### F10. A per-OS deadline spans many layers (medium)

The OS-definition surface includes the proto ([OperatingSystem](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/proto/forge.proto#L12581-L12604)), the Rust model ([OperatingSystem](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/operating_system_definition.rs#L31-L54)), DB migrations on both sides, handlers, admin CLI, web UI, REST models and OpenAPI. The REST inventory sync overwrites OS fields from Core every cycle, so a new field must be mapped there ([operatingsystem.go:L1152-1173](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/workflow/pkg/activity/operatingsystem/operatingsystem.go#L1152-L1173)). Instances snapshot the phone-home flag at creation ([instance.rs:L1965](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-db/src/instance.rs#L1965)), so a changed per-OS value would not reach existing instances. Root AGENTS.md caps a PR at two domains, so this ships as several PRs. [layer list reported; lines resolved from git]

### F11. Visibility of any new status is delayed and thin (medium)

Tenant detail is empty today and its granularity is an open maintainer decision ([#8325](https://github.com/dsx-ai-factory/infra-controller/issues/8325): "needs a decision on how granular we want the underlying states exposed"). REST learns of state changes through periodic site inventory, up to about 3 minutes late ([#9542](https://github.com/dsx-ai-factory/infra-controller/issues/9542)). [issues read from their descriptions]

## 6. Related discussion in the repo

Found by following links, searching for items that mention the issue, and keyword-searching issues and PRs for the feature's terms.

| Item | State | Relevance |
|---|---|---|
| [#10091](https://github.com/dsx-ai-factory/infra-controller/issues/10091) Distinguish boot handoff from guest readiness | open, assigned to maintainer ajf, "needs some discussion" | Twin problem for phone-home disabled; asks for handoff vs verified readiness and an opt-in bounded confirmation. Decide jointly. |
| [#8325](https://github.com/dsx-ai-factory/infra-controller/issues/8325) Populate tenant `state_details` | open, assigned to thossain-nv; ajf: needs a decision on granularity | The failure reason has to travel here (F3, F11). |
| [#8241](https://github.com/dsx-ai-factory/infra-controller/issues/8241) Detect stalled autoinstall installs | open | Companion; installer-level signal. |
| PR [#5087](https://github.com/dsx-ai-factory/infra-controller/issues/5087) Gate Ready on provisioning-completion evidence | draft, auto-closed stale | Prior art for state, anchor, deadline, recovery (F7). |
| [#5100](https://github.com/dsx-ai-factory/infra-controller/issues/5100), PR [#5283](https://github.com/dsx-ai-factory/infra-controller/issues/5283), PR [#5961](https://github.com/dsx-ai-factory/infra-controller/issues/5961), [#5951](https://github.com/dsx-ai-factory/infra-controller/issues/5951), PR [#7676](https://github.com/dsx-ai-factory/infra-controller/issues/7676) | open / merged then reverted / closed / backport | Why `Ready` is immediate (F1). |
| [#5225](https://github.com/dsx-ai-factory/infra-controller/issues/5225), PR [#5258](https://github.com/dsx-ai-factory/infra-controller/issues/5258), PR [#5425](https://github.com/dsx-ai-factory/infra-controller/issues/5425), PR [#5760](https://github.com/dsx-ai-factory/infra-controller/issues/5760) | closed | The existing pre-iPXE retry and a related custom-boot retry. |
| PR [#3859](https://github.com/dsx-ai-factory/infra-controller/issues/3859), [#7455](https://github.com/dsx-ai-factory/infra-controller/issues/7455), [#1935](https://github.com/dsx-ai-factory/infra-controller/issues/1935), PR [#5094](https://github.com/dsx-ai-factory/infra-controller/issues/5094) | closed | What phone-home means and why the contact is cleared on reinstall (F6). |
| [#1865](https://github.com/dsx-ai-factory/infra-controller/issues/1865) Support instances being ready without updates from system | closed | Origin of the "operator-managed" exclusion (instances stuck pending when NICo cannot observe boot). |
| [#3175](https://github.com/dsx-ai-factory/infra-controller/issues/3175) Make stuck machines and provisioning outcomes alertable | closed | Origin of the SLA and stuck-state metrics. |
| [#9542](https://github.com/dsx-ai-factory/infra-controller/issues/9542) REST machine state lags core by up to 3 minutes | open | Delay in surfacing any new status (F11). |
| PR [#10330](https://github.com/dsx-ai-factory/infra-controller/issues/10330) Detect restarts via the power driver | open, opened 2026-12-11 | In-flight work next to `Ready` and restart evidence; check conflicts before design. |
| [#8938](https://github.com/dsx-ai-factory/infra-controller/issues/8938) Reconcile instance reboots through the machine controller | open | Changes the `Ready` arm and the custom-iPXE reboot path. |
| [#5938](https://github.com/dsx-ai-factory/infra-controller/issues/5938) API to release or reset a machine whose instance is unreachable | closed | Release of a stranded instance (F3). |
| [#9667](https://github.com/dsx-ai-factory/infra-controller/issues/9667) Developer observability for machine provisioning | open | Adjacent observability work. |

### 6.1 Is there already a PR that fixes this?

**No**, as of 2026-12-11 (about 20:30 UTC). Five independent checks:

| Check | Result |
|---|---|
| GitHub's own link data (closing and linked PRs, cross-references) on [#8240](https://github.com/dsx-ai-factory/infra-controller/issues/8240), [#10091](https://github.com/dsx-ai-factory/infra-controller/issues/10091), [#8325](https://github.com/dsx-ai-factory/infra-controller/issues/8325), [#8241](https://github.com/dsx-ai-factory/infra-controller/issues/8241) | None on any of the four. |
| PRs that mention those issue numbers | None relevant; the hits were numeric coincidences in unrelated PRs. |
| Keyword search of open PRs: phone home, `state_details`, provisioning deadline or timeout, Ready SLA, `WaitingForRebootToReady`, guest readiness, boot handoff, stalled install | Nothing relevant. |
| File-overlap scan: every open PR (175) compared with the files this analysis cites | Seven PRs change a large shared file (`handler.rs` or the `machine/mod.rs` model) for unrelated reasons: [#8892](https://github.com/dsx-ai-factory/infra-controller/issues/8892), [#9651](https://github.com/dsx-ai-factory/infra-controller/issues/9651), [#9653](https://github.com/dsx-ai-factory/infra-controller/issues/9653), [#9688](https://github.com/dsx-ai-factory/infra-controller/issues/9688), [#9699](https://github.com/dsx-ai-factory/infra-controller/issues/9699), [#10140](https://github.com/dsx-ai-factory/infra-controller/issues/10140), [#10354](https://github.com/dsx-ai-factory/infra-controller/issues/10354). None changes the tenant status mapping, the iPXE handler, the SLA and config code, the processor, or the REST instance mapping. [#10140](https://github.com/dsx-ai-factory/infra-controller/issues/10140) ("block allocation until DPUs apply network config") changes the allocation sequence before `Ready`; it is not about phone-home. |
| PRs merged since 2026-12-08 (100) | None concerns phone-home, a `Ready` deadline, `state_details` or guest readiness. |

Closest in-flight work: open PR [#10330](https://github.com/dsx-ai-factory/infra-controller/issues/10330) moves restart detection into the BMC power drivers (it changes `bmc-backend`, `bmc-drivers` and one reboot test, not the status or SLA code). It could become groundwork for re-gating `Ready` where restart evidence exists, which is why it is in section 6, but it does not address this issue. Closest prior attempt: draft PR [#5087](https://github.com/dsx-ai-factory/infra-controller/issues/5087), auto-closed as stale (F7).

Limits: the checks read public pages and the public search API, so keyword search can miss a PR that uses none of the terms (the file-overlap scan covers that case), and file lists for very large PRs can be truncated. Repeat the check when the design stage starts; the open-PR list changes daily.

## 7. Scope of the work by direction

Triage estimate of which entries each direction touches; the architect confirms during design. Directions can combine, and the per-OS option adds to any other.

| Direction | Definitions to update | New items | Context touched | Existing tests to keep green | Tests to write |
|---|---|---|---|---|---|
| **a**: SLA / alert only (no state transition) | 7 | 2 | 3 | 4 | 9 |
| **b**: Operator escalation (manual-intervention style) | 7 | 2 | 2 | 4 | 9 |
| **c**: Transition to Failed (as proposed) | 14 | 3 | 3 | 5 | 12 |
| **os**: Per-OS deadline (adds to any of the above) | 4 | 3 | 1 | 0 | 1 |

Definitions compared with the commit the issue cites ("Since filing"): the `Ready` arm gained 69 lines and the tenant mapping 22 since the issue was filed.

<details><summary>Tests 1: prove the new behaviour works (to write)</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `ready_with_pending_phone_home_reports_time_above_sla` (planned) | Planned test | a | n/a | Backdate the Ready entry on an instance with phone-home enabled and no contact; assert the per-object SLA flag is set and the instance does not change state. |
| `ready_with_pending_phone_home_escalates_after_deadline` (planned) | Planned test | b | n/a | Past the deadline the controller outcome becomes the operator-escalation error and the instance stays Ready; tenant status stays Provisioning. |
| `ready_with_pending_phone_home_fails_with_timeout_cause` (planned) | Planned test | c | n/a | Past the deadline the instance moves to Assigned/Failed with the new timeout cause; tenant status becomes Failed. Follows the reload-and-assert pattern in AGENTS.md. |
| `phone_home_deadline_prefers_os_value_over_site_default` (planned) | Planned test | os | n/a | An OS definition with its own deadline overrides the site default for new instances; instances created earlier keep the value they were created with. |

</details>

<details><summary>Tests 2: basic regressions for the new behaviour (to write)</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `phone_home_before_deadline_keeps_instance_ready` (planned) | Planned test | a, b, c | n/a | Contact arrives inside the window: no SLA flag, no escalation, no Failed; tenant status goes Ready. |
| `instance_without_phone_home_is_never_touched_by_deadline` (planned) | Planned test | a, b, c | n/a | Phone-home disabled: no deadline logic runs at any age. |
| `operator_managed_networking_ignores_deadline` (planned) | Planned test | a, b, c | n/a | These instances already skip the phone-home wait and the pre-iPXE retry; the deadline must skip them too. |
| `external_os_instance_ignores_deadline` (planned) | Planned test | a, b, c | n/a | External OS never gets the pre-iPXE retry; state explicitly whether the deadline applies. |
| `deadline_disabled_by_default_leaves_behaviour_unchanged` (planned) | Planned test | a, b, c | n/a | With the setting unset, every existing phone-home test behaves exactly as today (rollout safety). |

</details>

<details><summary>Tests 3: unlikely edge cases (to write)</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `enabling_phone_home_on_long_running_ready_instance_does_not_trip_deadline` (planned) | Planned test | a, b, c | n/a | Found in triage: the Ready entry can be months old when phone-home is switched on, so a Ready-entry clock would fire immediately. |
| `custom_ipxe_reboot_rearms_deadline_from_the_reboot` (planned) | Planned test | a, b, c | n/a | A custom-iPXE reboot clears the contact while the state stays Ready with an old timestamp; the deadline must restart from the reboot. |
| `ready_reentered_after_network_update_does_not_reset_or_trip_deadline` (planned) | Planned test | a, b, c | n/a | Ready is re-entered after network-config update, host firmware and DPU reprovision; each re-stamps the entry time. |
| `late_phone_home_after_timeout_follows_chosen_recovery_policy` (planned) | Planned test | c | n/a | Depends on decision 4: a late contact either recovers the instance or is recorded and ignored. Today Failed has no recovery for non-BIOS causes. |
| `release_of_timed_out_instance_progresses_to_deletion` (planned) | Planned test | c | n/a | The Failed arm ignores a pending delete today, so a released instance would sit in Terminating until a force-delete. |
| `older_reader_tolerates_new_failure_cause` (planned) | Planned test | c | n/a | A controller_state containing the new variant must not break readers that predate it, or be gated off until readers are upgraded. |

</details>

<details><summary>Tests 4: existing tests guarding neighbouring behaviour</summary>

Unrelated-regression coverage comes from the full CI suites; these are the nearest existing tests.

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `existing_ready_prerequisites_and_precedence` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status/tenant.rs#L418-L453)) | Existing test | c | +36 / −0 | Pins that an enrolled instance must contact home before the tenant sees Ready. Must keep passing; needs extending if the tenant mapping gains a timeout outcome. |
| `test_instance_phone_home` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core-integration-tests/tests/integration/instance_creation.rs#L159-L230)) | Existing test | a, b, c | +72 / −0 | End-to-end provisioning with phone-home: Provisioning until the guest calls home, then Ready. The baseline the deadline must not disturb. |
| `test_update_instance_config` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/tests/instance_config_update.rs#L2262-L2547)) | Existing test | a, b, c | moved only | Enables phone-home on a live instance and expects Provisioning until a contact arrives. It is the live example of the stale-clock case. |
| `test_assigned_ready_retries_pending_provisioning_boot` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/tests/machine_states.rs#L5111-L5348)) | Existing test | b, c | moved only | Pins the #5225 pre-iPXE retry and its budget. Template for new state-machine tests, and a precedence guard for any new check in the Ready arm. |
| `instance_reboot_precedes_provisioning_retry` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/tests/instance_reboot.rs#L1613-L1665)) | Existing test | b, c | +53 / −0 | Fixes the order of arms in Ready; a deadline check must not jump ahead of reboot handling. |
| `test_state_sla` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/tests/machine_states.rs#L2797-L2831)) | Existing test | a | moved only | Exercises SLA breach handling end to end; extend it if Ready gains an SLA. |
| `state_sla_maps_machine_states_and_health_to_limits` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L6080-L6498)) | Existing test | a | +8 / −4 | The SLA table test that pins "an assigned Ready machine has no SLA"; must change deliberately under direction (a). |

</details>

<details><summary>Production code: Core state machine and API handlers</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `batch_persist (instance allocation)` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-db/src/instance.rs#L1934-L2135)) | Unchanged (context) | os | +13 / −5 | Creates instances: sets the pxe-pending flag (false for external OS) and stores the phone-home flag per instance. Shows why a per-OS value would not reach existing instances. |
| `InstanceState` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L2954-L2992)) | Unchanged (context) | - | moved only | The instance lifecycle states, from set-up through Ready to release. Orientation only. |
| `WaitingForRebootToReady arm` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L10240-L10272)) | Unchanged (context) | - | +3 / −5 | Sends ForceRestart and declares Ready immediately, because the tenant iPXE is only served in Ready. The verification gate that tried to change this was reverted in #5961. |
| `Ready arm of the instance handler` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L10273-L10627)) | Would update | b, c | +69 / −8 | Steady-state handler. A deadline check would go here, after the deletion, reprovision and custom-PXE arms and next to the pre-iPXE retry. |
| `trigger_reboot_if_needed_with_policy` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L6948-L7160)) | Unchanged (context) | b, c | +42 / −38 | Retry budget used by the #5225 retry: 15 periods of failure_retry_time (90 min default), then ManualInterventionRequired. |
| `Failed arm of the instance handler` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/handler.rs#L11096-L11125)) | Would update | c | moved only | For non-BIOS causes it only logs "stuck in failed state" and does nothing, and it ignores a pending delete. Under direction (c) it needs a recovery and release path. |
| `get_pxe_instructions` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/ipxe.rs#L297-L694)) | Would update | a, b, c | +23 / −27 | Serves the tenant iPXE while the instance is already Ready and clears the pxe-pending flag. No timestamp is stored, so this is the natural place to record "installer started". |
| `invoke_power` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/handlers/instance.rs#L1042-L1347)) | Would update | a, b, c | +206 / −108 | A custom-iPXE reboot clears phone_home_last_contact here without any state change; the deadline clock must be re-armed at the same point. |
| `update_phone_home_last_contact` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-core/src/handlers/instance.rs#L948-L1040)) | Would update | c | moved only | The RPC the guest ends up calling. Under direction (c) it decides what a late contact does to a timed-out instance. |
| `"phone-home pending since" anchor` (planned) | Would add | a, b, c | n/a | There is no stored time for installer start or pending start. Needs a persisted timestamp or a documented approximation, re-armed by custom-iPXE reboots and phone-home changes. |

</details>

<details><summary>Production code: tenant-visible status</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `instance_status_tenant_state` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status/tenant.rs#L26-L164)) | Would update | c | +22 / −0 | Derives the tenant status. Ready plus pending phone-home is Provisioning with a TODO for a time window; the Failed arm drops the failure detail. |
| `instance_status_from_config_and_observation` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/src/model/instance/status.rs#L63-L204)) | Would update | c | +2 / −0 | Builds the tenant status with state_details hard-coded to an empty string, so a timeout reason has nowhere to go today. |

</details>

<details><summary>Production code: SLA and observability</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `state_sla` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L3676-L3950)) | Would update | a | +23 / −2 | Ready returns no_sla() and the function takes no instance data, so it cannot see phone-home. Direction (a) needs a new input here and in about ten callers. |
| `MachineSlaConfig default` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/slas.rs#L143-L148)) | Would update | a | unchanged | Derives SLA limits from failure_retry_time; a phone-home SLA would be added here. |
| `SLA breach handling in the state-controller processor` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/state-controller/src/controller/processor.rs#L837-L852)) | Unchanged (context) | a | moved only | An SLA breach only rewrites a Wait or DoNothing outcome into a TimeInStateAboveSla error; it never transitions. This is why SLAs are described as observability. |
| `NicoMachinesStuckAboveSLACritical alert` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/helm/observability/alerts/nico-alerts.yaml#L58-L68)) | Unchanged (context) | a | moved only | Keyed on state="assigned" above SLA, so a Ready SLA would probably reach the existing alerts without rule changes (inferred, not exercised). |

</details>

<details><summary>Production code: persisted failure state and escalation</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `FailureCause` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L2474-L2523)) | Would update | c | moved only | Persisted as JSON in controller_state. A new timeout variant is unreadable by older binaries; the repo has both gated and ungated precedents. |
| `FailureCause metric_label` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/machine/mod.rs#L3265-L3289)) | Would update | c | moved only | Every cause needs a bounded metric label token. |
| `waiting_for_measurements_outcome` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/lib.rs#L127-L150)) | Unchanged (context) | c | +24 / −0 | Closest precedent: a configured timeout that moves a waiting host to Failed with its own cause. |
| `manual_intervention_reason` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/io.rs#L447-L468)) | Would update | b, c | +7 / −0 | Covers top-level Failed only, not Assigned/Failed, so a new Assigned/Failed would not raise the operator metric. |
| `default-off rollout gate for the new persisted cause` (planned) | Would add | c | n/a | Follows the full_lockdown_recovery_enabled precedent so mixed-version rolling updates cannot write a state older readers cannot decode. |

</details>

<details><summary>Production code: configuration</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `MachineStateControllerConfig` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/config/controller.rs#L39-L153)) | Would update | a, b, c | +29 / −1 | Home of failure_retry_time and the measurements timeout; a deadline key would be added here (read at startup, restart required, deny_unknown_fields on the struct). |
| `failure_retry_time_default` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/machine-controller/src/config/controller.rs#L213-L215)) | Unchanged (context) | a, b, c | moved only | Shows the default-function convention a new setting would follow (90 minutes here). |
| `phone-home deadline setting and default` (planned) | Would add | a, b, c | n/a | New duration setting with a documented default, hard cap and range check per STYLE_GUIDE; also needs the config README table, helm values and the configurability book page. |

</details>

<details><summary>Production code: REST layer</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `getNICoInstanceStatus` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/workflow/pkg/activity/instance/instance.go#L2682-L2710)) | Would update | c | moved only | Maps Core tenant FAILED to REST status "Error" with the fixed text "Instance is in error state"; StateDetails is never read, so a timeout reason would be lost. |

</details>

<details><summary>Production code: per-OS definition surface (only if a per-OS deadline is chosen)</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `message OperatingSystem (proto)` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/rpc/proto/forge.proto#L12581-L12604)) | Would update | os | moved only | Where a per-OS deadline field would be declared (optional, then buf breaking check and REST proto regeneration). |
| `OperatingSystem (Rust model)` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/crates/api-model/src/operating_system_definition.rs#L31-L54)) | Would update | os | unchanged | Rust model of an OS definition; carries phone_home_enabled today, a deadline field would sit beside it. |
| `OS inventory sync in UpdateOperatingSystemsInDB` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/workflow/pkg/activity/operatingsystem/operatingsystem.go#L1152-L1173)) | Would update | os | moved only | The sync overwrites REST OS fields from Core every cycle, so a new field must be mapped here or it is clobbered. |
| `OperatingSystem schema (OpenAPI)` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/rest-api/openapi/spec.yaml#L27240-L27608)) | Would update | os | +72 / −7 | Public schema; follows the nullability table in rest-api/AGENTS.md, then SDK generation and the openapi-breaking check. |
| `Core DB migration for the OS deadline column` (planned) | Would add | os | n/a | Additive, nullable, forward-only migration; plus api-db read/write code for operating_systems and instances if the value is copied per instance. |
| `REST DB migration and models for the OS deadline` (planned) | Would add | os | n/a | Go migration, DB model and API request/response models, handlers and instance create-time resolution. |
| `Remaining per-OS layers: admin CLI, web UI, nicocli/TUI, SDK, docs` (planned) | Would add | os | n/a | Admin CLI args and generated docs, web UI templates, handwritten TUI prompts and SDK helpers, OpenAPI snippets, test fixtures. Root AGENTS.md caps a PR at two domains, so this splits into several PRs. |

</details>

<details><summary>Documentation to update</summary>

| Entry | Kind | Directions | Since filing | Purpose |
|---|---|---|---|---|
| `FAQ: upper bound on waiting for Ready` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/docs/faq.md#L226-L228)) | Would update | a, b, c | moved only | States that NICo has no hard provisioning timeout and does not auto-fail provisioning; must change if direction (c) is chosen and be clarified under (a) or (b). |
| `tenant_management.md: phone-home caveats` ([source](https://github.com/dsx-ai-factory/infra-controller/blob/45894f7545ef411d78d5f09d168bf36ef49c5f9c/docs/configuration/tenant_management.md#L932-L934)) | Would update | a, b, c | +1 / −1 | Documents that a missing callback leaves the instance in Provisioning indefinitely; needs the new behaviour, the setting and the per-OS option described. |

</details>

## 8. Draft comment for maintainers (not posted)

For a human to proofread and post. Never posted automatically.

```text
Triage notes against main at 45894f754 (the cited lines have moved: the TODO is now in tenant.rs, the Ready SLA arm in api-model machine/mod.rs, and the #5225 retry in the machine-controller handler).

The gap is real: after Core serves the tenant iPXE script nothing bounds a pending phone-home and no metric or alert covers it. Details that affect the design:
1. Ready is entered right after the restart request and the iPXE script is served later while already in Ready, so "time since entering Ready" is not "time since the installer started". Moving Ready later was tried (#5283) and reverted (#5961, #5951).
2. That clock also misfires on healthy instances: enabling phone-home on a running instance, or clearing contact on a custom-iPXE reboot, changes the pending condition without a state change.
3. Assigned/Failed has no recovery for non-BIOS causes, ignores a pending delete, and the tenant sees empty state_details (REST shows Error with a fixed message).
4. docs/faq.md says NICo does not impose hard timeouts or auto-fail provisioning, and SLAs only observe.

This overlaps #10091 (phone-home disabled), #8325 (state_details) and the closed draft #5087, which proposed a state, stored serve timestamps, a deadline and a Failed cause. Should the first step be an SLA/alert for Ready with pending phone-home, an operator escalation, or a transition to Failed? And can this be settled together with #10091 and #8325?
```

## 9. Evidence, method and limits

- **Verified** items were read by the orchestrator at the reviewed commit; the document resolves every link mechanically from git, so a link that does not point at the described code fails the build of this document.
- **Reported** items come from the investigators or from issue and PR descriptions and were not re-read. The adversarial pass corrected the first draft in several places (the "no other path" claim about `Ready` entry, the config-rollback worry, the scope of the PATCH-style paths).
- No runtime, database or logs were used and nothing was built or run. Investigators share a model's blind spots; agreement between them is weaker than a reproduced failure.
- Not read in full: PR [#5087](https://github.com/dsx-ai-factory/infra-controller/issues/5087) file diffs, PR [#10330](https://github.com/dsx-ai-factory/infra-controller/issues/10330) beyond its summary, issue [#5951](https://github.com/dsx-ai-factory/infra-controller/issues/5951) comments, and issue comments on most related items (only descriptions were read for several).
- External references in the issue (kernel and distribution bugs) are context only and were not analysed.
- Companion artifact: an offline HTML report (`scope-preview-8240.html`, generated locally) with the clickable flow diagram, source viewer and the full test and function lists; it is not part of this PR.
