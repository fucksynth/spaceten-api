//! The site's limits, from its own code (checked on 15.12.2026). The calls check them before sending, see
//! [`ClientBuilder::check_limits`](crate::ClientBuilder::check_limits).
//!
//! The site counts characters the way javascript does: an emoji is two. Lines are line breaks plus one.

use crate::{Error, MediaId, Result};

/// How long a text may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextLimit {
    /// Characters, in utf-16 units.
    pub chars: usize,
    /// Lines, if those are limited.
    pub lines: Option<usize>,
}

const fn text(chars: usize, lines: usize) -> TextLimit {
    TextLimit { chars, lines: Some(lines) }
}

const fn short(chars: usize) -> TextLimit {
    TextLimit { chars, lines: None }
}

/// `html_css_code` of a profile.
pub const PROFILE_CODE: TextLimit = text(24_000, 800);
/// `about` and `meet`.
pub const PROFILE_BLURB: TextLimit = text(6_000, 200);
/// Each of the `interests_*` fields.
pub const PROFILE_INTEREST: TextLimit = text(3_000, 120);
/// The status.
pub const STATUS: TextLimit = short(280);
/// The mood.
pub const MOOD: TextLimit = short(60);
/// The intro.
pub const INTRO: TextLimit = short(120);
/// Title of a blog entry, a bulletin or a topic.
pub const TITLE: TextLimit = short(150);
/// Title of a layout.
pub const LAYOUT_TITLE: TextLimit = short(160);
/// Code of a layout.
pub const LAYOUT_CODE: TextLimit = text(24_000, 800);
/// Text of a blog entry.
pub const BLOG_BODY: TextLimit = text(24_000, 800);
/// Css of a blog entry.
pub const BLOG_CSS: TextLimit = text(16_000, 600);
/// Text of a bulletin or a forum topic.
pub const POST_BODY: TextLimit = text(10_000, 400);
/// A comment.
pub const COMMENT: TextLimit = text(10_000, 400);
/// A chat message.
pub const MESSAGE: TextLimit = text(8_000, 400);
/// Your own word for a relationship.
pub const RELATIONSHIP: TextLimit = short(35);
/// Search words for people.
pub const PEOPLE_SEARCH: TextLimit = short(80);
/// Search words inside a conversation.
pub const CHAT_SEARCH: TextLimit = short(120);
/// Why something was removed, a sanction's reason, a moderator's note.
pub const STAFF_REASON: TextLimit = short(2_000);
/// The reason for anything about an ip address.
pub const NETWORK_REASON: TextLimit = short(1_800);
/// Pictures in a blog entry, a bulletin, a comment or a message.
pub const PICTURES: usize = 4;
/// Pictures in a profile's theme set. Not checked here, only the server knows how many you have.
pub const THEME_PICTURES: usize = 12;
/// Tags on a layout.
pub const TAGS: usize = 12;
/// Size of an upload.
pub const UPLOAD_BYTES: usize = 10 << 20;
/// Longest people page.
pub const PEOPLE_PAGE: u32 = 48;
/// Posts come in pages of this size, always.
pub const ENTRIES_PAGE: usize = 20;
/// The last page the server gives out.
pub const LAST_PAGE: u32 = 1_000;
/// Notifications to mark in one go.
pub const ACK_BATCH: usize = 100;

impl TextLimit {
    /// Checks a text against the limit.
    ///
    /// ```
    /// use spaceten_api::limits::MOOD;
    /// assert!(MOOD.check("mood", "happy").is_ok());
    /// assert!(MOOD.check("mood", &"😂".repeat(31)).is_err());
    /// ```
    pub fn check(&self, field: &'static str, text: &str) -> Result<()> {
        let chars = text.encode_utf16().count();
        if chars > self.chars {
            return Err(Error::invalid(field, format!("{chars} characters, the site takes {}", self.chars)));
        }
        match self.lines {
            Some(max) if lines(text) > max => {
                Err(Error::invalid(field, format!("{} lines, the site takes {max}", lines(text))))
            }
            _ => Ok(()),
        }
    }
}

/// `\r\n`, `\r` and `\n` each end a line.
fn lines(s: &str) -> usize {
    s.matches(['\r', '\n']).count() - s.matches("\r\n").count() + 1
}

pub(crate) fn pictures(media: &[MediaId]) -> Result<()> {
    if media.len() > PICTURES {
        return Err(Error::invalid("media", format!("{} pictures, the site takes {PICTURES}", media.len())));
    }
    Ok(())
}

pub(crate) fn page(n: u32) -> Result<()> {
    range("page", n, 1, LAST_PAGE)
}

pub(crate) fn range(field: &'static str, n: u32, min: u32, max: u32) -> Result<()> {
    if (min..=max).contains(&n) { Ok(()) } else { Err(Error::invalid(field, format!("{n}, expected {min} to {max}"))) }
}

pub(crate) fn filled(field: &'static str, s: &str) -> Result<()> {
    if s.trim().is_empty() { Err(Error::invalid(field, "empty")) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_like_the_site() {
        assert_eq!(["", "a", "a\nb", "a\r\nb\rc\n", "\n\r"].map(lines), [1, 1, 2, 4, 3]);
        let edge = "x\n".repeat(399) + "x";
        assert!(MESSAGE.check("body", &edge).is_ok());
        assert!(MESSAGE.check("body", &(edge + "\n")).is_err());
        assert!(STATUS.check("status", &"я".repeat(280)).is_ok());
        assert!(STATUS.check("status", &"я".repeat(281)).is_err());
    }
}
