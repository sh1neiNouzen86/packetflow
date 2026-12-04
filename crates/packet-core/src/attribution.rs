//! Attribution: how a packet summary is labelled, and how sure we are.
//!
//! Levels, in increasing strength:
//! - `UserLabeled`: a human labelled this flow / address / host.
//! - `Inferred`: a machine inference from evidence other than a port number.
//! - `Verified`: checked against independent app-level ground truth
//!   (for example the OS / NE provider app identifier for the flow),
//!   with the method recorded in the evidence source. A user-confirmed
//!   label is only `UserLabeled`; a DNS answer or endpoint correlation
//!   observed in the same capture is only `Inferred`. Neither is
//!   verified originating-app identity.
//!
//! Port numbers alone are never attribution evidence here. Do not guess
//! TLS, QUIC, or an application identity from a port, and do not treat a
//! well-known port as proof of what is running. An `Inferred` attribution
//! must cite its non-port evidence in `AttributionEvidence::description`.

use serde::{Deserialize, Serialize};

/// Strength of an attribution claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum AttributionLevel {
    UserLabeled,
    Inferred,
    Verified,
}

impl AttributionLevel {
    pub fn is_verified(self) -> bool {
        matches!(self, AttributionLevel::Verified)
    }
}

/// One supporting piece of evidence for an attribution claim.
///
/// `description` must say what was observed; `source` names where it
/// came from (for example a capture file, a DNS answer, or a user label).
/// A description that only names a port number is not sufficient evidence.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AttributionEvidence {
    pub level: AttributionLevel,
    pub description: String,
    pub source: Option<String>,
}

impl AttributionEvidence {
    pub fn new(level: AttributionLevel, description: impl Into<String>) -> Self {
        Self {
            level,
            description: description.into(),
            source: None,
        }
    }
    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }
    /// Evidence supplied directly by the user, e.g. a label they typed.
    pub fn user_label(description: impl Into<String>) -> Self {
        Self::new(AttributionLevel::UserLabeled, description)
    }
}

/// An attribution claim about a packet / flow, with its evidence.
///
/// The claim itself is `label` (for example a host name or a user-given
/// flow name). The claim is only as strong as its weakest evidence level
/// unless every piece of evidence is `Verified`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Attribution {
    pub level: AttributionLevel,
    pub label: Option<String>,
    pub evidence: Vec<AttributionEvidence>,
}

impl Attribution {
    pub fn user_labeled(label: impl Into<String>, evidence: AttributionEvidence) -> Self {
        Self {
            level: AttributionLevel::UserLabeled,
            label: Some(label.into()),
            evidence: vec![evidence],
        }
    }
    pub fn inferred(label: impl Into<String>, evidence: AttributionEvidence) -> Self {
        Self {
            level: AttributionLevel::Inferred,
            label: Some(label.into()),
            evidence: vec![evidence],
        }
    }
    /// Fallible Verified constructor: rejects blank evidence,
    /// non-verified evidence, a blank label, and verified evidence
    /// without a recorded source/method. Use `validate()` to check a
    /// claim built any other way (e.g. deserialized or hand-built).
    pub fn try_verified(
        label: impl Into<String>,
        evidence: AttributionEvidence,
    ) -> Result<Self, &'static str> {
        let a = Self {
            level: AttributionLevel::Verified,
            label: Some(label.into()),
            evidence: vec![evidence],
        };
        a.validate()?;
        Ok(a)
    }
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.evidence.is_empty() {
            return Err("attribution has no evidence");
        }
        if let Some(label) = &self.label {
            if label.trim().is_empty() {
                return Err("attribution label is blank");
            }
        }
        for e in &self.evidence {
            if e.description.trim().is_empty() {
                return Err("attribution evidence description is blank");
            }
            if self.level.is_verified() && !e.level.is_verified() {
                return Err("verified attribution requires verified evidence");
            }
            if self.level.is_verified() && e.source.as_deref().unwrap_or("").trim().is_empty() {
                return Err("verified attribution requires a recorded source/method");
            }
        }
        Ok(())
    }
    pub fn unlabeled(evidence: AttributionEvidence) -> Self {
        Self {
            level: evidence.level,
            label: None,
            evidence: vec![evidence],
        }
    }
    /// Adding evidence never changes `level`. Adding non-verified
    /// evidence to a verified claim makes `validate()` / `is_verified()`
    /// fail until that evidence is removed: a Verified claim must be
    /// supported only by Verified evidence.
    pub fn add_evidence(&mut self, evidence: AttributionEvidence) {
        self.evidence.push(evidence);
    }
    pub fn is_verified(&self) -> bool {
        self.level.is_verified() && self.validate().is_ok()
    }
}
