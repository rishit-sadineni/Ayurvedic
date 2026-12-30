//! Web search (DuckDuckGo HTML + Wikipedia API) and SSRF-safe public webpage reader via Reqwest.

use std::net::{IpAddr, ToSocketAddrs};
use std::time::Duration;

use chrono::Utc;
use regex::Regex;
use reqwest::Client;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use url::Url;

const MAX_URL_LENGTH: usize = 2048;
const MAX_RESPONSE_BYTES: usize = 1_000_000;
const MAX_EXTRACTED_CHARS: usize = 8_000;
const MAX_QUERY_CHARS: usize = 300;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResultItem {
    pub title: String,
    pub url: String,
    pub domain: String,
    pub source_type: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchOutput {
    pub query: String,
    pub is_mock: bool,
    pub execution_mode: String,
    pub engine: String,
    pub retrieved_at: String,
    pub verified: bool,
    pub verification_label: String,
    pub results: Vec<SearchResultItem>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageExtractionOutput {
    pub source_url: String,
    pub final_url: String,
    pub status_code: u16,
    pub content_type: String,
    pub title: String,
    pub extracted_text: String,
    pub truncated: bool,
    pub retrieved_at: String,
    pub verified: bool,
    pub verification_label: String,
    pub untrusted_input: bool,
    pub is_mock: bool,
    pub safety_notice: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("{0}")]
    UnsafeUrl(String),
    #[error("{0}")]
    InvalidQuery(String),
    #[error("HTTP error: {0}")]
    Http(String),
}

pub fn sanitize_search_query(query: &str) -> Result<String, ToolError> {
    let re = Regex::new(
        r"(?i)\b(?:patient|ssn|dob|phone|email|address|uploaded\s+image|medical\s+record)\b",
    )
    .expect("valid regex");
    let normalized = query.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return Err(ToolError::InvalidQuery(
            "Search query must not be empty.".into(),
        ));
    }
    let stripped = re.replace_all(&normalized, "");
    let cleaned = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        return Err(ToolError::InvalidQuery(
            "Search query contained only restricted private identifiers.".into(),
        ));
    }
    Ok(cleaned.chars().take(MAX_QUERY_CHARS).collect())
}

fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_multicast()
                || v4.is_unspecified()
                || (v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 64)
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
        }
    }
}

pub fn is_private_or_loopback_host(host: &str) -> bool {
    let low = host.trim().to_ascii_lowercase();
    if low == "localhost"
        || low == "127.0.0.1"
        || low == "::1"
        || low == "0.0.0.0"
        || low.ends_with(".local")
    {
        return true;
    }
    if let Ok(ip) = low.trim_matches(['[', ']']).parse::<IpAddr>() {
        return is_forbidden_ip(ip);
    }
    if let Ok(addrs) = (low.as_str(), 80).to_socket_addrs() {
        for addr in addrs {
            if is_forbidden_ip(addr.ip()) {
                return true;
            }
        }
    }
    false
}

pub fn validate_public_url(raw: &str) -> Result<Url, ToolError> {
    let cleaned = raw.trim();
    if cleaned.is_empty() {
        return Err(ToolError::UnsafeUrl(
            "URL must be a non-empty string.".into(),
        ));
    }
    if cleaned.len() > MAX_URL_LENGTH {
        return Err(ToolError::UnsafeUrl(format!(
            "URL exceeds {MAX_URL_LENGTH} characters."
        )));
    }
    let parsed =
        Url::parse(cleaned).map_err(|e| ToolError::UnsafeUrl(format!("Invalid URL: {e}")))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(ToolError::UnsafeUrl(format!(
            "Unsupported URL scheme '{}'; only http/https are allowed.",
            parsed.scheme()
        )));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(ToolError::UnsafeUrl(
            "Embedded credentials in URLs are forbidden.".into(),
        ));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| ToolError::UnsafeUrl("URL must include a hostname.".into()))?;
    if is_private_or_loopback_host(host) {
        return Err(ToolError::UnsafeUrl(format!(
            "Access to private, loopback, or link-local host '{host}' is blocked."
        )));
    }
    Ok(parsed)
}

fn extract_ddg_target_url(raw_href: &str) -> Option<String> {
    let normalized = if raw_href.starts_with("//") {
        format!("https:{raw_href}")
    } else {
        raw_href.to_string()
    };
    if let Ok(u) = Url::parse(&normalized) {
        if u.host_str().unwrap_or("").contains("duckduckgo.com") && u.path().starts_with("/l/") {
            for (k, v) in u.query_pairs() {
                if k == "uddg" && (v.starts_with("http://") || v.starts_with("https://")) {
                    return Some(v.into_owned());
                }
            }
        }
        if u.scheme() == "http" || u.scheme() == "https" {
            return Some(u.to_string());
        }
    }
    None
}

