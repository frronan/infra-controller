# Components

NICo is a monorepo with three parts:

- **Core**: Rust services and agents in `crates/`. They run in the site next to the
  hardware.
- **REST**: Go services in `rest-api/`. They expose tenant and provider APIs on top
  of Core.
- **Deployment and documentation**: Helm charts, local development tooling, and docs.

This page maps each part to its directories so you can find the code for a feature.
For the runtime architecture, see the [architecture overview](architecture/overview.md).
For a shorter directory summary, see the [codebase overview](codebase_overview.md).

Crate directory names do not always match package names. For example, `crates/api/`
builds the `nico-api` binary, and many packages still carry the earlier `carbide-`
prefix. Check the package `name` in `Cargo.toml` before using `cargo -p`.

## Core (`crates/`)

### API server

| Directory | Role |
| --- | --- |
| `api/` | Thin launcher for the `nico-api` binary. |
| `api-core/` | gRPC handlers and server bootstrap. This is the largest crate. |
| `api-model/` | Domain models. |
| `api-db/` | Database access and migrations. |
| `api-web/` | Admin web UI. |
| `rpc/` | Protobuf definitions and conversions between gRPC and Rust types. |
| `admin-cli/` | The `nico-admin-cli` operator command-line client. |

### State controllers

Each controller moves one kind of object through its lifecycle. See
[state handling](architecture/state_handling.md) and the
[state machine](architecture/state_machines/managedhost.md) pages.

| Directory | Object |
| --- | --- |
| `state-controller/` | Shared controller framework. |
| `machine-controller/` | Managed hosts and DPUs. |
| `rack-controller/`, `rack/` | Racks. |
| `switch-controller/` | Switches. |
| `power-shelf-controller/` | Power shelves. |
| `network-segment-controller/` | Network segments. |
| `ib-partition-controller/` | InfiniBand partitions. |
| `vpc-prefix-controller/` | VPC prefixes. |
| `nvlink-domain-controller/` | NVLink domains. |
| `spdm-controller/` | Attestation. |
| `extension-service-controller/` | DPF Helm chart extension services. |

### Discovery and ingestion

| Directory | Role |
| --- | --- |
| `site-explorer/` | Discovers BMCs and identifies managed hosts. It runs inside `nico-api`. |
| `preingestion-manager/` | Work on endpoints before ingestion. It runs inside `nico-api`. |
| `bmc-explorer/` | Explores BMCs of different vendors. |
| `hw-identification/` | Hardware identification. |

### BMC and Redfish

| Directory | Role |
| --- | --- |
| `redfish/` | Redfish client code. |
| `bmc-backend/` | Routes migrated BMC operations to `libredfish` or to the driver system. |
| `bmc-drivers/`, `bmc-runtime/`, `bmc-platform/`, `bmc-vendor/` | Compiled per-vendor BMC drivers, their selection, and platform contracts. |
| `bmc-driver-validator/` | Validates compiled drivers against a real BMC. |
| `bmc-proxy/` | Authenticated HTTP proxy to BMCs that does not share credentials. |
| `ipmi/` | IPMI support. |

### Firmware, NICs, and DPUs

| Directory | Role |
| --- | --- |
| `firmware/` | Firmware configuration and artifact handling. |
| `libmlx/`, `libmlx-model/` | Mellanox NIC configuration, firmware, and device management. |
| `component-manager/` | Backends for rack components. |
| `dpf/` | DPU provisioning with the DOCA Platform Framework (DPF). It needs a Kubernetes cluster. |
| `dpa/`, `dpa-manager/` | DPA management. |

### Agents on managed hardware

| Directory | Role |
| --- | --- |
| `scout/` | `nico-scout`, which runs on hosts and DPUs for inventory, cleanup, and validation. |
| `agent/` | The DPU agent. |
| `dhcp-server/` | DHCP server that runs on the DPU. |
| `fmds/`, `dpu-fmds-shared/` | The metadata service (FMDS) that serves instance metadata. |
| `dpu-otel-agent/`, `dpu-remediation/` | DPU telemetry and remediation. |
| `host-support/` | Library for applications that run on managed hosts. |

### Network and boot services

| Directory | Role |
| --- | --- |
| `dhcp/`, `dhcpv6/`, `dhcp-common/` | Kea DHCP integration and shared DHCP code. |
| `dns/`, `dns-record/` | DNS for assets in the NICo database. |
| `pxe/` | iPXE and cloud-init web service. |
| `ipxe-renderer/` | Template-based iPXE script generation. |
| `network/` | Shared networking code. |
| `resource-pool/`, `resource-pool-api/` | Pools for resources such as VLAN IDs, VNIs, and loopback IPs. |

