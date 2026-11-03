//! User-configured programs that print a slide JSON document to stdout.
//!
//! Deck does not open network connections. A program named in `DECK_SERVICES`
//! can talk to a calendar or another service and hand the result back.

use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use crate::assets::AssetStore;
use crate::editor::Editor;
use crate::error::{Error, Result};
use crate::integrate::cards::{self, Card};
use crate::integrate::{Service, ServiceInfo};
use crate::model::schedule::Schedule;

const MAX_STDOUT: usize = 1_000_000;

pub struct ExternalService {
    id: String,
    name: String,
    extensions: Vec<String>,
    program: String,
    args: Vec<String>,
}

pub fn load() -> Vec<ExternalService> {
    let Some(path) = std::env::var_os("DECK_SERVICES") else {
        return Vec::new();
    };
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("deck: services file: {error}");
            return Vec::new();
        }
    };
    match parse(&text) {
        Ok(services) => services,
        Err(error) => {
            eprintln!("deck: {error}");
            Vec::new()
        }
    }
}

fn parse(text: &str) -> Result<Vec<ExternalService>> {
    let specs: Vec<Spec> = serde_json::from_str(text)?;
    let mut services = Vec::new();
    for spec in specs {
        if spec.id.is_empty() || spec.program.is_empty() || spec.extensions.is_empty() {
            return Err(Error::Format(
                "each service needs an id, program, and extensions".into(),
            ));
        }
        services.push(ExternalService {
            id: spec.id,
            name: if spec.name.is_empty() {
                "External service".to_owned()
            } else {
                spec.name
            },
            extensions: spec.extensions,
            program: spec.program,
            args: spec.args,
        });
    }
    Ok(services)
}

impl Service for ExternalService {
    fn info(&self) -> ServiceInfo {
        ServiceInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            extensions: self.extensions.clone(),
        }
    }

    fn import(&self, path: &Path) -> Result<Editor> {
        let output = Command::new(&self.program)
            .args(&self.args)
            .arg(path)
            .output()
            .map_err(|error| Error::Format(format!("could not run {}: {error}", self.program)))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(Error::Format(format!(
                "{} failed: {}",
                self.name,
                stderr.trim()
            )));
        }
        if output.stdout.len() > MAX_STDOUT {
            return Err(Error::Format("service output is too large".into()));
        }
        let payload: Payload = serde_json::from_slice(&output.stdout)?;
        let cards = payload
            .slides
            .into_iter()
            .map(|slide| {
                let PayloadSlide {
                    title,
                    body,
                    start,
                    end,
                    location,
                } = slide;
                Card {
                    title,
                    body: body.unwrap_or_default(),
                    event: start.map(|start| Schedule {
                        start,
                        end: end.unwrap_or_default(),
                        location: location.unwrap_or_default(),
                    }),
                }
            })
            .collect();
        let title = if payload.title.is_empty() {
            self.name.clone()
        } else {
            payload.title
        };
        Ok(Editor::from_loaded(
            cards::from_cards(&title, cards),
            AssetStore::default(),
            None,
        ))
    }
}

#[derive(Deserialize)]
struct Spec {
    id: String,
    #[serde(default)]
    name: String,
    extensions: Vec<String>,
    program: String,
    #[serde(default)]
    args: Vec<String>,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(default)]
    title: String,
    #[serde(default)]
    slides: Vec<PayloadSlide>,
}

#[derive(Deserialize)]
struct PayloadSlide {
    title: String,
    body: Option<String>,
    start: Option<String>,
    end: Option<String>,
    location: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_service_without_a_program() {
        let parsed = parse(r#"[{"id":"notes","extensions":["txt"]}]"#);
        assert!(parsed.is_err());
    }
}
