//! The Clippy profile of knowledge v1. Only source location is verified.
use super::clippy;
use prost::Message;
use prost_types::Timestamp;
use serde_json::{Value, json};
use undercar::{BUDGET, Result};
use uuid::Uuid;

mod wire {
    include!(concat!(env!("OUT_DIR"), "/undercar.knowledge.v1.rs"));
}
use wire::{
    AtaClassification, Diagnostic, Evidence, Git, KnowledgeRecord, Provenance, Scope, Verification,
    evidence::Source, knowledge_record::Payload, verification::Status,
};

pub struct Key<'a> {
    pub project: &'a str,
    pub repo: &'a str,
    pub commit: &'a str,
    pub at: &'a str,
}

pub fn classification(project: &str, component: &str) -> Result<AtaClassification> {
    let (system, subsystem, component) = match (project, component) {
        ("UN", "01-01-01") => (1, 1, 1), // Atomic notes
        ("UN", "02-02-01") => (2, 2, 1), // BM25
        _ => return Err("unregistered product or component".into()),
    };
    Ok(AtaClassification {
        product: project.into(),
        system,
        subsystem,
        component,
        information_code: 410,
        sequence: 0,
    })
}

impl AtaClassification {
    pub fn component_code(&self) -> String {
        format!(
            "{:02}-{:02}-{:02}",
            self.system, self.subsystem, self.component
        )
    }
    pub fn prefix(&self) -> String {
        format!(
            "{}-{}-{:03}",
            self.product,
            self.component_code(),
            self.information_code
        )
    }
}

pub fn valid_version(version: &str) -> bool {
    version.split('.').count() == 3
        && version
            .split('.')
            .all(|s| (1..=5).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()))
}

impl Key<'_> {
    fn reference(&self, location: &str, symbol: Option<String>) -> Result<Evidence> {
        let (path, line) = clippy::location(location)?;
        let line = Some(u32::try_from(line)?);
        Ok(Evidence {
            source: Some(Source::Git(Git {
                repository: self.repo.into(),
                commit: self.commit.into(),
                path: path.into(),
                symbol,
                start: line,
                end: line,
            })),
        })
    }
}

// One record per warning. The three navigation IDs identify its source,
// declared component and declared test, in that order. They confer no authority.
pub struct Entry {
    pub id: Uuid,
    pub ata: AtaClassification,
    pub revision: u64,
    pub anchors: [Uuid; 3],
    pub test: String,
    pub symbol: String,
    pub version: String,
    pub created: Timestamp,
    pub checked: Timestamp,
}

fn uuid(bytes: &[u8]) -> Result<Uuid> {
    let id = Uuid::from_slice(bytes)?;
    if id.get_version_num() != 7 || id.get_variant() != uuid::Variant::RFC4122 {
        return Err("expected UUIDv7".into());
    }
    Ok(id)
}

impl Entry {
    fn envelope(&self, key: &Key) -> Result<KnowledgeRecord> {
        Ok(KnowledgeRecord {
            id: self.id.as_bytes().to_vec(),
            ata: Some(self.ata.clone()),
            revision: self.revision,
            evidence: vec![
                key.reference(key.at, None)?,
                key.reference(&self.test, Some(self.symbol.clone()))?,
            ],
            provenance: Some(Provenance {
                producer: "clippy".into(),
                version: Some(self.version.clone()),
                model: None,
                created_at: Some(self.created),
            }),
            verification: Some(Verification {
                status: Status::Verified.into(),
                checked_at: Some(self.checked),
                reason: "primary span matches pinned Git line".into(),
                claim_scope: "diagnostic_source_location".into(),
            }),
            related_ids: self
                .anchors
                .iter()
                .map(|id| id.as_bytes().to_vec())
                .collect(),
            scope: Some(Scope {
                project: key.project.into(),
                repository: key.repo.into(),
            }),
            supersedes: (self.revision > 1).then(|| self.revision - 1),
            payload: Some(Payload::Diagnostic(Diagnostic {
                report: "Clippy reported an unwrap".into(),
                severity: "warning".into(),
                rule: Some(clippy::RULE.into()),
            })),
        })
    }

    pub fn encode(&self, key: &Key) -> Result<Vec<u8>> {
        Ok(self.envelope(key)?.encode_to_vec())
    }

    pub fn decode(key: &Key, revision: u64, bytes: &[u8]) -> Result<Self> {
        let r = KnowledgeRecord::decode(bytes)?;
        let ata = r.ata.clone().ok_or("missing classification")?;
        let mut expected = classification(key.project, &ata.component_code())?;
        expected.sequence = ata.sequence;
        let [source, component, test] = r.related_ids.as_slice() else {
            return Err("missing anchors".into());
        };
        let Some(Source::Git(location)) = r.evidence.get(1).and_then(|e| e.source.as_ref()) else {
            return Err("missing test evidence".into());
        };
        let provenance = r.provenance.as_ref().ok_or("missing provenance")?;
        let entry = Self {
            id: uuid(&r.id)?,
            ata,
            revision,
            anchors: [uuid(source)?, uuid(component)?, uuid(test)?],
            symbol: location.symbol.clone().ok_or("missing test symbol")?,
            test: format!(
                "{}:{}",
                location.path,
                location.start.ok_or("missing test line")?
            ),
            version: provenance.version.clone().ok_or("missing version")?,
            created: provenance.created_at.ok_or("missing creation time")?,
            checked: r
                .verification
                .as_ref()
                .and_then(|v| v.checked_at)
                .ok_or("missing verification")?,
        };
        // Reconstruct the supported profile from its validated fields and lookup key.

        if revision == 0
            || expected.sequence == 0
            || expected != entry.ata
            || !valid_version(&entry.version)
            || entry.envelope(key)? != r
        {
            return Err("inconsistent or unsupported v1 diagnostic".into());
        }
        let (path, line) = clippy::location(key.at)?;
        undercar::read_blob(key.commit, path, true)?
            .lines()
            .nth(line - 1)
            .ok_or("missing source")?;
        if clippy::test_anchor(key.commit, &entry.test)? != entry.symbol {
            return Err("mismatched test symbol".into());
        }
        Ok(entry)
    }

    pub fn package(&self, key: &Key) -> Result<String> {
        let [source, component, test] = self.anchors.map(|id| id.to_string());
        let value: Value = json!({
            "id":self.id.to_string(),"ata":format!("{}-{:03}",self.ata.prefix(),self.ata.sequence),
            "revision":self.revision,"supersedes":(self.revision>1).then(||self.revision-1),
            "project":key.project,"repo":key.repo,"commit":key.commit,
            "created_unix":self.created.seconds,"verified_unix":self.checked.seconds,"status":"source_line_verified",
            "diagnostic":{"rule":clippy::RULE,"tool_version":self.version,"producer":"clippy","severity":"warning"},
            "links":{
                "references":{"id":source,"location":key.at,"basis":"primary diagnostic span"},
                "belongs_to":{"id":component,"location":self.ata.component_code(),"basis":"declared"},
                "tested_by":{"id":test,"location":self.test,"basis":"declared, test location checked","symbol":self.symbol}
            },
            "uncertainty":"Caller supplied the report, version, component and test association. The warning alone establishes neither a defect nor test coverage."
        });
        let output = value.to_string();
        if output.len() >= BUDGET {
            return Err("context exceeds byte budget".into());
        }
        Ok(output)
    }
}
