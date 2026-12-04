//! PacketFlow filter-engine: structured, serde-based packet filters.
//!
//! A [`Filter`] is plain serde data evaluated against a
//! [`packet_core::PacketSummary`] and a capture timestamp in nanoseconds
//! (the `pcapng::Packet::timestamp_ns` clock). No TShark display-filter
//! syntax lives here.
//!
//! Evaluation returns [`FilterOutcome`]: `Match`, `NoMatch`, or
//! `Unknown(reason)`. A predicate that cannot be decided from the summary
//! is `Unknown`, never silently decided: a port predicate on a packet
//! with no ports (fragment, truncated header, non-TCP/UDP protocol) is
//! [`UnknownReason::MissingPort`]; a domain predicate with no DNS evidence
//! is [`UnknownReason::DomainUnavailable`], and with evidence consulted
//! but no attribution, [`UnknownReason::DomainUnknown`]. Domains are never
//! inferred from a port, and no TLS identity is ever guessed.
//!
//! Sub-filters combine with AND; any `NoMatch` wins over `Unknown`. An
//! empty filter matches everything. Filtered exports must include only
//! definite matches: use [`Filter::is_definite_match`], true only for
//! `Ok(FilterOutcome::Match)`.
//!
//! [`Filter::validate`] runs first inside [`Filter::evaluate`], so an
//! invalid filter fails closed with [`FilterError`]. Deserialization
//! alone does not validate: call `validate()` after `serde_json::from_str`.
//! Reversed port/time ranges, out-of-range CIDR prefixes, malformed
//! IPs/domains, and an empty protocol list are errors. One documented
//! normalization: a CIDR with host bits set (`10.0.0.1/8`) is masked to
//! its network (`10.0.0.0/8`).

use packet_core::{PacketSummary, TransportProtocol};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;
use thiserror::Error;

/// Error returned when a filter is invalid.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FilterError {
    #[error("invalid CIDR {0:?}")]
    InvalidCidr(String),
    #[error("invalid port range {start}-{end}: start must not exceed end")]
    InvalidPortRange { start: u16, end: u16 },
    #[error("invalid time range {start_ns}-{end_ns}: start must not exceed end")]
    InvalidTimeRange { start_ns: u64, end_ns: u64 },
    #[error("invalid domain {0:?}")]
    InvalidDomain(String),
    #[error("protocol filter must list at least one protocol")]
    EmptyProtocolList,
}

/// Result of evaluating one filter against one packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterOutcome {
    Match,
    NoMatch,
    Unknown(UnknownReason),
}

impl FilterOutcome {
    /// `true` only for a definite match. Use this for filtered exports.
    pub fn is_match(self) -> bool {
        matches!(self, FilterOutcome::Match)
    }
}

/// Why an evaluation is [`FilterOutcome::Unknown`] instead of a decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnknownReason {
    /// Port predicate undecidable: the summary carries no ports
    /// (fragment, truncated header, non-TCP/UDP protocol).
    MissingPort,
    /// Domain predicate undecidable: no DNS evidence was supplied.
    DomainUnavailable,
    /// Domain predicate undecidable: evidence consulted, but no domain
    /// is attributed to this packet.
    DomainUnknown,
}

/// Which endpoint of a packet a predicate applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum EndpointScope {
    Source,
    Destination,
    #[default]
    Either,
}

fn max_prefix(address: IpAddr) -> u8 {
    match address {
        IpAddr::V4(_) => 32,
        IpAddr::V6(_) => 128,
    }
}

fn mask_v4(address: Ipv4Addr, prefix: u8) -> Ipv4Addr {
    if prefix == 0 {
        return Ipv4Addr::new(0, 0, 0, 0);
    }
    Ipv4Addr::from(u32::from(address) & (u32::MAX << (32 - prefix)))
}

fn mask_v6(address: Ipv6Addr, prefix: u8) -> Ipv6Addr {
    if prefix == 0 {
        return Ipv6Addr::UNSPECIFIED;
    }
    Ipv6Addr::from(u128::from(address) & (u128::MAX << (128 - prefix)))
}

