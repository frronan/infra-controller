/*
 * SPDX-FileCopyrightText: Copyright (c) 2026 NVIDIA CORPORATION & AFFILIATES. All rights reserved.
 * SPDX-License-Identifier: Apache-2.0
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

//! Tests for the optional SLA on `Assigned/Ready` hosts whose instance is still
//! awaiting phone-home, and for the setting that configures it.
//!
//! Time is never slept on. `ConfigVersion::invalid()` is a state entry that is
//! certainly older than any limit, `ConfigVersion::initial()` is certainly younger
//! than the limits used here, and `aged` stamps a version a known number of minutes
//! in the past, far from every limit it is compared with.

use std::collections::HashMap;
use std::str::FromStr;
use std::time::Duration;

use carbide_test_support::Outcome::*;
use carbide_test_support::{Check, check_values, scenarios, value_scenarios};
use carbide_uuid::instance::InstanceId;
use carbide_uuid::machine::{HostMachineId, MachineId};
use carbide_uuid::network::NetworkSegmentId;
use config_version::ConfigVersion;
use mac_address::MacAddress;
use serde::Deserialize;

use super::{
    HostPlatformConfigurationState, InstanceState, ManagedHostState, RetryInfo, slas, state_sla,
    state_sla_with_instance,
};
use crate::instance::config::InstanceConfig;
use crate::instance::config::network::InstanceNetworkConfig;
use crate::instance::config::tenant_config::TenantConfig;
use crate::instance::snapshot::InstanceSnapshot;
use crate::instance::status::InstanceStatusObservations;
use crate::metadata::Metadata;
use crate::os::{InlineIpxe, OperatingSystem, OperatingSystemVariant};

/// The range stated by the validation error, as the contract spells it.
const RANGE_TEXT: &str = "at least 1m and at most 7d";

/// A host machine id (`fm100h...`); a DPU id (`fm100d...`) would not convert to the
/// instance's host id.
const HOST_ID: &str = "fm100htjtiaehv1n5vh67tbmqq4eabcjdng40f7jupsadbedhruh6rag1l0";

fn minutes(count: u64) -> Duration {
    Duration::from_secs(count * 60)
}

fn hours(count: u64) -> Duration {
    minutes(count * 60)
}

fn days(count: u64) -> Duration {
    hours(count * 24)
}

/// A state entry that happened `age` ago. The version text carries the timestamp in
/// microseconds, so the time in state is `age` plus the few microseconds the test
/// takes to run.
fn aged(age: chrono::Duration) -> ConfigVersion {
    let stamp = (chrono::Utc::now() - age).timestamp_micros();
    ConfigVersion::from_str(&format!("V1-T{stamp}")).unwrap()
}

fn ready() -> ManagedHostState {
    ManagedHostState::Assigned {
        instance_state: InstanceState::Ready,
    }
}

fn dpu_networked() -> InstanceNetworkConfig {
    InstanceNetworkConfig::for_segment_ids(&[NetworkSegmentId::from(uuid::Uuid::nil())], &[], &[])
}

/// Every interface is on the operator's host-inband network.
fn operator_managed() -> InstanceNetworkConfig {
    let mut network = dpu_networked();
    for interface in &mut network.interfaces {
        interface.host_inband_mac_address = Some(MacAddress::new([2, 0, 0, 0, 0, 1]));
    }
    network
}

/// An instance that is awaiting phone-home: enabled, no contact, DPU networking, not
/// being deleted. Tests change one thing at a time from here.
fn awaiting_instance() -> InstanceSnapshot {
    InstanceSnapshot {
        id: InstanceId::nil(),
        machine_id: HostMachineId::from_str(HOST_ID).unwrap(),
        instance_type_id: None,
        metadata: Metadata::default(),
        config: InstanceConfig {
            tenant: TenantConfig {
                tenant_organization_id: "tenant-a".parse().unwrap(),
                tenant_keyset_ids: Vec::new(),
                hostname: None,
            },
            os: OperatingSystem {
                user_data: None,
                variant: OperatingSystemVariant::Ipxe(InlineIpxe {
                    ipxe_script: "boot".to_string(),
                }),
                phone_home_enabled: true,
                run_provisioning_instructions_on_every_boot: false,
            },
            network: dpu_networked(),
            infiniband: Default::default(),
            network_security_group_id: None,
            extension_services: Default::default(),
            nvlink: Default::default(),
            spxconfig: Default::default(),
            power_profile: None,
        },
        nic_firmware_snapshot: None,
        config_version: ConfigVersion::initial(),
        network_config_version: ConfigVersion::initial(),
        ib_config_version: ConfigVersion::initial(),
        nvlink_config_version: ConfigVersion::initial(),
        spx_config_version: ConfigVersion::initial(),
        storage_config_version: ConfigVersion::initial(),
        extension_services_config_version: ConfigVersion::initial(),
        observations: InstanceStatusObservations {
            network: HashMap::new(),
            extension_services: HashMap::new(),
            phone_home_last_contact: None,
        },
        use_custom_pxe_on_boot: false,
        custom_pxe_reboot_requested: false,
        deleted: None,
        update_network_config_request: None,
    }
}

/// The awaiting instance with one change applied.
fn instance_with(change: impl FnOnce(&mut InstanceSnapshot)) -> InstanceSnapshot {
    let mut instance = awaiting_instance();
    change(&mut instance);
    instance
}

fn health(alerts: Vec<health_report::HealthProbeAlert>) -> health_report::HealthReport {
    health_report::HealthReport {
        source: "test".to_string(),
        triggered_by: None,
        observed_at: Some(chrono::Utc::now()),
        successes: vec![],
        alerts,
    }
}

fn alert(
    classifications: Vec<health_report::HealthAlertClassification>,
) -> health_report::HealthProbeAlert {
    health_report::HealthProbeAlert {
        id: health_report::HealthProbeId::heartbeat_timeout(),
        target: None,
        in_alert_since: Some(chrono::Utc::now()),
        message: "test alert".to_string(),
        tenant_message: None,
        classifications,
    }
}

fn excluded() -> health_report::HealthProbeAlert {
    alert(vec![
        health_report::HealthAlertClassification::exclude_from_state_machine_sla(),
    ])
}

fn unrelated() -> health_report::HealthProbeAlert {
    alert(vec![
        health_report::HealthAlertClassification::prevent_allocations(),
    ])
}

/// Which public function is asked for the SLA.
enum Entry {
    /// `state_sla`, which has no instance.
    Plain,
    /// `state_sla_with_instance` with this instance.
    WithInstance(Option<Box<InstanceSnapshot>>),
}

fn with_instance(instance: Option<InstanceSnapshot>) -> Entry {
    Entry::WithInstance(instance.map(Box::new))
}

struct Row {
    entry: Entry,
    /// The configured phone-home limit; `None` is the setting unset.
    limit: Option<Duration>,
    state: ManagedHostState,
    version: ConfigVersion,
    health: health_report::HealthReport,
}

/// An `Assigned/Ready` row whose state entry is certainly older than any limit and
/// which has no health alert. A wrongly applied SLA is therefore visible as an
/// SLA that is above its limit.
fn ready_row(entry: Entry, limit: Option<Duration>) -> Row {
    Row {
        entry,
        limit,
        state: ready(),
        version: ConfigVersion::invalid(),
        health: health(vec![]),
    }
}

/// The SLA and whether the time in state is above it.
fn evaluate(row: Row) -> (Option<Duration>, bool) {
    let config = slas::MachineSlaConfig::new(chrono::Duration::minutes(10))
        .with_phone_home_pending(row.limit);
    let machine_id = MachineId::from_str(HOST_ID).unwrap();
    let sla = match &row.entry {
        Entry::Plain => state_sla(&machine_id, &row.state, &row.version, &row.health, &config),
        Entry::WithInstance(instance) => state_sla_with_instance(
            &machine_id,
            &row.state,
            &row.version,
            &row.health,
            &config,
            instance.as_deref(),
        ),
    };
    (sla.sla, sla.time_in_state_above_sla)
}

/// AC-1: the SLA is opt-in. With the setting unset an awaiting instance gets no SLA,
/// however stale the state is.
#[test]
fn ready_has_no_sla_while_the_limit_is_unset() {
    check_values(
        [
            Check {
                scenario: "an instance awaiting phone-home",
                input: ready_row(with_instance(Some(awaiting_instance())), None),
                expect: (None, false),
            },
            Check {
                scenario: "an instance that has already phoned home",
                input: ready_row(
                    with_instance(Some(instance_with(|instance| {
                        instance.observations.phone_home_last_contact = Some(chrono::Utc::now());
                    }))),
                    None,
                ),
                expect: (None, false),
            },
            Check {
                scenario: "no instance",
                input: ready_row(with_instance(None), None),
                expect: (None, false),
            },
        ],
        evaluate,
    );
}

/// AC-1: setting the limit changes only the awaiting `Assigned/Ready` state. The
/// other states, and `Ready` seen without an instance, keep their previous SLA.
#[test]
fn a_set_limit_leaves_every_other_sla_unchanged() {
    let limit = Some(hours(2));
    let awaiting = || with_instance(Some(awaiting_instance()));
    let assigned = |instance_state| Row {
        state: ManagedHostState::Assigned { instance_state },
        ..ready_row(awaiting(), limit)
    };
    check_values(
        [
            Check {
                scenario: "state_sla has no instance, so Ready has no SLA",
                input: ready_row(Entry::Plain, limit),
                expect: (None, false),
            },
            Check {
                scenario: "the host's own Ready state has no SLA",
                input: Row {
                    state: ManagedHostState::Ready,
                    ..ready_row(awaiting(), limit)
                },
                expect: (None, false),
            },
            Check {
                scenario: "an initializing instance keeps the assigned SLA",
                input: assigned(InstanceState::Init),
                expect: (Some(minutes(30)), true),
            },
            Check {
                scenario: "the state before Ready keeps the assigned SLA",
                input: assigned(InstanceState::WaitingForRebootToReady),
                expect: (Some(minutes(30)), true),
            },
            Check {
                scenario: "host platform configuration keeps its extended SLA",
                input: assigned(InstanceState::HostPlatformConfiguration {
                    platform_config_state: HostPlatformConfigurationState::CheckHostConfig,
                }),
                expect: (Some(minutes(90)), true),
            },
            Check {
                scenario: "discovery-image booting keeps the failure-retry based SLA",
                input: assigned(InstanceState::BootingWithDiscoveryImage {
                    retry: RetryInfo { count: 1 },
                }),
                expect: (Some(minutes(11)), true),
            },
        ],
        evaluate,
    );
}

/// AC-2: with the limit set and the instance awaiting phone-home, the SLA is the
/// limit, and the time in state is above it if and only if it is greater than it.
#[test]
fn ready_sla_is_the_limit_while_awaiting_phone_home() {
    let awaiting = || with_instance(Some(awaiting_instance()));
    check_values(
        [
            Check {
                scenario: "entered Ready long ago: above the limit",
                input: ready_row(awaiting(), Some(hours(2))),
                expect: (Some(hours(2)), true),
            },
            Check {
                scenario: "entered Ready just now: within the limit",
                input: Row {
                    version: ConfigVersion::initial(),
                    ..ready_row(awaiting(), Some(hours(2)))
                },
                expect: (Some(hours(2)), false),
            },
            Check {
                scenario: "in Ready for 90 minutes against a one hour limit: above",
                input: Row {
                    version: aged(chrono::Duration::minutes(90)),
                    ..ready_row(awaiting(), Some(hours(1)))
                },
                expect: (Some(hours(1)), true),
            },
            Check {
                scenario: "in Ready for 90 minutes against a two hour limit: within",
                input: Row {
                    version: aged(chrono::Duration::minutes(90)),
                    ..ready_row(awaiting(), Some(hours(2)))
                },
                expect: (Some(hours(2)), false),
            },
            Check {
                scenario: "the smallest accepted limit is used as configured",
                input: ready_row(awaiting(), Some(minutes(1))),
                expect: (Some(minutes(1)), true),
            },
            Check {
                scenario: "the largest accepted limit is used as configured",
                input: ready_row(awaiting(), Some(days(7))),
                expect: (Some(days(7)), true),
            },
        ],
        evaluate,
    );
}

/// AC-3: each exclusion removes the SLA. All rows have the limit set and a stale
/// state entry, so a wrongly applied SLA would show as above its limit, and the
/// first row proves the same setup does produce an SLA without the exclusion.
#[test]
fn ready_has_no_sla_unless_the_instance_is_awaiting_phone_home() {
    let limit = Some(hours(1));
    let with = |change: fn(&mut InstanceSnapshot)| {
        ready_row(with_instance(Some(instance_with(change))), limit)
    };
    check_values(
        [
            Check {
                scenario: "control: the awaiting instance has the SLA",
                input: with(|_| {}),
                expect: (Some(hours(1)), true),
            },
            Check {
                scenario: "no instance",
                input: ready_row(with_instance(None), limit),
                expect: (None, false),
            },
            Check {
                scenario: "phone-home is disabled",
                input: with(|instance| instance.config.os.phone_home_enabled = false),
                expect: (None, false),
            },
            Check {
                scenario: "phone-home contact is already recorded",
                input: with(|instance| {
                    instance.observations.phone_home_last_contact = Some(chrono::Utc::now());
                }),
                expect: (None, false),
            },
            Check {
                scenario: "networking is operator-managed",
                input: with(|instance| instance.config.network = operator_managed()),
                expect: (None, false),
            },
            Check {
                scenario: "deletion was requested",
                input: with(|instance| instance.deleted = Some(chrono::Utc::now())),
                expect: (None, false),
            },
        ],
        evaluate,
    );
}

/// AC-4: a health alert classified `ExcludeFromStateMachineSla` waives the SLA even
/// though the instance is awaiting and the state is stale. Other alerts do not.
#[test]
fn an_sla_excluding_alert_waives_the_ready_sla() {
    let limit = Some(hours(1));
    let with_alerts = |alerts| Row {
        health: health(alerts),
        ..ready_row(with_instance(Some(awaiting_instance())), limit)
    };
    check_values(
        [
            Check {
                scenario: "a sole exclusion waives the SLA",
                input: with_alerts(vec![excluded()]),
                expect: (None, false),
            },
            Check {
                scenario: "one exclusion among other alerts waives the SLA",
                input: with_alerts(vec![unrelated(), excluded()]),
                expect: (None, false),
            },
            Check {
                scenario: "an alert with another classification leaves the SLA in effect",
                input: with_alerts(vec![unrelated()]),
                expect: (Some(hours(1)), true),
            },
        ],
        evaluate,
    );
}

/// The instance predicate behind the SLA: each condition of the contract on its own.
#[test]
fn an_instance_awaits_phone_home_only_while_all_conditions_hold() {
    value_scenarios!(
        run = |instance: InstanceSnapshot| instance.is_awaiting_phone_home();
        "awaiting" {
            awaiting_instance() => true,
            instance_with(|instance| instance.config.network = InstanceNetworkConfig::default())
                => true,
        }

        "not awaiting" {
            instance_with(|instance| instance.config.os.phone_home_enabled = false) => false,
            instance_with(|instance| {
                instance.observations.phone_home_last_contact = Some(chrono::Utc::now());
            }) => false,
            instance_with(|instance| instance.config.network = operator_managed()) => false,
            instance_with(|instance| instance.deleted = Some(chrono::Utc::now())) => false,
        }
    );
}

/// AC-5: the bounds are inclusive, one minute to seven days.
#[test]
fn phone_home_pending_limit_is_accepted_from_one_minute_to_seven_days() {
    scenarios!(
        run = |limit: Duration| slas::validate_phone_home_pending_sla(limit);
        "accepted" {
            minutes(1) => Yields(()),
            hours(1) => Yields(()),
            days(7) => Yields(()),
        }

        "below the minimum" {
            Duration::from_secs(59) => Fails,
            Duration::from_millis(59_999) => Fails,
            Duration::ZERO => Fails,
        }

        "above the maximum" {
            days(7) + Duration::from_secs(1) => Fails,
            days(7) + Duration::from_millis(1) => Fails,
            days(8) => Fails,
        }
    );
}

/// AC-5: a rejected value is reported with the allowed range and the value, and
/// different values give different messages (so the value really is in the text).
#[test]
fn phone_home_pending_limit_error_states_the_range_and_the_value() {
    struct Rejected {
        limit: Duration,
        /// Spellings of the value, any of which is acceptable.
        spelled: &'static [&'static str],
    }

    let message = |limit| slas::validate_phone_home_pending_sla(limit).unwrap_err();
    check_values(
        [
            Check {
                scenario: "below the minimum",
                input: Rejected {
                    limit: Duration::from_secs(59),
                    spelled: &["59"],
                },
                expect: (true, true),
            },
            Check {
                scenario: "zero",
                input: Rejected {
                    limit: Duration::ZERO,
                    spelled: &["0"],
                },
                expect: (true, true),
            },
            Check {
                scenario: "above the maximum",
                input: Rejected {
                    limit: days(8),
                    spelled: &["8d", "8 day", "8day", "691200"],
                },
                expect: (true, true),
            },
        ],
        |Rejected { limit, spelled }| {
            let text = message(limit);
            (
                text.contains(RANGE_TEXT),
                spelled.iter().any(|spelling| text.contains(spelling)),
            )
        },
    );

    let below = message(Duration::from_secs(59));
    let zero = message(Duration::ZERO);
    let above = message(days(8));
    assert_ne!(below, zero, "the value must be part of the message");
    assert_ne!(below, above, "the value must be part of the message");
    assert_ne!(zero, above, "the value must be part of the message");
}

/// AC-5: the setting is unset by default, however the config is made, and the
/// builder sets and clears it without touching the other limits.
#[test]
fn phone_home_pending_limit_is_unset_by_default() {
    let base = slas::MachineSlaConfig::new(chrono::Duration::minutes(10));
    let retry_limit = base.assigned_booting_with_discovery_image;
    value_scenarios!(
        run = |config: slas::MachineSlaConfig| config.phone_home_pending;
        "unset" {
            slas::MachineSlaConfig::new(chrono::Duration::minutes(10)) => None,
            slas::MachineSlaConfig::default() => None,
            base.clone().with_phone_home_pending(Some(hours(1)))
                .with_phone_home_pending(None) => None,
        }

        "set" {
            base.clone().with_phone_home_pending(Some(minutes(30))) => Some(minutes(30)),
        }
    );
    assert_eq!(
        base.with_phone_home_pending(Some(hours(1)))
            .assigned_booting_with_discovery_image,
        retry_limit,
        "setting the phone-home limit must not change the other limits"
    );
}

/// The shape the machine-controller config uses for the setting.
#[derive(Debug, Deserialize)]
struct SettingHolder {
    #[serde(default, deserialize_with = "slas::deserialize_phone_home_pending_sla")]
    phone_home_pending_sla: Option<chrono::Duration>,
}

fn parse_setting(json: &str) -> Result<Option<chrono::Duration>, String> {
    serde_json::from_str::<SettingHolder>(json)
        .map(|holder| holder.phone_home_pending_sla)
        .map_err(|error| error.to_string())
}

/// AC-5: the config value is optional, parsed as a duration string and bounded.
#[test]
fn phone_home_pending_setting_is_parsed_and_bounded() {
    scenarios!(
        run = |json: &str| parse_setting(json);
        "unset" {
            "{}" => Yields(None),
            r#"{"phone_home_pending_sla": null}"# => Yields(None),
        }

        "accepted" {
            r#"{"phone_home_pending_sla": "30m"}"# => Yields(Some(chrono::Duration::minutes(30))),
            r#"{"phone_home_pending_sla": "1m"}"# => Yields(Some(chrono::Duration::minutes(1))),
            r#"{"phone_home_pending_sla": "7d"}"# => Yields(Some(chrono::Duration::days(7))),
        }

        "out of range" {
            r#"{"phone_home_pending_sla": "59s"}"# => Fails,
            r#"{"phone_home_pending_sla": "0s"}"# => Fails,
            r#"{"phone_home_pending_sla": "8d"}"# => Fails,
        }

        "not a duration" {
            r#"{"phone_home_pending_sla": "invalid"}"# => Fails,
            r#"{"phone_home_pending_sla": ""}"# => Fails,
        }
    );
}

/// AC-5: an out-of-range setting is rejected with an error that names the section
/// and states the allowed range, so the operator can fix the file.
#[test]
fn phone_home_pending_setting_error_names_the_section_and_the_range() {
    struct Rejected(&'static str);

    check_values(
        [
            Check {
                scenario: "below the minimum",
                input: Rejected(r#"{"phone_home_pending_sla": "59s"}"#),
                expect: (true, true, true),
            },
            Check {
                scenario: "above the maximum",
                input: Rejected(r#"{"phone_home_pending_sla": "8d"}"#),
                expect: (true, true, true),
            },
        ],
        |Rejected(json)| {
            let error = parse_setting(json).unwrap_err();
            (
                error.contains("machine_state_controller."),
                error.contains("1m"),
                error.contains("7d"),
            )
        },
    );
}
