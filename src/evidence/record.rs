//! Canonical wire schema. Field numbers are permanent. Link source, revision,
//! project, commit and verification time come from the enclosing finding.
use prost::Message;
use serde::Serialize;
use uuid::Uuid;

#[derive(Clone, PartialEq, Message, Serialize)]
pub struct Finding {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub ata: String,
    #[prost(uint64, tag = "3")]
    pub revision: u64,
    #[prost(string, tag = "4")]
    pub project: String,
    #[prost(string, tag = "5")]
    pub repo: String,
    #[prost(string, tag = "6")]
    pub commit: String,
    #[prost(uint64, tag = "7")]
    pub created_unix: u64,
    #[prost(uint64, tag = "8")]
    pub verified_unix: u64,
    #[prost(string, tag = "9")]
    pub status: String,
    #[prost(message, required, tag = "10")]
    pub diagnostic: Diagnostic,
    #[prost(message, required, tag = "11")]
    pub links: Links,
    #[prost(uint64, optional, tag = "12")]
    pub supersedes: Option<u64>,
}

#[derive(Clone, PartialEq, Message, Serialize)]
pub struct Diagnostic {
    #[prost(string, tag = "1")]
    pub rule: String,
    #[prost(string, tag = "2")]
    pub tool_version: String,
    #[prost(string, tag = "3")]
    pub producer: String,
}

#[derive(Clone, PartialEq, Message, Serialize)]
pub struct Links {
    #[prost(message, required, tag = "1")]
    pub references: Anchor,
    #[prost(message, required, tag = "2")]
    pub belongs_to: Anchor,
    #[prost(message, required, tag = "3")]
    pub tested_by: Anchor,
}

#[derive(Clone, PartialEq, Message, Serialize)]
pub struct Anchor {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub location: String,
    #[prost(string, tag = "3")]
    pub basis: String,
}

impl Anchor {
    pub fn new(location: &str, basis: &str) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            location: location.into(),
            basis: basis.into(),
        }
    }
}
