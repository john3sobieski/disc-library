//! MusicBrainz release search and Cover Art Archive links. No API key needed.
//! Rules: a meaningful User-Agent and at most one request per second.

use std::io::Read;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

const SEARCH_URL: &str = "https://musicbrainz.org/ws/2/release/";
const RESULT_LIMIT: &str = "10";
const MIN_GAP: Duration = Duration::from_millis(1100);
const MAX_RESPONSE: u64 = 2 * 1024 * 1024;

/// One release found in MusicBrainz, already reduced to what the form needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub mbid: String,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub label: Option<String>,
    pub barcode: Option<String>,
    pub country: Option<String>,
    /// Medium formats of the release, e.g. "CD" or "CD + DVD".
    pub formats: String,
}

impl Candidate {
    /// Front cover (500 px thumbnail) in the Cover Art Archive. It may not exist: the
    /// archive answers 404 for releases without art.
    pub fn cover_url(&self) -> Option<String> {
        is_mbid(&self.mbid).then(|| format!("https://coverartarchive.org/release/{}/front-500", self.mbid))
    }
}

/// MBIDs are UUIDs. Checked before one is put into a URL.
fn is_mbid(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Escapes a phrase for a Lucene query in double quotes.
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.trim().chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// Builds the search query from the form fields: the barcode wins, otherwise title (+ artist).
pub fn build_query(barcode: &str, title: &str, artist: &str) -> Result<String, String> {
    let digits: String = barcode.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    if !digits.is_empty() {
        if !(8..=14).contains(&digits.len()) || !digits.chars().all(|c| c.is_ascii_digit()) {
            return Err("Barcode must be 8 to 14 digits".into());
        }
        return Ok(format!("barcode:{digits}"));
    }
    if title.trim().is_empty() {
        return Err("Fill in the Barcode or the Title first".into());
    }
    let mut q = format!("release:{}", quote(title));
    if !artist.trim().is_empty() {
        q.push_str(&format!(" AND artist:{}", quote(artist)));
    }
    Ok(q)
}

/// Keeps at least `MIN_GAP` between two requests, whatever thread they come from.
fn throttle() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = *last {
        let elapsed = t.elapsed();
        if elapsed < MIN_GAP {
            thread::sleep(MIN_GAP - elapsed);
        }
    }
    *last = Some(Instant::now());
}

/// Searches releases. Blocking: call it from a background thread.
pub fn search(query: &str) -> Result<Vec<Candidate>, String> {
    throttle();
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!(
            "disc-library/",
            env!("CARGO_PKG_VERSION"),
            " ( https://github.com/john3sobieski )"
        ))
        .build();
    let resp = agent
        .get(SEARCH_URL)
        .query("query", query)
        .query("fmt", "json")
        .query("limit", RESULT_LIMIT)
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(503, _) | ureq::Error::Status(429, _) => {
                "MusicBrainz is busy or rate-limited. Wait a few seconds and try again".to_string()
            }
            ureq::Error::Status(code, _) => format!("MusicBrainz answered with HTTP {code}"),
            other => format!("Cannot reach MusicBrainz: {other}"),
        })?;
    let mut body = String::new();
    resp.into_reader()
        .take(MAX_RESPONSE)
        .read_to_string(&mut body)
        .map_err(|e| format!("Cannot read the MusicBrainz response: {e}"))?;
    parse_search(&body)
}