### Fabric isolation

| Directory | Role |
| --- | --- |
| `ib-fabric/` | InfiniBand fabric. |
| `nvlink-manager/` | NVLink partition management. |
| `nvue-client/` | Client for NVUE switch configuration. |
| `libnmxc/`, `libnmxm/` | NVLink management clients. |

### Security and trust

| Directory | Role |
| --- | --- |
| `secrets/` | Secret storage, including Vault. |
| `authn/`, `tls/`, `certs/` | Client authentication, SPIFFE identities, and TLS. |
| `cert-manager/` | Certificate issuance through cert-manager. |
| `credential-rotation/` | Per-device credential rotation. |
| `kmip/`, `kms-provider/` | Key management. |
| `measured-boot/`, `nras/` | Measured boot and attestation. |

### Health, telemetry, and logging

| Directory | Role |
| --- | --- |
| `health/`, `health-report/`, `health-metrics/` | The hardware health service, `nico-hardware-health`. |
| `instrument/`, `instrument-macros/` | The `Event` framework that emits metrics and logs. |
| `metrics-endpoint/`, `postgres-exporter/` | Prometheus endpoints and collectors. |
| `trace-propagation/`, `logfmt/` | Trace context and log formatting. |
| `site-health-probe/`, `site-health-probe-api/` | Synthetic probes against a site's APIs. |
| `ssh-console/`, `log-parser/` | SSH console logging and parsing of console logs into health alerts. |

### Rack-level services and validation

| Directory | Role |
| --- | --- |
| `rvs/` | Rack Validation Service, an external validation orchestrator. |
| `machine-validation/`, `machine-validation-adapters/`, `machine-validation-default-plugin/` | Machine validation. |
| `dsx-exchange-consumer/` | Consumes BMS leak events from MQTT and updates rack health overrides. |
| `mqttea/`, `mqtt-common/` | MQTT client library and shared code. |
| `nico-pre/` | Pre-flight checks that an infrastructure provider runs at each stage of a deployment. |

### Test and mock infrastructure

| Directory | Role |
| --- | --- |
| `machine-a-tron/` | Simulated hosts for local testing. It does not run on macOS. |
| `bmc-mock/`, `rms-mock/`, `ufm-mock/`, `nmxc-mock/` | Simulated BMC, RMS, UFM, and NMX endpoints. |
| `mat-protocol-gateway/` | Single UFM and RMS endpoint in front of a multi-pod `machine-a-tron` deployment. |
| `scale-test/` | Scale test runner. |
| `api-core-integration-tests/`, `api-integration-tests/` | Integration tests. |
| `test-support/`, `test-harness/`, `sqlx-testing/` | Shared test helpers. |

Smaller crates such as `utils/`, `uuid/`, `macros/`, `http-connector/`, and `version/`
hold shared helpers.

## REST (`rest-api/`)

The REST layer is defined by `rest-api/openapi/spec.yaml`. See the
[REST API README](https://github.com/dsx-ai-factory/infra-controller/blob/main/rest-api/README.md)
for details.

| Directory | Role |
| --- | --- |
| `api/` | REST API server. |
| `workflow/`, `site-workflow/` | Temporal workflows. |
| `site-agent/` | Connects a site's Core to REST. |
| `site-manager/` | Site registration. |
| `db/`, `ipam/` | REST database and IP address management. |
| `auth/`, `cert-manager/` | Authentication and certificates. |
| `flow/` | NICo Flow, the rack-level task and automation service. |
| `nvswitch-manager/`, `powershelf-manager/` | Rack component managers. |
| `cli/`, `sdk/`, `mcp/` | Command-line client, generated SDK, and MCP server. |
| `proto/` | Protobuf definitions for talking to Core. |

## Deployment, development, and documentation

| Directory | Role |
| --- | --- |
| `helm/` | Helm charts for Core and REST. |
| `helm-prereqs/` | `setup.sh`, which installs a full site. |
| `bluefield/` | DPU container images, charts, and exporters. |
| `pxe/` | Boot artifacts such as the Scout and imager images, and iPXE templates. |
| `dev/` | Local development: DevSpace, `mac-local-dev`, certificates, and `machine-a-tron` deployment. |
| `tests/` | End-to-end tests such as `machine-lifecycle`. |
| `designs/` | Design documents. |
| `contrib/` | Ansible and tools. |
| `docs/`, `book/`, `fern/` | Documentation sources and the docs site configuration. |
