//! Open Library book search and covers. No API key needed.
//! Rules: identify the app in the User-Agent, about one request per second.

use std::io::Read;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

/// Credit line shown next to the search and in the README (a courtesy link is requested).
pub const CREDIT: &str = "Book data and covers from Open Library";
pub const SITE: &str = "https://openlibrary.org";
/// Cover URLs on this host get extra handling when the download fails (see `app.rs`).
pub const COVERS_HOST: &str = "https://covers.openlibrary.org/";

const SEARCH_URL: &str = "https://openlibrary.org/search.json";
const FIELDS: &str = "key,title,author_name,first_publish_year,cover_i";
const RESULT_LIMIT: &str = "10";
const MIN_GAP: Duration = Duration::from_millis(1100);
const MAX_RESPONSE: u64 = 2 * 1024 * 1024;
const MAX_AUTHORS: usize = 3;

/// One work found in Open Library, already reduced to what the form needs.
/// The search returns works, not editions, so the year is the first publication year.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Work id such as `OL893415W`, only if it looks valid.
    pub work_id: Option<String>,
    pub title: String,
    pub authors: String,
    pub first_year: Option<i32>,
    pub cover_id: Option<i64>,
    /// Normalized ISBN, set only when the search was made by ISBN.
    pub isbn: Option<String>,
}

impl Candidate {
    /// Stored in `external_id`, e.g. `openlibrary:OL893415W`.
    pub fn external_id(&self) -> Option<String> {
        self.work_id.as_ref().map(|id| format!("openlibrary:{id}"))
    }

    /// Large cover. After an ISBN search the cover of that exact edition is used, otherwise the
    /// work's cover. `default=false` makes a missing cover answer 404 instead of a blank image.
    pub fn cover_url(&self) -> Option<String> {
        if let Some(isbn) = self.isbn.as_deref().filter(|i| is_valid_isbn(i)) {
            return Some(format!("{COVERS_HOST}b/isbn/{isbn}-L.jpg?default=false"));
        }
        self.cover_id.filter(|id| *id > 0).map(|id| format!("{COVERS_HOST}b/id/{id}-L.jpg?default=false"))
    }
}

/// What to ask Open Library for.
#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    /// Query-string pairs (`q`, or `title` and `author`).
    pub params: Vec<(&'static str, String)>,
    pub isbn: Option<String>,
}

/// Strips spaces and hyphens and upper-cases a trailing `x`.
fn normalize_isbn(input: &str) -> String {
    input.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>().to_ascii_uppercase()
}

/// ISBN-10 or ISBN-13 with a correct check digit. Expects a normalized string.
pub fn is_valid_isbn(s: &str) -> bool {
    let b = s.as_bytes();
    match b.len() {
        10 => {
            let mut sum = 0u32;
            for (i, c) in b.iter().enumerate() {
                let v = match c {
                    b'0'..=b'9' => u32::from(c - b'0'),
                    b'X' if i == 9 => 10,
                    _ => return false,
                };
                sum += v * (10 - i as u32);
            }
            sum % 11 == 0
        }
        13 => {
            if !b.iter().all(u8::is_ascii_digit) {
                return false;
            }
            let sum: u32 = b
                .iter()
                .enumerate()
                .map(|(i, c)| u32::from(c - b'0') * if i % 2 == 0 { 1 } else { 3 })
                .sum();
            sum % 10 == 0
        }
        _ => false,
    }
}

/// Builds the search from the form fields: the ISBN wins, otherwise title (+ author).
pub fn build_query(isbn: &str, title: &str, author: &str) -> Result<Query, String> {
    let isbn = normalize_isbn(isbn);
    if !isbn.is_empty() {
        if !is_valid_isbn(&isbn) {
            return Err("Invalid ISBN: expected 10 or 13 digits with a correct check digit".into());
        }
        return Ok(Query { params: vec![("q", format!("isbn:{isbn}"))], isbn: Some(isbn) });
    }
    let title = title.trim();
    if title.is_empty() {
        return Err("Fill in the ISBN or the Title first".into());
    }
    let mut params = vec![("title", title.to_string())];
    if !author.trim().is_empty() {
        params.push(("author", author.trim().to_string()));
    }
    Ok(Query { params, isbn: None })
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

/// Searches works. Blocking: call it from a background thread.
pub fn search(query: &Query) -> Result<Vec<Candidate>, String> {
    throttle();
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!(
            "disc-library/",
            env!("CARGO_PKG_VERSION"),
            " ( https://github.com/john3sobieski )"
        ))
        .build();
    let mut req = agent.get(SEARCH_URL).query("fields", FIELDS).query("limit", RESULT_LIMIT);
    for (k, v) in &query.params {
        req = req.query(k, v);
    }
    let resp = req.call().map_err(|e| match e {
        ureq::Error::Status(429, _) | ureq::Error::Status(503, _) => {
            "Open Library is busy or rate-limited. Wait a few seconds and try again".to_string()
        }
        ureq::Error::Status(code, _) => format!("Open Library answered with HTTP {code}"),
        other => format!("Cannot reach Open Library: {other}"),
    })?;
    let mut body = String::new();
    resp.into_reader()
        .take(MAX_RESPONSE)
        .read_to_string(&mut body)
        .map_err(|e| format!("Cannot read the Open Library response: {e}"))?;
    parse_search(&body, query.isbn.as_deref())
}

