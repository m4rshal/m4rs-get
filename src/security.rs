use anyhow::{Result, ensure};
use reqwest::Url;
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use std::{collections::HashSet, fmt};

pub fn asset_url(raw: &str) -> Result<()> {
    let url = Url::parse(raw)?;
    ensure!(clean_https(&url) && url.host_str() == Some("github.com"), "配布URLは公式GitHub Releasesに限定します");
    let segments: Vec<_> = url.path_segments().into_iter().flatten().collect();
    ensure!(segments.len() == 6 && segments[0].eq_ignore_ascii_case("m4rshal") && !segments[1].is_empty() && segments[2] == "releases" && segments[3] == "download" && !segments[4].is_empty() && !segments[5].is_empty() && url.query().is_none(), "不正な公式リリースURL");
    Ok(())
}
fn clean_https(url: &Url) -> bool {
    url.scheme() == "https" && url.port_or_known_default() == Some(443) && url.username().is_empty() && url.password().is_none() && url.fragment().is_none()
}
pub fn redirect_allowed(url: &Url) -> bool {
    clean_https(url) && matches!(url.host_str(), Some("github.com" | "release-assets.githubusercontent.com" | "objects.githubusercontent.com"))
}

struct Unique;
impl<'de> DeserializeSeed<'de> for Unique {
    type Value = ();
    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> { d.deserialize_any(self) }
}
impl<'de> Visitor<'de> for Unique {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("JSON with unique keys") }
    fn visit_map<M: MapAccess<'de>>(self, mut m: M) -> Result<(), M::Error> {
        let mut keys = HashSet::new();
        while let Some(key) = m.next_key::<String>()? {
            if !keys.insert(key) { return Err(de::Error::custom("duplicate JSON key")); }
            m.next_value_seed(Unique)?;
        }
        Ok(())
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut s: S) -> Result<(), S::Error> { while s.next_element_seed(Unique)?.is_some() {} Ok(()) }
    fn visit_bool<E: de::Error>(self, _: bool) -> Result<(), E> { Ok(()) }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<(), E> { Ok(()) }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<(), E> { Ok(()) }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<(), E> { Ok(()) }
    fn visit_str<E: de::Error>(self, _: &str) -> Result<(), E> { Ok(()) }
    fn visit_unit<E: de::Error>(self) -> Result<(), E> { Ok(()) }
}
pub fn reject_duplicates(bytes: &[u8]) -> Result<()> {
    let mut d = serde_json::Deserializer::from_slice(bytes);
    Unique.deserialize(&mut d)?;
    d.end()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_keys_rejected() {
        assert!(reject_duplicates(br#"{"x":{"a":1,"a":2}}"#).is_err());
        assert!(reject_duplicates(br#"{"x":[{"a":1},{"a":2}],"y":null}"#).is_ok());
        assert!(reject_duplicates(br#"{"a":1} {}"#).is_err());
    }
    #[test]
    fn release_url_policy() {
        assert!(asset_url("https://github.com/m4rshal/waymark/releases/download/v0.3.0/setup.exe").is_ok());
        for url in ["http://github.com/m4rshal/waymark/releases/download/v1/setup.exe","https://github.com/other/waymark/releases/download/v1/setup.exe","https://github.com.evil.test/m4rshal/waymark/releases/download/v1/setup.exe","https://user@github.com/m4rshal/waymark/releases/download/v1/setup.exe","https://github.com:8443/m4rshal/waymark/releases/download/v1/setup.exe"] { assert!(asset_url(url).is_err(), "{url}"); }
    }
    #[test]
    fn redirect_policy() {
        assert!(redirect_allowed(&Url::parse("https://release-assets.githubusercontent.com/example?token=x").unwrap()));
        assert!(!redirect_allowed(&Url::parse("https://example.com/file").unwrap()));
        assert!(!redirect_allowed(&Url::parse("http://github.com/file").unwrap()));
    }
}
