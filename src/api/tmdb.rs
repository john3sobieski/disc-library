//! TMDB search for movies and TV series. Needs the user's own API key (see `config`).
//! TMDB requires an attribution notice, see `ATTRIBUTION`.

use std::io::Read;
use std::time::Duration;

use serde_json::Value;

/// Text required by the TMDB API terms. Shown next to the search and in the README.
pub const ATTRIBUTION: &str =
    "This product uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB.";

const SEARCH_URL: &str = "https://api.themoviedb.org/3/search/multi";
const IMAGE_BASE: &str = "https://image.tmdb.org/t/p/w500";
const MAX_RESPONSE: u64 = 2 * 1024 * 1024;
const MAX_RESULTS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Movie,
    Tv,
}

/// One movie or series found in TMDB.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub id: i64,
    pub kind: Kind,
    pub title: String,
    pub original_title: Option<String>,
    pub year: Option<i32>,
    pub poster_path: Option<String>,
}

impl Candidate {
    pub fn kind_label(&self) -> &'static str {
        match self.kind {
            Kind::Movie => "Movie",
            Kind::Tv => "TV series",
        }
    }

    /// Stored in `external_id`, e.g. `tmdb:movie:603`.
    pub fn external_id(&self) -> String {
        let kind = match self.kind {
            Kind::Movie => "movie",
            Kind::Tv => "tv",
        };
        format!("tmdb:{kind}:{}", self.id)
    }

    /// Poster URL (500 px wide). The path comes from the network, so it is checked first.
    pub fn cover_url(&self) -> Option<String> {
        let p = self.poster_path.as_deref()?;
        let safe = p.starts_with('/')
            && !p.contains("..")
            && p[1..].chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
        safe.then(|| format!("{IMAGE_BASE}{p}"))
    }
}

/// Both key kinds are accepted: the short v3 key and the long v4 read access token.
pub fn is_valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 1500 && key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// The v4 token is a JWT (contains dots) and goes into a header, the v3 key into the query.
fn is_token(key: &str) -> bool {
    key.contains('.')
}

/// Searches movies and series by title. Blocking: call it from a background thread.
pub fn search(key: &str, title: &str) -> Result<Vec<Candidate>, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("Fill in the Title first".into());
    }
    if !is_valid_key(key) {
        return Err("The TMDB API key looks invalid".into());
    }
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).user_agent("disc-library").build();
    let mut req = agent.get(SEARCH_URL).query("query", title).query("include_adult", "false");
    req = if is_token(key) {
        req.set("Authorization", &format!("Bearer {key}"))
    } else {
        req.query("api_key", key)
    };
    let resp = req.call().map_err(|e| match e {
        ureq::Error::Status(401, _) => "TMDB rejected the API key. Check it with the API key button".to_string(),
        ureq::Error::Status(429, _) => "TMDB rate limit reached. Try again in a moment".to_string(),
        ureq::Error::Status(code, _) => format!("TMDB answered with HTTP {code}"),
        // The error text may contain the request URL, which holds the key.
        other => format!("Cannot reach TMDB: {}", other.to_string().replace(key, "***")),
    })?;
    let mut body = String::new();
    resp.into_reader()
        .take(MAX_RESPONSE)
        .read_to_string(&mut body)
        .map_err(|e| format!("Cannot read the TMDB response: {e}"))?;
    parse_search(&body)
}

fn str_of(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// Parses a multi-search answer. People and other types are skipped.
pub fn parse_search(json: &str) -> Result<Vec<Candidate>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("Unexpected TMDB response: {e}"))?;
    let results = v
        .get("results")
        .and_then(Value::as_array)
        .ok_or("Unexpected TMDB response: no result list")?;
    let mut out = Vec::new();
    for r in results {
        let (kind, title_key, orig_key, date_key) = match r.get("media_type").and_then(Value::as_str) {
            Some("movie") => (Kind::Movie, "title", "original_title", "release_date"),
            Some("tv") => (Kind::Tv, "name", "original_name", "first_air_date"),
            _ => continue,
        };
        let (Some(id), Some(title)) = (r.get("id").and_then(Value::as_i64), str_of(r, title_key)) else { continue };
        let original_title = str_of(r, orig_key).filter(|o| *o != title);
        let year = str_of(r, date_key).and_then(|d| d.get(..4).and_then(|y| y.parse::<i32>().ok()));
        out.push(Candidate { id, kind, title, original_title, year, poster_path: str_of(r, "poster_path") });
        if out.len() == MAX_RESULTS {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Shape follows the documented multi-search JSON. Not captured from the live API.
    const SAMPLE: &str = r#"{
      "page": 1, "total_results": 4,
      "results": [
        {"media_type": "movie", "id": 949, "title": "Heat", "original_title": "Heat",
         "release_date": "1995-12-15", "poster_path": "/umSVjVdbVwtx5ryCA2QXL60S5Mo.jpg"},
        {"media_type": "tv", "id": 1399, "name": "Gomorra", "original_name": "Gomorra - La serie",
         "first_air_date": "2014-05-06", "poster_path": null},
        {"media_type": "person", "id": 5, "name": "Someone"},
        {"media_type": "movie", "id": 7, "title": "Odd", "release_date": "", "poster_path": "/../evil"}
      ]
    }"#;

    #[test]
    fn parses_movies_and_series_only() {
        let list = parse_search(SAMPLE).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!((list[0].kind, list[0].title.as_str(), list[0].year), (Kind::Movie, "Heat", Some(1995)));
        assert_eq!(list[0].original_title, None); // same as the title
        assert_eq!((list[1].kind, list[1].year), (Kind::Tv, Some(2014)));
        assert_eq!(list[1].original_title.as_deref(), Some("Gomorra - La serie"));
        assert_eq!(list[1].external_id(), "tmdb:tv:1399");
        assert_eq!(list[2].year, None);
    }

    #[test]
    fn poster_urls_are_checked() {
        let list = parse_search(SAMPLE).unwrap();
        assert_eq!(
            list[0].cover_url().as_deref(),
            Some("https://image.tmdb.org/t/p/w500/umSVjVdbVwtx5ryCA2QXL60S5Mo.jpg")
        );
        assert_eq!(list[1].cover_url(), None); // no poster
        assert_eq!(list[2].cover_url(), None); // path traversal rejected
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_search("nope").is_err());
        assert!(parse_search("{}").is_err());
    }

    #[test]
    fn validates_keys() {
        assert!(is_valid_key("0123456789abcdef0123456789abcdef"));
        assert!(is_valid_key("eyJhbGciOi.eyJhdWQiOi.sig_-x"));
        assert!(!is_valid_key(""));
        assert!(!is_valid_key("key with space"));
        assert!(!is_valid_key("a&b=c"));
        assert!(is_token("eyJ.a.b"));
        assert!(!is_token("0123456789abcdef"));
    }
}