/// An IP network in CIDR form, e.g. `10.0.0.0/8` or `2001:db8::/32`.
/// Serializes as one string (`"10.0.0.0/8"`); a bare IP parses as a host
/// network (`/32` IPv4, `/128` IPv6). The stored address is always the
/// masked network address. A network never contains the other family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IpNetwork {
    address: IpAddr,
    prefix: u8,
}

impl IpNetwork {
    /// Build a network, masking host bits. Rejects a prefix above the
    /// family maximum (32 IPv4, 128 IPv6).
    pub fn new(address: IpAddr, prefix: u8) -> Result<Self, FilterError> {
        let max = max_prefix(address);
        if prefix > max {
            return Err(FilterError::InvalidCidr(format!(
                "{address}/{prefix}: prefix exceeds {max} for this address family"
            )));
        }
        let address = match address {
            IpAddr::V4(v4) => IpAddr::V4(mask_v4(v4, prefix)),
            IpAddr::V6(v6) => IpAddr::V6(mask_v6(v6, prefix)),
        };
        Ok(IpNetwork { address, prefix })
    }

    /// Parse `"address/prefix"` or a bare IP address.
    pub fn parse(input: &str) -> Result<Self, FilterError> {
        let input = input.trim();
        if input.is_empty() {
            return Err(FilterError::InvalidCidr(input.to_string()));
        }
        match input.split_once('/') {
            None => {
                let address: IpAddr = input
                    .parse()
                    .map_err(|_| FilterError::InvalidCidr(input.to_string()))?;
                Self::new(address, max_prefix(address))
            }
            Some((address_text, prefix_text)) => {
                if address_text.is_empty() || prefix_text.is_empty() || prefix_text.contains('/') {
                    return Err(FilterError::InvalidCidr(input.to_string()));
                }
                let address: IpAddr = address_text
                    .parse()
                    .map_err(|_| FilterError::InvalidCidr(input.to_string()))?;
                let prefix: u8 = prefix_text
                    .parse()
                    .map_err(|_| FilterError::InvalidCidr(input.to_string()))?;
                Self::new(address, prefix)
            }
        }
    }

    /// The masked network address.
    pub fn address(self) -> IpAddr {
        self.address
    }

    /// The prefix length.
    pub fn prefix(self) -> u8 {
        self.prefix
    }

    /// `true` when `address` lies in this network (same family only).
    pub fn contains(self, address: IpAddr) -> bool {
        match (self.address, address) {
            (IpAddr::V4(network), IpAddr::V4(candidate)) => {
                mask_v4(network, self.prefix) == mask_v4(candidate, self.prefix)
            }
            (IpAddr::V6(network), IpAddr::V6(candidate)) => {
                mask_v6(network, self.prefix) == mask_v6(candidate, self.prefix)
            }
            _ => false,
        }
    }
}

impl fmt::Display for IpNetwork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.address, self.prefix)
    }
}

impl FromStr for IpNetwork {
    type Err = FilterError;
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Self::parse(input)
    }
}

impl Serialize for IpNetwork {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for IpNetwork {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

/// An inclusive port range, e.g. `443-443` for a single port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PortRange {
    pub start: u16,
    pub end: u16,
}

impl PortRange {
    /// Build a range; rejects `start > end`.
    pub fn new(start: u16, end: u16) -> Result<Self, FilterError> {
        if start > end {
            return Err(FilterError::InvalidPortRange { start, end });
        }
        Ok(PortRange { start, end })
    }

    /// A range covering exactly one port.
    pub fn single(port: u16) -> Self {
        PortRange {
            start: port,
            end: port,
        }
    }

    /// `true` when `port` lies in the range, endpoints included.
    pub fn contains(self, port: u16) -> bool {
        (self.start..=self.end).contains(&port)
    }