fn str_of(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

fn artist_credit(release: &Value) -> String {
    let Some(parts) = release.get("artist-credit").and_then(Value::as_array) else {
        return String::new();
    };
    let mut out = String::new();
    for p in parts {
        let name = str_of(p, "name").or_else(|| p.get("artist").and_then(|a| str_of(a, "name")));
        out.push_str(name.as_deref().unwrap_or(""));
        out.push_str(p.get("joinphrase").and_then(Value::as_str).unwrap_or(""));
    }
    out.trim().to_string()
}

fn formats_of(release: &Value) -> String {
    let mut seen: Vec<String> = Vec::new();
    for m in release.get("media").and_then(Value::as_array).into_iter().flatten() {
        if let Some(f) = str_of(m, "format") {
            if !seen.contains(&f) {
                seen.push(f);
            }
        }
    }
    seen.join(" + ")
}

/// Parses the JSON of a release search. Releases without an id or a title are skipped.
pub fn parse_search(json: &str) -> Result<Vec<Candidate>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("Unexpected MusicBrainz response: {e}"))?;
    let releases = v
        .get("releases")
        .and_then(Value::as_array)
        .ok_or("Unexpected MusicBrainz response: no release list")?;
    let mut out = Vec::new();
    for r in releases {
        let (Some(mbid), Some(title)) = (str_of(r, "id"), str_of(r, "title")) else { continue };
        let year = str_of(r, "date").and_then(|d| d.get(..4).and_then(|y| y.parse::<i32>().ok()));
        let label = r
            .get("label-info")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find_map(|li| li.get("label").and_then(|l| str_of(l, "name"))));
        out.push(Candidate {
            mbid,
            title,
            artist: artist_credit(r),
            year,
            label,
            barcode: str_of(r, "barcode"),
            country: str_of(r, "country"),
            formats: formats_of(r),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Shape follows the documented release search JSON. Not captured from the live API.
    const SAMPLE: &str = r#"{
      "created": "2026-12-09T10:00:00.000Z", "count": 2, "offset": 0,
      "releases": [
        {
          "id": "76df3287-6cda-33eb-8e9a-044b5e15ffdd", "score": 100,
          "title": "Crazy World",
          "artist-credit": [{"name": "Scorpions", "joinphrase": "", "artist": {"id": "x", "name": "Scorpions"}}],
          "date": "1990-11-06", "country": "DE", "barcode": "0042284215720",
          "label-info": [{"catalog-number": "1", "label": {"id": "y", "name": "Vertigo"}}],
          "media": [{"format": "CD", "track-count": 10}]
        },
        {
          "id": "not-a-uuid", "title": "Duet",
          "artist-credit": [
            {"name": "A", "joinphrase": " feat. "}, {"artist": {"name": "B"}, "joinphrase": ""}
          ],
          "date": "1999", "barcode": "",
          "media": [{"format": "CD"}, {"format": "DVD-Video"}, {"format": "CD"}]
        },
        {"title": "No id, skipped"}
      ]
    }"#;

    #[test]
    fn parses_releases() {
        let list = parse_search(SAMPLE).unwrap();
        assert_eq!(list.len(), 2);
        let a = &list[0];
        assert_eq!((a.title.as_str(), a.artist.as_str()), ("Crazy World", "Scorpions"));
        assert_eq!(a.year, Some(1990));
        assert_eq!(a.label.as_deref(), Some("Vertigo"));
        assert_eq!(a.barcode.as_deref(), Some("0042284215720"));
        assert_eq!(a.formats, "CD");
        let b = &list[1];
        assert_eq!(b.artist, "A feat. B");
        assert_eq!(b.year, Some(1999));
        assert_eq!(b.barcode, None);
        assert_eq!(b.formats, "CD + DVD-Video");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_search("not json").is_err());
        assert!(parse_search("{}").is_err());
        assert_eq!(parse_search(r#"{"releases": []}"#).unwrap(), vec![]);
    }

    #[test]
    fn cover_url_needs_valid_mbid() {
        let list = parse_search(SAMPLE).unwrap();
        assert_eq!(
            list[0].cover_url().as_deref(),
            Some("https://coverartarchive.org/release/76df3287-6cda-33eb-8e9a-044b5e15ffdd/front-500")
        );
        assert_eq!(list[1].cover_url(), None);
    }

    #[test]
    fn builds_queries() {
        assert_eq!(build_query("0042 2842-15720", "x", "y").unwrap(), "barcode:0042284215720");
        assert_eq!(build_query("", "Crazy World", "").unwrap(), "release:\"Crazy World\"");
        assert_eq!(
            build_query("", "Say \"Hi\"", "AC\\DC").unwrap(),
            "release:\"Say \\\"Hi\\\"\" AND artist:\"AC\\\\DC\""
        );
        assert!(build_query("12ab", "x", "").is_err());
        assert!(build_query("123", "x", "").is_err());
        assert!(build_query("", "  ", "artist").is_err());
    }
}
