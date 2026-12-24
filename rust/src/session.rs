use crate::time::http_date;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::time::SystemTime;

/// What keeps you signed in: the cookie the server sets on sign-in. It's as good as a password, so store it
/// sealed (dpapi, a keychain) and never log it. `Debug` doesn't show it and there's no `Display`.
///
/// ```
/// use spaceten_api::Session;
///
/// let s = Session::from_cookie_header("name=value")?;
/// assert_eq!(s.expose_cookie_header(), "name=value");
/// assert!(!format!("{s:?}").contains("value"));
/// # Ok::<(), spaceten_api::Error>(())
/// ```
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Session {
    cookies: BTreeMap<String, String>,
}

impl Session {
    /// Takes what a `Cookie` header would carry: `name=value`, or several joined with `; `. This is also the
    /// format [`expose_cookie_header`](Self::expose_cookie_header) gives back.
    pub fn from_cookie_header(header: &str) -> Result<Self> {
        let mut cookies = BTreeMap::new();
        for part in header.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            // the message must not repeat the input, it's a secret
            let pair = part.split_once('=').map(|(k, v)| (k.trim(), v.trim())).filter(|(k, v)| good(k, v));
            let (k, v) = pair.ok_or_else(|| Error::invalid("session", "not a cookie, expected name=value"))?;
            cookies.insert(k.to_owned(), v.to_owned());
        }
        if cookies.is_empty() {
            return Err(Error::invalid("session", "empty"));
        }
        Ok(Self { cookies })
    }

    /// The secret itself, to store it. Feed it to [`from_cookie_header`](Self::from_cookie_header) later.
    pub fn expose_cookie_header(&self) -> String {
        self.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.cookies.is_empty()
    }

    /// Applies one `Set-Cookie` line. Says if anything changed.
    pub(crate) fn apply(&mut self, line: &str) -> bool {
        let mut parts = line.split(';');
        let Some((k, v)) = parts.next().and_then(|p| p.split_once('=')) else { return false };
        let (k, v) = (k.trim(), v.trim());
        if !good(k, v) {
            return false;
        }
        let (mut age, mut expires) = (None, None);
        for a in parts {
            let (name, value) = a.split_once('=').unwrap_or((a, ""));
            match name.trim().to_ascii_lowercase().as_str() {
                "max-age" => age = value.trim().parse::<i64>().ok(),
                "expires" => expires = http_date(value),
                _ => {}
            }
        }
        let old = || expires.is_some_and(|t| t <= SystemTime::now());
        if v.is_empty() || age.map_or_else(old, |a| a <= 0) {
            self.cookies.remove(k).is_some()
        } else {
            self.cookies.insert(k.to_owned(), v.to_owned()).as_deref() != Some(v)
        }
    }
}

/// Only plain visible ascii without separators, so a value can't smuggle in another header or cookie.
fn good(k: &str, v: &str) -> bool {
    let ok = |s: &str, bad: &str| s.bytes().all(|b| b.is_ascii_graphic()) && !s.contains(|c| bad.contains(c));
    !k.is_empty() && ok(k, "=;,\"") && ok(v, ";,")
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Session(<hidden>)")
    }
}

/// A string that stays out of logs: a password, a code, an e-mail. `Debug` hides it, [`expose`](Self::expose)
/// is the way to read it. Plain strings turn into it with `.into()`.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    /// The value itself.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Secret {
    fn from(s: &str) -> Self {
        Self(s.to_owned())
    }
}

impl From<String> for Secret {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<hidden>")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let s = Session::from_cookie_header(" b = 2;a=1==; ").unwrap();
        assert_eq!(s.expose_cookie_header(), "a=1==; b=2");
        assert_eq!(Session::from_cookie_header(&s.expose_cookie_header()).unwrap(), s);
    }

    #[test]
    fn bad_input_is_refused_and_not_repeated() {
        for bad in
            ["", " ; ", "topsecret", "=topsecret", "a=topsecret\r\nX-Evil: 1", "a=topsecret b", "a=topsecret\u{e9}"]
        {
            let e = Session::from_cookie_header(bad).unwrap_err();
            assert!(matches!(e, Error::Invalid { field: "session", .. }), "{bad:?}");
            assert!(!format!("{e} {e:?}").contains("topsecret"));
        }
    }

    #[test]
    fn set_cookie() {
        let mut s = Session::default();
        assert!(s.apply("sid=one; Path=/; HttpOnly; Secure; Max-Age=2592000"));
        assert!(!s.apply("sid=one; Path=/"));
        assert!(s.apply("sid=two; Expires=Wed, 09 Dec 2199 10:00:00 GMT"));
        assert_eq!(s.expose_cookie_header(), "sid=two");
        assert!(!s.apply("nonsense"));
        assert!(!s.apply("x=a b"));
        assert!(s.apply("sid=gone; Expires=Thu, 01 Jan 1970 00:00:00 GMT"));
        assert!(s.is_empty());
        s.apply("sid=x");
        // max-age wins over expires
        assert!(s.apply("sid=y; Max-Age=0; Expires=Wed, 09 Dec 2199 10:00:00 GMT") && s.is_empty());
    }

    #[test]
    fn debug_is_quiet() {
        let s = Session::from_cookie_header("sid=topsecret").unwrap();
        assert_eq!(format!("{s:?} {:?}", Secret::from("topsecret")), "Session(<hidden>) <hidden>");
    }
}