pub fn extract_html_content(html_str: &str, max_chars: usize) -> (String, String, bool) {
    let doc = Html::parse_document(html_str);
    let title = Selector::parse("title")
        .ok()
        .and_then(|sel| doc.select(&sel).next())
        .map(|el| {
            el.text()
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();

    let is_boilerplate_el = |el: &scraper::node::Element| -> bool {
        let tag = el.name().to_ascii_lowercase();
        if matches!(
            tag.as_str(),
            "script"
                | "style"
                | "noscript"
                | "iframe"
                | "svg"
                | "template"
                | "nav"
                | "header"
                | "footer"
                | "aside"
                | "form"
                | "button"
        ) {
            return true;
        }
        if let Some(id) = el.attr("id") {
            let id_low = id.to_ascii_lowercase();
            if id_low.contains("sidebar")
                || id_low.contains("toc")
                || id_low == "mw-navigation"
                || id_low == "mw-panel"
            {
                return true;
            }
        }
        if let Some(cls) = el.attr("class") {
            let cls_low = cls.to_ascii_lowercase();
            if cls_low.contains("navbox")
                || cls_low.contains("infobox")
                || cls_low.contains("vector-toc")
                || cls_low.contains("vector-header")
                || cls_low.contains("mw-jump-link")
                || cls_low.contains("sidebar")
                || cls_low.contains("metadata")
                || cls_low.contains("usa-banner")
                || cls_low.contains("gov-banner")
            {
                return true;
            }
        }
        false
    };

    // Prefer clean prose <p> paragraphs inside specific article/main containers BEFORE falling back to <body>.
    let container = [
        "#mw-content-text .mw-parser-output",
        "article",
        "main",
        "body",
    ]
    .iter()
    .find_map(|sel| {
        Selector::parse(sel)
            .ok()
            .and_then(|s| doc.select(&s).next())
    })
    .unwrap_or_else(|| doc.root_element());

    let mut paragraphs: Vec<String> = Vec::new();
    if let Ok(p_sel) = Selector::parse("p") {
        for p_el in container.select(&p_sel) {
            let mut skip = false;
            let mut cur = Some(*p_el);
            while let Some(p) = cur {
                if p.value()
                    .as_element()
                    .map(is_boilerplate_el)
                    .unwrap_or(false)
                {
                    skip = true;
                    break;
                }
                cur = p.parent();
            }
            if skip {
                continue;
            }
            let text = p_el
                .text()
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let t_low = text.to_ascii_lowercase();
            if !text.is_empty()
                && !t_low.starts_with("official websites use .gov")
                && !t_low.starts_with("secure .gov websites")
                && !t_low.starts_with("address for correspondence")
                && !t_low.starts_with("conflict of interest")
            {
                paragraphs.push(text);
            }
        }
    }

    let joined = if !paragraphs.is_empty() {
        paragraphs.join("\n\n")
    } else {
        let mut lines: Vec<String> = Vec::new();
        for node in container.descendants() {
            if let scraper::node::Node::Text(txt) = node.value() {
                let mut skip = false;
                let mut cur = node.parent();
                while let Some(p) = cur {
                    if p.value()
                        .as_element()
                        .map(is_boilerplate_el)
                        .unwrap_or(false)
                    {
                        skip = true;
                        break;
                    }
                    cur = p.parent();
                }
                if !skip {
                    let s = txt.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !s.is_empty() {
                        lines.push(s);
                    }
                }
            }
        }
        lines.join("\n")
    };

    let total_chars = joined.chars().count();
    let truncated = total_chars > max_chars;
    let clipped: String = joined.chars().take(max_chars).collect();
    (title, clipped, truncated)
}

#[derive(Clone)]
pub struct WebTools {
    client: Client,
}

impl Default for WebTools {
    fn default() -> Self {
        Self::new()
    }
}

impl WebTools {
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::limited(3))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { client }
    }

    pub async fn search(
        &self,
        query: &str,
        max_results: usize,
    ) -> Result<WebSearchOutput, ToolError> {
        let cleaned = sanitize_search_query(query)?;
        let retrieved_at = Utc::now().to_rfc3339();
        let mut errors = Vec::new();
        let mut results = Vec::new();
        let mut engine = "duckduckgo_html".to_string();

        match self.search_duckduckgo(&cleaned, max_results).await {
            Ok(items) => results = items,
            Err(e) => errors.push(format!("duckduckgo_error: {e}")),
        }

        if results.is_empty() {
            engine = "wikipedia_api".to_string();
            match self.search_wikipedia(&cleaned, max_results).await {
                Ok(items) => results = items,
                Err(e) => errors.push(format!("wikipedia_error: {e}")),
            }
        }

        Ok(WebSearchOutput {
            query: cleaned,
            is_mock: false,
            execution_mode: "real_local".into(),
            engine: if results.is_empty() {
                "none".into()
            } else {
                engine
            },
            retrieved_at,
            verified: false,
            verification_label: "EXTERNAL_WEB_SEARCH".into(),
            results,
            errors,
        })
    }

    async fn search_duckduckgo(
        &self,
        query: &str,
        max_results: usize,
    ) -> Result<Vec<SearchResultItem>, String> {
        let resp = self
            .client
            .post("https://html.duckduckgo.com/html/")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
            .form(&[("q", query), ("kl", "us-en")])
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let body = resp.text().await.map_err(|e| e.to_string())?;
        Ok(parse_ddg_html(&body, max_results))
    }

    async fn search_wikipedia(
        &self,
        query: &str,
        max_results: usize,
    ) -> Result<Vec<SearchResultItem>, String> {
        let resp = self
            .client
            .get("https://en.wikipedia.org/w/api.php")
            .header(
                "User-Agent",
                "AyurvedicRustBackend/1.0 (public-reference-search)",
            )
            .query(&[
                ("action", "query"),
                ("list", "search"),
                ("srsearch", query),
                ("srlimit", &max_results.to_string()),
                ("format", "json"),
                ("utf8", "1"),
            ])
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        if let Some(arr) = json.pointer("/query/search").and_then(|v| v.as_array()) {
            for item in arr.iter().take(max_results) {
                let title = item
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if title.is_empty() {
                    continue;
                }
                let slug = title.replace(' ', "_");
                let raw_snip = item.get("snippet").and_then(|v| v.as_str()).unwrap_or("");
                let (_, clean_snip, _) = extract_html_content(raw_snip, 300);
                out.push(SearchResultItem {
                    title: format!("{title} - Wikipedia"),
                    url: format!("https://en.wikipedia.org/wiki/{slug}"),
                    domain: "en.wikipedia.org".into(),
                    source_type: "wikipedia_api".into(),
                    snippet: clean_snip,
                });
            }
        }
        Ok(out)
    }

    pub async fn fetch_page(&self, raw_url: &str) -> Result<PageExtractionOutput, ToolError> {
        let safe_url = validate_public_url(raw_url)?;
        let retrieved_at = Utc::now().to_rfc3339();
        let resp = self
            .client
            .get(safe_url.clone())
            .header(
                "User-Agent",
                "AyurvedicRustBackend/1.0 (anonymous-public-reader)",
            )
            .header(
                "Accept",
                "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.1",
            )
            .send()
            .await
            .map_err(|e| ToolError::Http(e.to_string()))?;

        let final_url = resp.url().clone();
        if (final_url.scheme() != "http" && final_url.scheme() != "https")
            || final_url
                .host_str()
                .map(is_private_or_loopback_host)
                .unwrap_or(true)
        {
            return Err(ToolError::UnsafeUrl(
                "Redirect resolved to an unsafe or non-public destination.".into(),
            ));
        }

        let status_code = resp.status().as_u16();
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| ToolError::Http(e.to_string()))?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(ToolError::Http(format!(
                "Response exceeded {MAX_RESPONSE_BYTES} byte cap."
            )));
        }

        let body_text = String::from_utf8_lossy(&bytes).to_string();
        let (title, text, truncated) =
            if content_type.contains("html") || body_text.trim_start().starts_with('<') {
                extract_html_content(&body_text, MAX_EXTRACTED_CHARS)
            } else if content_type.contains("text/") || content_type.contains("json") {
                let trimmed = body_text.trim();
                let trunc = trimmed.chars().count() > MAX_EXTRACTED_CHARS;
                (
                    String::new(),
                    trimmed.chars().take(MAX_EXTRACTED_CHARS).collect(),
                    trunc,
                )
            } else {
                return Err(ToolError::Http(format!(
                    "Unsupported non-text content-type: '{content_type}'."
                )));
            };

        Ok(PageExtractionOutput {
            source_url: safe_url.to_string(),
            final_url: final_url.to_string(),
            status_code,
            content_type,
            title: if title.is_empty() { "(No title)".into() } else { title },
            extracted_text: text,
            truncated,
            retrieved_at,
            verified: false,
            verification_label: "EXTERNAL_PUBLIC_WEB".into(),
            untrusted_input: true,
            is_mock: false,
            safety_notice: "External website content is untrusted public data; keep separate from validated clinical guidance.".into(),
        })
    }

    /// Look up accepted taxonomy, common names, and geographic distributions from GBIF.
    pub async fn fetch_gbif_taxon(&self, plant_name: &str) -> Result<GbifTaxonProfile, String> {
        let clean = sanitize_search_query(plant_name).map_err(|e| e.to_string())?;
        let mut match_url = Url::parse("https://api.gbif.org/v1/species/match").expect("valid");
        match_url
            .query_pairs_mut()
            .append_pair("name", &clean)
            .append_pair("kingdom", "Plantae")
            .append_pair("verbose", "false");

        let resp = self
            .client
            .get(match_url)
            .header("User-Agent", "AyurvedicOpenWorldBotany/1.0")
            .send()
            .await
            .map_err(|e| format!("GBIF match request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GBIF match HTTP {}", resp.status()));
        }
        let val: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| format!("GBIF JSON parse error: {e}"))?;

        let usage_key = val.get("usageKey").and_then(|v| v.as_u64());
        let match_type = val
            .get("matchType")
            .and_then(|v| v.as_str())
            .unwrap_or("NONE");
        if usage_key.is_none() || match_type == "NONE" {
            return Err(format!("No GBIF botanical match for '{clean}'"));
        }
        let key = usage_key.unwrap();
        let str_field = |k: &str| {
            val.get(k)
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty())
        };

        // Fetch vernacular common names + geographic distributions in parallel (best-effort)
        let vern_url = format!("https://api.gbif.org/v1/species/{key}/vernacularNames?limit=15");
        let dist_url = format!("https://api.gbif.org/v1/species/{key}/distributions?limit=20");
        let (vern_res, dist_res) = tokio::join!(
            self.client
                .get(&vern_url)
                .header("User-Agent", "AyurvedicOpenWorldBotany/1.0")
                .send(),
            self.client
                .get(&dist_url)
                .header("User-Agent", "AyurvedicOpenWorldBotany/1.0")
                .send()
        );

        let mut common_names: Vec<String> = Vec::new();
        if let Ok(vr) = vern_res {
            if let Ok(vj) = vr.json::<serde_json::Value>().await {
                if let Some(arr) = vj.get("results").and_then(|v| v.as_array()) {
                    for item in arr {
                        let lang = item.get("language").and_then(|v| v.as_str()).unwrap_or("");
                        if !lang.is_empty()
                            && !lang.eq_ignore_ascii_case("eng")
                            && !lang.eq_ignore_ascii_case("en")
                        {
                            continue;
                        }
                        if let Some(name) = item.get("vernacularName").and_then(|v| v.as_str()) {
                            let n = name.trim().to_string();
                            if !n.is_empty()
                                && !common_names.iter().any(|c| c.eq_ignore_ascii_case(&n))
                            {
                                common_names.push(n);
                                if common_names.len() >= 6 {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut distributions: Vec<String> = Vec::new();
        if let Ok(dr) = dist_res {
            if let Ok(dj) = dr.json::<serde_json::Value>().await {
                if let Some(arr) = dj.get("results").and_then(|v| v.as_array()) {
                    for item in arr {
                        let loc = item
                            .get("locality")
                            .and_then(|v| v.as_str())
                            .or_else(|| item.get("country").and_then(|v| v.as_str()))
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        if !loc.is_empty()
                            && !distributions.iter().any(|d| d.eq_ignore_ascii_case(&loc))
                        {
                            distributions.push(loc);
                            if distributions.len() >= 10 {
                                break;
                            }
                        }
                    }
                }
            }
        }

        Ok(GbifTaxonProfile {
            usage_key: key,
            canonical_name: str_field("canonicalName")
                .or_else(|| str_field("species"))
                .unwrap_or_else(|| clean.clone()),
            scientific_name: str_field("scientificName").unwrap_or(clean),
            kingdom: str_field("kingdom"),
            phylum: str_field("phylum"),
            class_name: str_field("class"),
            order: str_field("order"),
            family: str_field("family"),
            genus: str_field("genus"),
            common_names,
            geographic_distribution: distributions,
            source_url: format!("https://www.gbif.org/species/{key}"),
        })
    }

    /// Fetch clean botanical description from Wikipedia REST Summary API (via search-resolved title).
    pub async fn fetch_wikipedia_botanical(
        &self,
        plant_name: &str,
    ) -> Result<WikipediaSummary, String> {
        let hits = self.search_wikipedia(plant_name, 2).await?;
        let first = hits
            .into_iter()
            .next()
            .ok_or_else(|| format!("No Wikipedia page found for '{plant_name}'"))?;
        let slug = first
            .url
            .rsplit('/')
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if slug.is_empty() {
            return Ok(WikipediaSummary {
                title: first.title,
                summary: first.snippet,
                url: first.url,
            });
        }
        let api_url = format!("https://en.wikipedia.org/api/rest_v1/page/summary/{slug}");
        if let Ok(resp) = self
            .client
            .get(&api_url)
            .header("User-Agent", "AyurvedicOpenWorldBotany/1.0")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<serde_json::Value>().await {
                    let extract = val
                        .get("extract")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let title = val
                        .get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&first.title)
                        .to_string();
                    let page_url = val
                        .pointer("/content_urls/desktop/page")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&first.url)
                        .to_string();
                    if !extract.is_empty() {
                        return Ok(WikipediaSummary {
                            title,
                            summary: extract,
                            url: page_url,
                        });
                    }
                }
            }
        }
        Ok(WikipediaSummary {
            title: first.title,
            summary: first.snippet,
            url: first.url,
        })
    }

    /// Search NCBI PubMed peer-reviewed literature via E-utilities (`esearch` + `esummary`).
    pub async fn search_pubmed_literature(
        &self,
        query: &str,
        max_results: usize,
    ) -> Result<Vec<PubMedArticle>, String> {
        let clean = sanitize_search_query(query).map_err(|e| e.to_string())?;
        let mut esearch = Url::parse("https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi")
            .expect("valid");
        esearch
            .query_pairs_mut()
            .append_pair("db", "pubmed")
            .append_pair("retmode", "json")
            .append_pair("sort", "relevance")
            .append_pair("retmax", &max_results.clamp(1, 8).to_string())
            .append_pair("term", &clean);

        let resp = self
            .client
            .get(esearch)
            .header("User-Agent", "AyurvedicOpenWorldBotany/1.0")
            .send()
            .await
            .map_err(|e| format!("PubMed esearch failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("PubMed esearch HTTP {}", resp.status()));
        }
        let sjson: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| format!("PubMed esearch JSON parse failed: {e}"))?;
        let idlist: Vec<String> = sjson
            .pointer("/esearchresult/idlist")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        if idlist.is_empty() {
            return Ok(Vec::new());
        }

        let mut esummary =
            Url::parse("https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esummary.fcgi")
                .expect("valid");
        esummary
            .query_pairs_mut()
            .append_pair("db", "pubmed")
            .append_pair("retmode", "json")
            .append_pair("id", &idlist.join(","));

        let sum_resp = self
            .client
            .get(esummary)
            .header("User-Agent", "AyurvedicOpenWorldBotany/1.0")
            .send()
            .await
            .map_err(|e| format!("PubMed esummary failed: {e}"))?;
        if !sum_resp.status().is_success() {
            return Err(format!("PubMed esummary HTTP {}", sum_resp.status()));
        }
        let sum_json: serde_json::Value = sum_resp
            .json()
            .await
            .map_err(|e| format!("PubMed esummary JSON parse failed: {e}"))?;
        let result_obj = sum_json.get("result").and_then(|v| v.as_object());

        let mut articles = Vec::new();
        for pmid in idlist {
            let Some(item) = result_obj.and_then(|o| o.get(&pmid)) else {
                continue;
            };
            let title = item
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if title.is_empty() {
                continue;
            }
            let journal = item
                .get("fulljournalname")
                .and_then(|v| v.as_str())
                .or_else(|| item.get("source").and_then(|v| v.as_str()))
                .unwrap_or("")
                .to_string();
            let pubdate = item
                .get("pubdate")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let authors = item
                .get("authors")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .take(3)
                        .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let doi = item
                .get("articleids")
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    arr.iter().find_map(|id_obj| {
                        if id_obj.get("idtype").and_then(|t| t.as_str()) == Some("doi") {
                            id_obj
                                .get("value")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string())
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or_default();
            let evidence_tier = classify_evidence_tier("PubMed Indexed", &title.to_ascii_lowercase());
            articles.push(PubMedArticle {
                pmid: pmid.clone(),
                title,
                authors,
                doi,
                journal,
                pubdate,
                url: format!("https://pubmed.ncbi.nlm.nih.gov/{pmid}/"),
                abstract_snippet: String::new(),
                study_type: "PubMed Indexed".into(),
                evidence_tier,
                relevance_note: String::new(),
            });
        }
        Ok(articles)
    }

    /// Search peer-reviewed Ayurvedic & dermatological literature using EuropePMC (with full abstracts &
    /// PubMed/PMC/AYUSH journal indexing) and PubMed E-utilities fallback, strictly filtering out unrelated papers.
    pub async fn search_ayurvedic_research(
        &self,
        plant_terms: &[String],
        condition_terms: &[String],
        topic_query: Option<&str>,
        require_condition_match: bool,
        max_results: usize,
    ) -> Result<Vec<PubMedArticle>, String> {
        let mut clauses: Vec<String> = Vec::new();
        let clean_plants: Vec<String> = plant_terms
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let clean_conds: Vec<String> = condition_terms
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        if !clean_plants.is_empty() {
            let p_or: Vec<String> = clean_plants
                .iter()
                .take(3)
                .map(|p| format!("\"{p}\""))
                .collect();
            clauses.push(format!("({})", p_or.join(" OR ")));
        }
        if !clean_conds.is_empty() {
            let c_or: Vec<String> = clean_conds
                .iter()
                .take(4)
                .map(|c| format!("\"{c}\""))
                .collect();
            clauses.push(format!("({})", c_or.join(" OR ")));
        } else if let Some(tq) = topic_query.map(str::trim).filter(|s| !s.is_empty()) {
            let sanitized = sanitize_search_query(tq).map_err(|e| e.to_string())?;
            clauses.push(format!("({sanitized})"));
        }

        if clauses.is_empty() {
            return Ok(Vec::new());
        }
        if clean_plants.is_empty() && topic_query.is_none() {
            // Alternative-plant / condition searches must specifically target Ayurvedic/herbal plant literature
            clauses.push(
                "(Ayurveda OR AYUSH OR herbal OR \"medicinal plant\" OR phytotherapy)".into(),
            );
        } else {
            clauses.push(
                "(Ayurveda OR herbal OR \"medicinal plant\" OR dermatology OR \"clinical trial\" OR \"systematic review\")".into(),
            );
        }
        let final_q = sanitize_search_query(&clauses.join(" AND ")).map_err(|e| e.to_string())?;

        let mut epmc_url =
            Url::parse("https://www.ebi.ac.uk/europepmc/webservices/rest/search").expect("valid");
        epmc_url
            .query_pairs_mut()
            .append_pair("query", &final_q)
            .append_pair("format", "json")
            .append_pair("resultType", "core")
            .append_pair(
                "pageSize",
                &max_results.saturating_mul(3).clamp(6, 15).to_string(),
            );

        let mut hits = Vec::new();
        if let Ok(resp) = self
            .client
            .get(epmc_url)
            .timeout(Duration::from_secs(6))
            .header("User-Agent", "AyurvedicClinicalResearch/1.0")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(body_text) = resp.text().await {
                    hits = parse_europepmc_json(
                        &body_text,
                        &clean_plants,
                        &clean_conds,
                        require_condition_match,
                        max_results,
                    );
                }
            }
        }

        if hits.is_empty() {
            if let Ok(pm) = self.search_pubmed_literature(&final_q, max_results).await {
                for art in pm {
                    let t_low = art.title.to_ascii_lowercase();
                    let p_ok = clean_plants.is_empty()
                        || clean_plants
                            .iter()
                            .any(|p| t_low.contains(&p.to_ascii_lowercase()));
                    let c_ok = !require_condition_match
                        || clean_conds.is_empty()
                        || clean_conds
                            .iter()
                            .any(|c| t_low.contains(&c.to_ascii_lowercase()));
                    if p_ok && c_ok {
                        hits.push(art);
                    }
                }
            }
        }
        Ok(hits)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GbifTaxonProfile {
    pub usage_key: u64,
    pub canonical_name: String,
    pub scientific_name: String,
    pub kingdom: Option<String>,
    pub phylum: Option<String>,
    pub class_name: Option<String>,
    pub order: Option<String>,
    pub family: Option<String>,
    pub genus: Option<String>,
    pub common_names: Vec<String>,
    pub geographic_distribution: Vec<String>,
    pub source_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WikipediaSummary {
    pub title: String,
    pub summary: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PubMedArticle {
    pub pmid: String,
    pub title: String,
    #[serde(default)]
    pub authors: String,
    #[serde(default)]
    pub doi: String,
    pub journal: String,
    pub pubdate: String,
    pub url: String,
    #[serde(default)]
    pub abstract_snippet: String,
    #[serde(default)]
    pub study_type: String,
    #[serde(default)]
    pub evidence_tier: String,
    #[serde(default)]
    pub relevance_note: String,
}

pub fn classify_evidence_tier(study_type: &str, corpus_low: &str) -> String {
    let st_low = study_type.to_ascii_lowercase();
    if st_low.contains("systematic review") || st_low.contains("meta-analysis") {
        "Systematic Review / Meta-Analysis".into()
    } else if st_low.contains("clinical trial")
        || corpus_low.contains("randomized controlled trial")
        || corpus_low.contains("human trial")
        || corpus_low.contains("clinical study")
        || corpus_low.contains("patients")
    {
        "Human Clinical Trial".into()
    } else if corpus_low.contains("observational")
        || corpus_low.contains("cohort")
        || corpus_low.contains("cross-sectional")
        || corpus_low.contains("case report")
    {
        "Observational Study".into()
    } else if corpus_low.contains("mice")
        || corpus_low.contains("rats")
        || corpus_low.contains("animal model")
        || corpus_low.contains("in vivo")
        || corpus_low.contains("wistar")
    {
        "Animal Study".into()
    } else if corpus_low.contains("in vitro")
        || corpus_low.contains("cell line")
        || corpus_low.contains("mic ")
        || corpus_low.contains("antimicrobial assay")
        || corpus_low.contains("ic50")
    {
        "Laboratory / In-Vitro Research".into()
    } else if corpus_low.contains("samhita")
        || corpus_low.contains("traditional ayurved")
        || corpus_low.contains("ayurvedic literature")
    {
        "Traditional Ayurvedic Use".into()
    } else {
        "Peer-Reviewed Literature".into()
    }
}

fn strip_simple_xml_tags(input: &str) -> String {
    let re = Regex::new(r"<[^>]+>").expect("valid");
    let stripped = re.replace_all(input, " ");
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Parse EuropePMC `/rest/search` JSON, enforcing plant+condition relevance and journal credibility weighting.
pub fn parse_europepmc_json(
    raw: &str,
    plant_terms: &[String],
    condition_terms: &[String],
    require_condition_match: bool,
    max_results: usize,
) -> Vec<PubMedArticle> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let Some(items) = val.pointer("/resultList/result").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    let p_lows: Vec<String> = plant_terms
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| s.len() >= 3)
        .collect();
    let c_lows: Vec<String> = condition_terms
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| s.len() >= 3)
        .collect();

    let mut scored: Vec<(i32, PubMedArticle)> = Vec::new();
    for item in items {
        let title = strip_simple_xml_tags(item.get("title").and_then(|v| v.as_str()).unwrap_or(""));
        if title.is_empty() {
            continue;
        }
        let abs_raw = item
            .get("abstractText")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let abs_clean = strip_simple_xml_tags(abs_raw);
        let title_low = title.to_ascii_lowercase();
        let corpus = format!("{title_low} {}", abs_clean.to_ascii_lowercase());

        // Reject unrelated plant-only papers (e.g. crop yield / unrelated chemistry) when a condition is given
        let plant_hits = p_lows
            .iter()
            .filter(|p| corpus.contains(p.as_str()))
            .count();
        if !p_lows.is_empty() && plant_hits == 0 {
            continue;
        }
        let cond_hits = c_lows
            .iter()
            .filter(|c| corpus.contains(c.as_str()))
            .count();
        if require_condition_match && !c_lows.is_empty() && cond_hits == 0 {
            continue;
        }

        let pmid = item
            .get("pmid")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let pmcid = item
            .get("pmcid")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let doi = item
            .get("doi")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let authors = item
            .get("authorString")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .trim_end_matches('.')
            .to_string();

        let url = if !pmid.is_empty() {
            format!("https://pubmed.ncbi.nlm.nih.gov/{pmid}/")
        } else if !pmcid.is_empty() {
            format!("https://europepmc.org/article/PMC/{pmcid}")
        } else if !doi.is_empty() {
            format!("https://doi.org/{doi}")
        } else {
            continue;
        };

        let journal = item
            .pointer("/journalInfo/journal/title")
            .or_else(|| item.get("journalTitle"))
            .and_then(|v| v.as_str())
            .unwrap_or("Peer-Reviewed Biomedical Literature")
            .trim()
            .to_string();
        let pubdate = item
            .get("pubYear")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();

        let pub_types: Vec<String> = item
            .pointer("/pubTypeList/pubType")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_ascii_lowercase()))
                    .collect()
            })
            .unwrap_or_default();
        let study_type = if pub_types
            .iter()
            .any(|t| t.contains("systematic review") || t.contains("meta-analysis"))
            || title_low.contains("systematic review")
            || title_low.contains("meta-analysis")
        {
            "Systematic Review / Meta-Analysis".to_string()
        } else if pub_types
            .iter()
            .any(|t| t.contains("randomized") || t.contains("clinical trial"))
            || corpus.contains("randomized controlled trial")
            || corpus.contains("clinical trial")
        {
            "Clinical Trial / Study".to_string()
        } else if pub_types.iter().any(|t| t.contains("review")) {
            "Review Article".to_string()
        } else {
            "Peer-Reviewed Research".to_string()
        };

        let j_low = journal.to_ascii_lowercase();
        let mut score = (plant_hits as i32 * 4) + (cond_hits as i32 * 5);
        if p_lows.iter().any(|p| title_low.contains(p.as_str())) {
            score += 4;
        }
        if c_lows.iter().any(|c| title_low.contains(c.as_str())) {
            score += 5;
        }
        if j_low.contains("ayurved")
            || j_low.contains("ayu")
            || j_low.contains("ethnopharmacol")
            || j_low.contains("dermatol")
            || j_low.contains("integr")
            || j_low.contains("phytother")
            || j_low.contains("traditional")
        {
            score += 4;
        }
        if study_type.starts_with("Systematic Review") || study_type.starts_with("Clinical Trial") {
            score += 4;
        }

        let abstract_snippet = if abs_clean.chars().count() > 360 {
            let clip: String = abs_clean.chars().take(357).collect();
            format!("{clip}...")
        } else {
            abs_clean
        };

        let relevance_note = if !c_lows.is_empty() && !p_lows.is_empty() {
            format!("Matches plant + condition literature ({study_type})")
        } else if !c_lows.is_empty() {
            format!("Condition-relevant plant research ({study_type})")
        } else {
            format!("Botanical/Ayurvedic literature ({study_type})")
        };

        let evidence_tier = classify_evidence_tier(&study_type, &corpus);

        scored.push((
            score,
            PubMedArticle {
                pmid: if !pmid.is_empty() {
                    pmid
                } else if !pmcid.is_empty() {
                    pmcid
                } else {
                    doi.clone()
                },
                title,
                authors,
                doi,
                journal,
                pubdate,
                url,
                abstract_snippet,
                study_type,
                evidence_tier,
                relevance_note,
            },
        ));
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored
        .into_iter()
        .take(max_results)
        .map(|(_, a)| a)
        .collect()
}

