//! iCalendar import and export. Deck does not talk to a calendar server.
//! An external program can do that and hand Deck an `.ics` file.

use std::path::Path;

use crate::assets::AssetStore;
use crate::editor::Editor;
use crate::error::Result;
use crate::integrate::cards::{self, Card};
use crate::integrate::{Service, ServiceInfo};
use crate::model::project::Project;
use crate::model::schedule::Schedule;

pub struct IcsService;

impl Service for IcsService {
    fn info(&self) -> ServiceInfo {
        ServiceInfo {
            id: "ics".to_owned(),
            name: "Calendar".to_owned(),
            extensions: vec!["ics".to_owned(), "ical".to_owned()],
        }
    }

    fn import(&self, path: &Path) -> Result<Editor> {
        let text = std::fs::read_to_string(path)?;
        let title = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Calendar");
        let project = project_from_ics(title, &text);
        Ok(Editor::from_loaded(project, AssetStore::default(), None))
    }
}

pub fn export_ics(project: &Project) -> String {
    let mut body = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Deck//EN\r\n");
    let stamp = utc_stamp();
    for (index, slide) in project.slides.iter().enumerate() {
        let summary = slide
            .elements
            .iter()
            .find_map(|element| element.text_content())
            .unwrap_or("Slide");
        let description = slide
            .elements
            .iter()
            .filter_map(|element| element.text_content())
            .skip(1)
            .collect::<Vec<_>>()
            .join("\n");
        let start = slide
            .event
            .as_ref()
            .map(|event| event.start.as_str())
            .filter(|start| !start.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| today_plus(index as i64));
        let start_line = if start.contains('T') {
            format!("DTSTART:{start}")
        } else {
            format!("DTSTART;VALUE=DATE:{start}")
        };
        body.push_str("BEGIN:VEVENT\r\n");
        body.push_str(&format!("UID:deck-{}@local\r\n", slide.id));
        body.push_str(&format!("DTSTAMP:{stamp}\r\n"));
        body.push_str(&start_line);
        body.push_str("\r\n");
        if let Some(end) = slide
            .event
            .as_ref()
            .map(|event| event.end.as_str())
            .filter(|end| !end.is_empty())
        {
            let line = if end.contains('T') {
                format!("DTEND:{end}\r\n")
            } else {
                format!("DTEND;VALUE=DATE:{end}\r\n")
            };
            body.push_str(&line);
        }
        if let Some(location) = slide
            .event
            .as_ref()
            .map(|event| event.location.as_str())
            .filter(|location| !location.is_empty())
        {
            body.push_str(&format!("LOCATION:{}\r\n", escape(location)));
        }
        body.push_str(&format!("SUMMARY:{}\r\n", escape(summary)));
        if !description.is_empty() {
            body.push_str(&format!("DESCRIPTION:{}\r\n", escape(&description)));
        }
        body.push_str("END:VEVENT\r\n");
    }
    body.push_str("END:VCALENDAR\r\n");
    body
}

fn project_from_ics(fallback_title: &str, text: &str) -> Project {
    let unfolded = unfold(text);
    let mut title = fallback_title.to_owned();
    let mut cards = Vec::new();
    let mut in_event = false;
    let mut nested = 0u32;
    let mut summary = String::new();
    let mut description = String::new();
    let mut location = String::new();
    let mut start = String::new();
    let mut end = String::new();
    for line in unfolded.lines() {
        let Some((name, value)) = split_prop(line) else {
            continue;
        };
        if name.eq_ignore_ascii_case("BEGIN") {
            if value.eq_ignore_ascii_case("VEVENT") && !in_event {
                in_event = true;
                nested = 0;
                summary.clear();
                description.clear();
                location.clear();
                start.clear();
                end.clear();
            } else if in_event {
                nested += 1;
            }
            continue;
        }
        if name.eq_ignore_ascii_case("END") {
            if in_event && nested > 0 {
                nested -= 1;
                continue;
            }
            if in_event && value.eq_ignore_ascii_case("VEVENT") {
                let heading = if summary.is_empty() {
                    "Event".to_owned()
                } else {
                    summary.clone()
                };
                let mut body = String::new();
                if !start.is_empty() {
                    body.push_str(&start);
                }
                if !location.is_empty() {
                    if !body.is_empty() {
                        body.push('\n');
                    }
                    body.push_str(&location);
                }
                if !description.is_empty() {
                    if !body.is_empty() {
                        body.push('\n');
                    }
                    body.push_str(&description);
                }
                cards.push(Card {
                    title: heading,
                    body,
                    event: Some(Schedule {
                        start: start.clone(),
                        end: end.clone(),
                        location: location.clone(),
                    }),
                });
                in_event = false;
            }
            continue;
        }
        if !in_event || nested > 0 {
            if name.eq_ignore_ascii_case("X-WR-CALNAME") && !value.is_empty() {
                title = unescape(value);
            }
            continue;
        }
        let decoded = unescape(value);
        match name.to_ascii_uppercase().as_str() {
            "SUMMARY" => summary = decoded,
            "DESCRIPTION" => description = decoded,
            "LOCATION" => location = decoded,
            "DTSTART" => start = decoded,
            "DTEND" => end = decoded,
            _ => {}
        }
    }
    if cards.is_empty() {
        cards.push(Card {
            title: "No events".to_owned(),
            body: String::new(),
            event: None,
        });
    }
    cards::from_cards(&title, cards)
}

fn unfold(text: &str) -> String {
    let mut out = String::new();
    for line in text.split('\n') {
        let line = line.trim_end_matches('\r');
        if (line.starts_with(' ') || line.starts_with('\t')) && !out.is_empty() {
            out.push_str(&line[1..]);
        } else {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(line);
        }
    }
    out
}

fn split_prop(line: &str) -> Option<(&str, &str)> {
    let (head, value) = line.split_once(':')?;
    let name = head.split(';').next()?.trim();
    if name.is_empty() {
        return None;
    }
    Some((name, value))
}

fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn escape(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out
}

fn today_plus(days: i64) -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let (year, month, day) = civil_from_days(secs.div_euclid(86400) + days);
    format!("{year:04}{month:02}{day:02}")
}

fn utc_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let (year, month, day) = civil_from_days(secs.div_euclid(86400));
    let rem = secs.rem_euclid(86400);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year as i32, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_round_trips_summary_and_start() {
        let text = "BEGIN:VCALENDAR\r\nX-WR-CALNAME:Plan\r\nBEGIN:VEVENT\r\nSUMMARY:Standup\r\nDTSTART:20261102T150000Z\r\nLOCATION:Room 4\r\nDESCRIPTION:Notes\\, here\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let project = project_from_ics("Calendar", text);
        assert_eq!(project.title, "Plan");
        assert_eq!(project.slides.len(), 1);
        assert_eq!(
            project.slides[0].elements[0].text_content(),
            Some("Standup")
        );
        let exported = export_ics(&project);
        assert!(exported.contains("SUMMARY:Standup"));
        assert!(exported.contains("DTSTART:20261102T150000Z"));
        assert!(exported.contains("LOCATION:Room 4"));
    }
}