    /// Validate the range; rejects `start > end`.
    pub fn validate(self) -> Result<(), FilterError> {
        Self::new(self.start, self.end).map(|_| ())
    }
}

/// Address and port predicates for one endpoint of a packet. Both fields
/// are optional; absent fields impose no constraint. A port predicate
/// against a packet with no port for this endpoint yields
/// `Unknown(MissingPort)` instead of a match or a non-match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EndpointFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<IpNetwork>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ports: Option<PortRange>,
}

impl EndpointFilter {
    fn validate(&self) -> Result<(), FilterError> {
        if let Some(ports) = self.ports {
            ports.validate()?;
        }
        Ok(())
    }
}

/// Address predicates, split by endpoint. `source`, `destination`, and
/// `either` combine with AND when more than one is set. `either` matches
/// when the same endpoint predicate holds for the source *or* the
/// destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AddressFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<EndpointFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<EndpointFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub either: Option<EndpointFilter>,
}

impl AddressFilter {
    fn validate(&self) -> Result<(), FilterError> {
        for endpoint in [&self.source, &self.destination, &self.either]
            .into_iter()
            .flatten()
        {
            endpoint.validate()?;
        }
        Ok(())
    }
}

/// Protocol predicate: the packet protocol must be one of the listed
/// protocols. The list must be non-empty; omit the filter to match any
/// protocol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolFilter {
    pub protocols: Vec<TransportProtocol>,
}

/// Inclusive capture-time window in nanoseconds. Both bounds are
/// inclusive: a packet stamped exactly at `start_ns` or `end_ns` matches.
/// Either bound may be omitted for an open-ended window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TimeFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_ns: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_ns: Option<u64>,
}

impl TimeFilter {
    fn validate(&self) -> Result<(), FilterError> {
        if let (Some(start_ns), Some(end_ns)) = (self.start_ns, self.end_ns) {
            if start_ns > end_ns {
                return Err(FilterError::InvalidTimeRange { start_ns, end_ns });
            }
        }
        Ok(())
    }
}

fn validate_domain(domain: &str) -> Result<(), FilterError> {
    if domain.is_empty() || domain.len() > 253 || domain.starts_with('.') || domain.ends_with('.') {
        return Err(FilterError::InvalidDomain(domain.to_string()));
    }
    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') {
            return Err(FilterError::InvalidDomain(domain.to_string()));
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(FilterError::InvalidDomain(domain.to_string()));
        }
    }
    Ok(())
}

/// Case-insensitive domain match: exact, or a subdomain (dot boundary).
/// A trailing dot on the candidate is tolerated.
fn domain_matches(filter_domain: &str, candidate: &str) -> bool {
    let candidate = candidate.strip_suffix('.').unwrap_or(candidate);
    let wanted = filter_domain.to_ascii_lowercase();
    let candidate = candidate.to_ascii_lowercase();
    candidate == wanted || candidate.ends_with(&format!(".{wanted}"))
}

/// Domain predicate. Matching needs DNS evidence (see [`PacketEvidence`]);
/// without it evaluation is `Unknown`, never a guess from the port or the
/// address. The domain matches the named host and its subdomains,
/// case-insensitively.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainFilter {
    pub domain: String,
    #[serde(default)]
    pub endpoint: EndpointScope,
}

impl DomainFilter {
    fn validate(&self) -> Result<(), FilterError> {
        validate_domain(&self.domain)
    }
}

/// What DNS attribution is known about one endpoint of a packet.
/// `Unavailable` means no DNS evidence was supplied for this evaluation;
/// `Unknown` means evidence was consulted but attributes no domain to
/// this packet; `Known` lists the domains attributed to the endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DomainAttribution {
    /// No DNS evidence supplied.
    #[default]
    Unavailable,
    /// Evidence consulted; no domain attributed to this packet.
    Unknown,
    /// Domains attributed to this endpoint by DNS evidence.
    Known(Vec<String>),
}

/// Caller-supplied DNS evidence for one packet, used only by domain
/// predicates. Build it from the dissector / DNS query store; this crate
/// performs no lookup of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PacketEvidence {
    #[serde(default)]
    pub source_domains: DomainAttribution,
    #[serde(default)]
    pub destination_domains: DomainAttribution,
}