fn str_of(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// `OL893415W` or `/works/OL893415W` -> `OL893415W`. Anything else is rejected, because the id
/// ends up in stored data.
fn work_id_of(key: &str) -> Option<String> {
    let id = key.strip_prefix("/works/").unwrap_or(key);
    let digits = id.strip_prefix("OL")?.strip_suffix('W')?;
    (!digits.is_empty() && digits.len() <= 12 && digits.chars().all(|c| c.is_ascii_digit())).then(|| id.to_string())
}

/// Parses the JSON of a search. Works without a title are skipped.
pub fn parse_search(json: &str, isbn: Option<&str>) -> Result<Vec<Candidate>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("Unexpected Open Library response: {e}"))?;
    let docs = v
        .get("docs")
        .and_then(Value::as_array)
        .ok_or("Unexpected Open Library response: no result list")?;
    let mut out = Vec::new();
    for d in docs {
        let Some(title) = str_of(d, "title") else { continue };
        let names: Vec<&str> = d
            .get("author_name")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        let mut authors = names.iter().take(MAX_AUTHORS).copied().collect::<Vec<_>>().join(", ");
        if names.len() > MAX_AUTHORS {
            authors.push_str(" et al.");
        }
        out.push(Candidate {
            work_id: str_of(d, "key").and_then(|k| work_id_of(&k)),
            title,
            authors,
            first_year: d.get("first_publish_year").and_then(Value::as_i64).and_then(|y| i32::try_from(y).ok()),
            cover_id: d.get("cover_i").and_then(Value::as_i64),
            isbn: isbn.map(String::from),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Shape follows the documented search JSON. Not captured from the live API.
    const SAMPLE: &str = r#"{
      "numFound": 4, "start": 0, "numFoundExact": true,
      "docs": [
        {"key": "/works/OL893415W", "title": "Dune", "author_name": ["Frank Herbert"],
         "first_publish_year": 1965, "cover_i": 11481354},
        {"key": "OL45804W", "title": "Good Omens",
         "author_name": ["Terry Pratchett", "Neil Gaiman", "A", "B"], "first_publish_year": 1990},
        {"key": "/works/../evil", "title": "Odd", "cover_i": 0},
        {"key": "/works/OL1W", "author_name": ["No title, skipped"]}
      ]
    }"#;

    #[test]
    fn parses_works() {
        let list = parse_search(SAMPLE, None).unwrap();
        assert_eq!(list.len(), 3);
        let a = &list[0];
        assert_eq!((a.title.as_str(), a.authors.as_str(), a.first_year), ("Dune", "Frank Herbert", Some(1965)));
        assert_eq!(a.work_id.as_deref(), Some("OL893415W"));
        assert_eq!(a.external_id().as_deref(), Some("openlibrary:OL893415W"));
        assert_eq!(a.cover_id, Some(11481354));
        let b = &list[1];
        assert_eq!(b.work_id.as_deref(), Some("OL45804W")); // key without the /works/ prefix
        assert_eq!(b.authors, "Terry Pratchett, Neil Gaiman, A et al.");
        assert_eq!(b.cover_id, None);
        assert_eq!(list[2].work_id, None); // bad key rejected
        assert_eq!(list[2].external_id(), None);
        assert_eq!((list[2].authors.as_str(), list[2].first_year), ("", None));
    }

    #[test]
    fn cover_urls() {
        let list = parse_search(SAMPLE, None).unwrap();
        assert_eq!(
            list[0].cover_url().as_deref(),
            Some("https://covers.openlibrary.org/b/id/11481354-L.jpg?default=false")
        );
        assert_eq!(list[1].cover_url(), None); // no cover id
        assert_eq!(list[2].cover_url(), None); // zero id is not a cover
        // After an ISBN search the exact edition's cover is preferred.
        let by_isbn = parse_search(SAMPLE, Some("9780441172719")).unwrap();
        assert_eq!(
            by_isbn[0].cover_url().as_deref(),
            Some("https://covers.openlibrary.org/b/isbn/9780441172719-L.jpg?default=false")
        );
        assert_eq!(by_isbn[0].isbn.as_deref(), Some("9780441172719"));
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_search("nope", None).is_err());
        assert!(parse_search("{}", None).is_err());
        assert_eq!(parse_search(r#"{"docs": []}"#, None).unwrap(), vec![]);
    }

    #[test]
    fn checks_isbns() {
        assert!(is_valid_isbn("9780441172719")); // ISBN-13
        assert!(is_valid_isbn("0441172717")); // ISBN-10
        assert!(is_valid_isbn("080442957X")); // check digit X
        assert!(!is_valid_isbn("9780441172718")); // wrong check digit
        assert!(!is_valid_isbn("0441172718"));
        assert!(!is_valid_isbn("12345"));
        assert!(!is_valid_isbn("97804411727AB"));
        assert!(!is_valid_isbn("04411727X7")); // X only allowed last
        assert!(!is_valid_isbn(""));
    }

    #[test]
    fn builds_queries() {
        let q = build_query("978-0-441-17271-9", "ignored", "ignored").unwrap();
        assert_eq!(q.params, vec![("q", "isbn:9780441172719".to_string())]);
        assert_eq!(q.isbn.as_deref(), Some("9780441172719"));
        let q = build_query(" 0-8044-2957-x ", "", "").unwrap();
        assert_eq!(q.isbn.as_deref(), Some("080442957X")); // lower-case x is normalized
        let q = build_query("", " Dune ", "").unwrap();
        assert_eq!(q.params, vec![("title", "Dune".to_string())]);
        assert_eq!(q.isbn, None);
        let q = build_query("", "Dune", " Herbert ").unwrap();
        assert_eq!(q.params, vec![("title", "Dune".to_string()), ("author", "Herbert".to_string())]);
        assert!(build_query("9780441172718", "Dune", "").is_err()); // bad ISBN is not silently skipped
        assert!(build_query("", "  ", "Herbert").is_err());
    }
}