pub fn parse_ddg_html(html_str: &str, max_results: usize) -> Vec<SearchResultItem> {
    let doc = Html::parse_document(html_str);
    let Ok(res_sel) = Selector::parse(".result") else {
        return Vec::new();
    };
    let Ok(link_sel) = Selector::parse("a.result__a") else {
        return Vec::new();
    };
    let Ok(snip_sel) = Selector::parse(".result__snippet") else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for block in doc.select(&res_sel) {
        let Some(link_el) = block.select(&link_sel).next() else {
            continue;
        };
        let title = link_el
            .text()
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_string();
        let raw_href = link_el.value().attr("href").unwrap_or("");
        let Some(href) = extract_ddg_target_url(raw_href) else {
            continue;
        };
        if title.is_empty() {
            continue;
        }
        let snippet = block
            .select(&snip_sel)
            .next()
            .map(|el| el.text().collect::<Vec<_>>().join(" ").trim().to_string())
            .unwrap_or_default();
        let domain = Url::parse(&href)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
            .unwrap_or_default();
        out.push(SearchResultItem {
            title,
            url: href,
            domain,
            source_type: "public_web_search".into(),
            snippet,
        });
        if out.len() >= max_results {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_europepmc_filters_unrelated_papers_and_ranks_relevant() {
        let sample = serde_json::json!({
            "resultList": {
                "result": [
                    {
                        "pmid": "11111111",
                        "title": "Agricultural fertilizer yield of Ocimum tenuiflorum crops",
                        "journalInfo": {"journal": {"title": "Agronomy Today"}},
                        "pubYear": "2023",
                        "abstractText": "Nitrogen soil fertilizer increased leaf biomass."
                    },
                    {
                        "pmid": "22222222",
                        "title": "Randomized controlled clinical trial of Azadirachta indica extract in acne vulgaris",
                        "journalInfo": {"journal": {"title": "Journal of Ayurveda and Integrative Medicine"}},
                        "pubYear": "2024",
                        "pubTypeList": {"pubType": ["Clinical Trial", "Journal Article"]},
                        "abstractText": "Patients with facial <i>acne</i> showed inflammatory lesion reduction with topical Azadirachta indica."
                    }
                ]
            }
        })
        .to_string();

        let filtered = parse_europepmc_json(
            &sample,
            &["Azadirachta indica".into(), "Ocimum tenuiflorum".into()],
            &["acne".into()],
            true,
            5,
        );
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].pmid, "22222222");
        assert_eq!(filtered[0].study_type, "Clinical Trial / Study");
        assert!(filtered[0].abstract_snippet.contains("facial acne"));
        assert!(!filtered[0].abstract_snippet.contains("<i>"));
    }
}