impl PacketEvidence {
    /// No DNS evidence for either endpoint: domain predicates evaluate
    /// to `Unknown(DomainUnavailable)`.
    pub fn unavailable() -> Self {
        Self::default()
    }

    /// Evidence was consulted for both endpoints but attributes no domain
    /// to this packet: domain predicates evaluate to
    /// `Unknown(DomainUnknown)`.
    pub fn unknown() -> Self {
        Self {
            source_domains: DomainAttribution::Unknown,
            destination_domains: DomainAttribution::Unknown,
        }
    }
}

/// A structured packet filter: optional protocol, address, time, and
/// domain sub-filters combined with AND. An empty filter matches
/// everything. All sub-filters are serde data; see the crate docs for the
/// match/unknown semantics and the fail-closed export rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Filter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<ProtocolFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<AddressFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<TimeFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<DomainFilter>,
}

fn combine_and(outcomes: &[FilterOutcome]) -> FilterOutcome {
    let mut unknown: Option<FilterOutcome> = None;
    for outcome in outcomes {
        match outcome {
            FilterOutcome::NoMatch => return FilterOutcome::NoMatch,
            FilterOutcome::Unknown(_) => {
                if unknown.is_none() {
                    unknown = Some(*outcome);
                }
            }
            FilterOutcome::Match => {}
        }
    }
    unknown.unwrap_or(FilterOutcome::Match)
}

fn combine_or(outcomes: &[FilterOutcome]) -> FilterOutcome {
    let mut unknown: Option<FilterOutcome> = None;
    for outcome in outcomes {
        match outcome {
            FilterOutcome::Match => return FilterOutcome::Match,
            FilterOutcome::Unknown(_) => {
                if unknown.is_none() {
                    unknown = Some(*outcome);
                }
            }
            FilterOutcome::NoMatch => {}
        }
    }
    unknown.unwrap_or(FilterOutcome::NoMatch)
}

fn eval_endpoint(filter: &EndpointFilter, address: IpAddr, port: Option<u16>) -> FilterOutcome {
    if let Some(network) = filter.network {
        if !network.contains(address) {
            return FilterOutcome::NoMatch;
        }
    }
    if let Some(range) = filter.ports {
        match port {
            Some(port) if range.contains(port) => {}
            Some(_) => return FilterOutcome::NoMatch,
            None => return FilterOutcome::Unknown(UnknownReason::MissingPort),
        }
    }
    FilterOutcome::Match
}

fn eval_address(filter: &AddressFilter, summary: &PacketSummary) -> FilterOutcome {
    let mut outcomes = Vec::new();
    if let Some(endpoint) = &filter.source {
        outcomes.push(eval_endpoint(endpoint, summary.source, summary.source_port));
    }
    if let Some(endpoint) = &filter.destination {
        outcomes.push(eval_endpoint(
            endpoint,
            summary.destination,
            summary.destination_port,
        ));
    }
    if let Some(endpoint) = &filter.either {
        let source = eval_endpoint(endpoint, summary.source, summary.source_port);
        let destination = eval_endpoint(endpoint, summary.destination, summary.destination_port);
        outcomes.push(combine_or(&[source, destination]));
    }
    combine_and(&outcomes)
}

fn eval_time(filter: &TimeFilter, timestamp_ns: u64) -> FilterOutcome {
    if let Some(start_ns) = filter.start_ns {
        if timestamp_ns < start_ns {
            return FilterOutcome::NoMatch;
        }
    }
    if let Some(end_ns) = filter.end_ns {
        if timestamp_ns > end_ns {
            return FilterOutcome::NoMatch;
        }
    }
    FilterOutcome::Match
}

fn eval_domain(filter: &DomainFilter, evidence: &PacketEvidence) -> FilterOutcome {
    let mut attributions: Vec<&DomainAttribution> = Vec::new();
    match filter.endpoint {
        EndpointScope::Source => attributions.push(&evidence.source_domains),
        EndpointScope::Destination => attributions.push(&evidence.destination_domains),
        EndpointScope::Either => {
            attributions.push(&evidence.source_domains);
            attributions.push(&evidence.destination_domains);
        }
    }
    let mut saw_unavailable = false;
    let mut saw_unknown = false;
    for attribution in attributions {
        match attribution {
            DomainAttribution::Known(domains) => {
                if domains
                    .iter()
                    .any(|domain| domain_matches(&filter.domain, domain))
                {
                    return FilterOutcome::Match;
                }
            }
            DomainAttribution::Unavailable => saw_unavailable = true,
            DomainAttribution::Unknown => saw_unknown = true,
        }
    }
    if saw_unavailable {
        return FilterOutcome::Unknown(UnknownReason::DomainUnavailable);
    }
    if saw_unknown {
        return FilterOutcome::Unknown(UnknownReason::DomainUnknown);
    }
    FilterOutcome::NoMatch
}

impl Filter {
    /// Validate every sub-filter. Fails closed: any invalid range, prefix,
    /// domain, or empty protocol list is an error.
    pub fn validate(&self) -> Result<(), FilterError> {
        if let Some(protocol) = &self.protocol {
            if protocol.protocols.is_empty() {
                return Err(FilterError::EmptyProtocolList);
            }
        }
        if let Some(address) = &self.address {
            address.validate()?;
        }
        if let Some(time) = &self.time {
            time.validate()?;
        }
        if let Some(domain) = &self.domain {
            domain.validate()?;
        }
        Ok(())
    }

    /// Evaluate against a summary and timestamp, with no DNS evidence.
    /// Any domain sub-filter therefore yields `Unknown(DomainUnavailable)`.
    /// Validates first; an invalid filter returns `Err`.
    pub fn evaluate(
        &self,
        summary: &PacketSummary,
        timestamp_ns: u64,
    ) -> Result<FilterOutcome, FilterError> {
        self.evaluate_with_evidence(summary, timestamp_ns, &PacketEvidence::unavailable())
    }

    /// Evaluate against a summary, timestamp, and caller-supplied DNS
    /// evidence. Validates first; an invalid filter returns `Err`.
    pub fn evaluate_with_evidence(
        &self,
        summary: &PacketSummary,
        timestamp_ns: u64,
        evidence: &PacketEvidence,
    ) -> Result<FilterOutcome, FilterError> {
        self.validate()?;
        let mut outcomes = Vec::new();
        if let Some(protocol) = &self.protocol {
            outcomes.push(if protocol.protocols.contains(&summary.protocol) {
                FilterOutcome::Match
            } else {
                FilterOutcome::NoMatch
            });
        }
        if let Some(address) = &self.address {
            outcomes.push(eval_address(address, summary));
        }
        if let Some(time) = &self.time {
            outcomes.push(eval_time(time, timestamp_ns));
        }
        if let Some(domain) = &self.domain {
            outcomes.push(eval_domain(domain, evidence));
        }
        Ok(combine_and(&outcomes))
    }

    /// `true` only for a definite match with no DNS evidence. `Unknown`
    /// and validation errors are `false`: use this for filtered exports
    /// so unknowns are never accidentally included.
    pub fn is_definite_match(&self, summary: &PacketSummary, timestamp_ns: u64) -> bool {
        matches!(
            self.evaluate(summary, timestamp_ns),
            Ok(FilterOutcome::Match)
        )
    }

    /// `true` only for a definite match given DNS evidence. `Unknown` and
    /// validation errors are `false`.
    pub fn is_definite_match_with_evidence(
        &self,
        summary: &PacketSummary,
        timestamp_ns: u64,
        evidence: &PacketEvidence,
    ) -> bool {
        matches!(
            self.evaluate_with_evidence(summary, timestamp_ns, evidence),
            Ok(FilterOutcome::Match)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    fn summary(
        source: &str,
        destination: &str,
        protocol: TransportProtocol,
        source_port: Option<u16>,
        destination_port: Option<u16>,
        fragmented: bool,
    ) -> PacketSummary {
        PacketSummary {
            ip_version: if source.contains(':') { 6 } else { 4 },
            source: source.parse::<IpAddr>().unwrap(),
            destination: destination.parse::<IpAddr>().unwrap(),
            protocol,
            source_port,
            destination_port,
            fragmented,
        }
    }

    fn tcp() -> PacketSummary {
        summary(
            "10.0.0.1",
            "93.184.216.34",
            TransportProtocol::Tcp,
            Some(50000),
            Some(443),
            false,
        )
    }

    fn port_filter(port: u16, scope: EndpointScope) -> Filter {
        let endpoint = EndpointFilter {
            network: None,
            ports: Some(PortRange::single(port)),
        };
        let address = match scope {
            EndpointScope::Source => AddressFilter {
                source: Some(endpoint),
                ..Default::default()
            },
            EndpointScope::Destination => AddressFilter {
                destination: Some(endpoint),
                ..Default::default()
            },
            EndpointScope::Either => AddressFilter {
                either: Some(endpoint),
                ..Default::default()
            },
        };
        Filter {
            address: Some(address),
            ..Default::default()
        }
    }

    #[test]
    fn protocol_matches_listed_and_rejects_other() {
        let filter = Filter {
            protocol: Some(ProtocolFilter {
                protocols: vec![TransportProtocol::Tcp, TransportProtocol::Udp],
            }),
            ..Default::default()
        };
        assert_eq!(filter.evaluate(&tcp(), 0).unwrap(), FilterOutcome::Match);
        let icmp = summary(
            "10.0.0.1",
            "10.0.0.2",
            TransportProtocol::Icmp,
            None,
            None,
            false,
        );
        assert_eq!(filter.evaluate(&icmp, 0).unwrap(), FilterOutcome::NoMatch);
        let other = Filter {
            protocol: Some(ProtocolFilter {
                protocols: vec![TransportProtocol::Other(47)],
            }),
            ..Default::default()
        };
        let gre = summary(
            "10.0.0.1",
            "10.0.0.2",
            TransportProtocol::Other(47),
            None,
            None,
            false,
        );
        assert_eq!(other.evaluate(&gre, 0).unwrap(), FilterOutcome::Match);
        let other48 = summary(
            "10.0.0.1",
            "10.0.0.2",
            TransportProtocol::Other(48),
            None,
            None,
            false,
        );
        assert_eq!(other.evaluate(&other48, 0).unwrap(), FilterOutcome::NoMatch);
        let empty = Filter {
            protocol: Some(ProtocolFilter { protocols: vec![] }),
            ..Default::default()
        };
        assert_eq!(empty.validate(), Err(FilterError::EmptyProtocolList));
        assert_eq!(
            empty.evaluate(&tcp(), 0),
            Err(FilterError::EmptyProtocolList)
        );
    }

    #[test]
    fn ipv4_cidr_boundaries() {
        let network = IpNetwork::parse("10.0.0.0/8").unwrap();
        assert!(network.contains("10.0.0.0".parse().unwrap()));
        assert!(network.contains("10.255.255.255".parse().unwrap()));
        assert!(!network.contains("11.0.0.0".parse().unwrap()));
        assert!(!network.contains("9.255.255.255".parse().unwrap()));
        let host = IpNetwork::parse("10.0.0.1/32").unwrap();
        assert!(host.contains("10.0.0.1".parse().unwrap()));
        assert!(!host.contains("10.0.0.2".parse().unwrap()));
        let any = IpNetwork::parse("0.0.0.0/0").unwrap();
        assert!(any.contains("192.168.1.1".parse().unwrap()));
        assert!(!any.contains("2001:db8::1".parse().unwrap()));
    }

    #[test]
    fn ipv6_cidr_boundaries() {
        let network = IpNetwork::parse("2001:db8::/32").unwrap();
        assert!(network.contains("2001:db8::1".parse().unwrap()));
        assert!(network.contains("2001:db8:ffff::ffff".parse().unwrap()));
        assert!(!network.contains("2001:db9::1".parse().unwrap()));
        let host = IpNetwork::parse("2001:db8::1/128").unwrap();
        assert!(host.contains("2001:db8::1".parse().unwrap()));
        assert!(!host.contains("2001:db8::2".parse().unwrap()));
        let any = IpNetwork::parse("::/0").unwrap();
        assert!(any.contains("fe80::1".parse().unwrap()));
        assert!(!any.contains("10.0.0.1".parse().unwrap()));
    }

    #[test]
    fn cidr_validation_rejects_invalid_ranges() {
        for bad in [
            "10.0.0.0/33",
            "2001:db8::/129",
            "not-an-ip/24",
            "10.0.0.0/",
            "/24",
            "10.0.0.0/8/1",
            "",
            "10.0.0.0/-1",
            "10.0.0.0/abc",
        ] {
            assert!(IpNetwork::parse(bad).is_err(), "{bad} must be rejected");
        }
        let masked = IpNetwork::parse("10.0.0.1/8").unwrap();
        assert_eq!(masked.address(), "10.0.0.0".parse::<IpAddr>().unwrap());
        assert_eq!(masked.to_string(), "10.0.0.0/8");
        assert_eq!(
            IpNetwork::parse("192.168.1.5").unwrap().to_string(),
            "192.168.1.5/32"
        );
        assert_eq!(
            IpNetwork::parse("2001:db8::1").unwrap().to_string(),
            "2001:db8::1/128"
        );
    }

    #[test]
    fn port_range_boundaries_and_validation() {
        let range = PortRange::new(0, 65535).unwrap();
        assert!(range.contains(0));
        assert!(range.contains(65535));
        assert_eq!(
            PortRange::new(443, 80),
            Err(FilterError::InvalidPortRange {
                start: 443,
                end: 80
            })
        );
        assert_eq!(
            port_filter(443, EndpointScope::Destination)
                .evaluate(&tcp(), 0)
                .unwrap(),
            FilterOutcome::Match
        );
        assert_eq!(
            port_filter(80, EndpointScope::Destination)
                .evaluate(&tcp(), 0)
                .unwrap(),
            FilterOutcome::NoMatch
        );
        assert_eq!(
            port_filter(50000, EndpointScope::Source)
                .evaluate(&tcp(), 0)
                .unwrap(),
            FilterOutcome::Match
        );
        assert_eq!(
            port_filter(443, EndpointScope::Source)
                .evaluate(&tcp(), 0)
                .unwrap(),
            FilterOutcome::NoMatch
        );
    }

    #[test]
    fn fragmented_and_portless_packets_are_unknown_for_ports_only() {
        let fragmented = summary(
            "10.0.0.1",
            "10.0.0.2",
            TransportProtocol::Tcp,
            None,
            None,
            true,
        );
        assert_eq!(
            port_filter(443, EndpointScope::Destination)
                .evaluate(&fragmented, 0)
                .unwrap(),
            FilterOutcome::Unknown(UnknownReason::MissingPort)
        );
        let network_only = Filter {
            address: Some(AddressFilter {
                source: Some(EndpointFilter {
                    network: Some(IpNetwork::parse("10.0.0.0/8").unwrap()),
                    ports: None,
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            network_only.evaluate(&fragmented, 0).unwrap(),
            FilterOutcome::Match
        );
        let icmp = summary(
            "10.0.0.1",
            "10.0.0.2",
            TransportProtocol::Icmp,
            None,
            None,
            false,
        );
        assert_eq!(
            port_filter(443, EndpointScope::Either)
                .evaluate(&icmp, 0)
                .unwrap(),
            FilterOutcome::Unknown(UnknownReason::MissingPort)
        );
    }

    #[test]
    fn either_matches_one_side_and_is_unknown_when_undecidable() {
        assert_eq!(
            port_filter(443, EndpointScope::Either)
                .evaluate(&tcp(), 0)
                .unwrap(),
            FilterOutcome::Match
        );
        assert_eq!(
            port_filter(80, EndpointScope::Either)
                .evaluate(&tcp(), 0)
                .unwrap(),
            FilterOutcome::NoMatch
        );
        let fragmented = summary(
            "10.0.0.1",
            "10.0.0.2",
            TransportProtocol::Tcp,
            None,
            Some(80),
            true,
        );
        assert_eq!(
            port_filter(443, EndpointScope::Either)
                .evaluate(&fragmented, 0)
                .unwrap(),
            FilterOutcome::Unknown(UnknownReason::MissingPort)
        );
    }

    #[test]
    fn time_window_is_inclusive_at_both_ends() {
        let filter = Filter {
            time: Some(TimeFilter {
                start_ns: Some(1_000),
                end_ns: Some(2_000),
            }),
            ..Default::default()
        };
        assert_eq!(
            filter.evaluate(&tcp(), 999).unwrap(),
            FilterOutcome::NoMatch
        );
        assert_eq!(
            filter.evaluate(&tcp(), 1_000).unwrap(),
            FilterOutcome::Match
        );
        assert_eq!(
            filter.evaluate(&tcp(), 2_000).unwrap(),
            FilterOutcome::Match
        );
        assert_eq!(
            filter.evaluate(&tcp(), 2_001).unwrap(),
            FilterOutcome::NoMatch
        );
        let open_start = Filter {
            time: Some(TimeFilter {
                start_ns: Some(1_000),
                end_ns: None,
            }),
            ..Default::default()
        };
        assert_eq!(
            open_start.evaluate(&tcp(), 0).unwrap(),
            FilterOutcome::NoMatch
        );
        assert_eq!(
            open_start.evaluate(&tcp(), 1_000).unwrap(),
            FilterOutcome::Match
        );
        let open_end = Filter {
            time: Some(TimeFilter {
                start_ns: None,
                end_ns: Some(2_000),
            }),
            ..Default::default()
        };
        assert_eq!(
            open_end.evaluate(&tcp(), 2_001).unwrap(),
            FilterOutcome::NoMatch
        );
        assert_eq!(
            open_end.evaluate(&tcp(), 2_000).unwrap(),
            FilterOutcome::Match
        );
        let reversed = Filter {
            time: Some(TimeFilter {
                start_ns: Some(2_000),
                end_ns: Some(1_000),
            }),
            ..Default::default()
        };
        assert_eq!(
            reversed.validate(),
            Err(FilterError::InvalidTimeRange {
                start_ns: 2_000,
                end_ns: 1_000
            })
        );
    }
}

#[cfg(test)]
mod schema_regressions {
    use super::*;
    fn summary() -> PacketSummary {
        PacketSummary {
            ip_version: 4,
            source: "192.0.2.1".parse().unwrap(),
            destination: "198.51.100.2".parse().unwrap(),
            protocol: TransportProtocol::Udp,
            source_port: Some(12345),
            destination_port: Some(53),
            fragmented: false,
        }
    }
    #[test]
    fn known_dns_evidence_obeys_label_boundary_and_unknown_is_excluded() {
        let filter = Filter {
            domain: Some(DomainFilter {
                domain: "example.test".into(),
                endpoint: EndpointScope::Destination,
            }),
            ..Filter::default()
        };
        let mut evidence = PacketEvidence::default();
        assert!(!filter.is_definite_match_with_evidence(&summary(), 100, &evidence));
        evidence.destination_domains = DomainAttribution::Known(vec!["badexample.test".into()]);
        assert_eq!(
            filter
                .evaluate_with_evidence(&summary(), 100, &evidence)
                .unwrap(),
            FilterOutcome::NoMatch
        );
        evidence.destination_domains = DomainAttribution::Known(vec!["API.Example.Test.".into()]);
        assert!(filter.is_definite_match_with_evidence(&summary(), 100, &evidence));
    }
    #[test]
    fn invalid_deserialized_ranges_fail_closed() {
        let filter: Filter =
            serde_json::from_str(r#"{"address":{"destination":{"ports":{"start":100,"end":1}}}}"#)
                .unwrap();
        assert!(filter.evaluate(&summary(), 100).is_err());
        assert!(!filter.is_definite_match(&summary(), 100));
        assert!(serde_json::from_str::<IpNetwork>(r#""2001:db8::/129""#).is_err());
    }
}
