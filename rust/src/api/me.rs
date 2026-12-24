use crate::http::{Method, Request};
use crate::limits::{self, TextLimit, filled, page};
use crate::paged::Batch;
use crate::*;
use serde_json::{Map, Value, json};

/// Your profile, friends, favorites, blocks, relationships. From [`Client::me`]. Needs a session.
#[derive(Debug, Clone, Copy)]
pub struct MyAccount<'a>(pub(crate) &'a Client);

/// Changes to your profile. Only what you set is sent.
///
/// ```
/// use spaceten_api::{Policy, ProfileUpdate};
/// let up = ProfileUpdate::new().mood("sleepy").status("building things").comment_policy(Policy::Friends);
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileUpdate {
    set: Map<String, Value>,
}

macro_rules! texts {
    ($($(#[$m:meta])* $f:ident: $limit:expr),* $(,)?) => {
        impl ProfileUpdate {
            $($(#[$m])* pub fn $f(self, s: &str) -> Self { self.put(stringify!($f), s) })*
        }

        /// Text fields and what they may hold.
        const TEXTS: &[(&str, Option<TextLimit>)] = &[$((stringify!($f), $limit)),*];
    };
}

texts! {
    /// The theme: html and css.
    html_css_code: Some(limits::PROFILE_CODE),
    /// About me, html.
    about: Some(limits::PROFILE_BLURB),
    /// Who I'd like to meet, html.
    meet: Some(limits::PROFILE_BLURB),
    /// Interests, html.
    interests_general: Some(limits::PROFILE_INTEREST),
    /// Music, html.
    interests_music: Some(limits::PROFILE_INTEREST),
    /// Movies, html.
    interests_movies: Some(limits::PROFILE_INTEREST),
    /// Tv, html.
    interests_television: Some(limits::PROFILE_INTEREST),
    /// Books, html.
    interests_books: Some(limits::PROFILE_INTEREST),
    /// Heroes, html.
    interests_heroes: Some(limits::PROFILE_INTEREST),
    /// The line under your name.
    identity_label: None,
    /// What you're up to.
    status: Some(limits::STATUS),
    /// Your mood.
    mood: Some(limits::MOOD),
    /// A few words about you.
    intro: Some(limits::INTRO),
}

impl ProfileUpdate {
    /// Nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    fn put(mut self, k: &str, v: impl Into<Value>) -> Self {
        self.set.insert(k.to_owned(), v.into());
        self
    }

    /// A new photo, an id from [`Media::upload`].
    pub fn avatar(self, id: &MediaId) -> Self {
        self.put("avatar_id", id.as_str())
    }

    /// No photo.
    pub fn remove_avatar(self) -> Self {
        self.put("avatar_id", Value::Null)
    }

    /// Only friends see the content.
    pub fn private(self, on: bool) -> Self {
        self.put("private", on)
    }

    /// Ask visitors before showing the profile.
    pub fn sensitive_content(self, on: bool) -> Self {
        self.put("sensitive_content", on)
    }

    /// Others see when you're online.
    pub fn show_presence(self, on: bool) -> Self {
        self.put("show_presence", on)
    }

    /// Who may comment on your profile.
    pub fn comment_policy(self, p: Policy) -> Self {
        self.put("comment_policy", p.as_str())
    }

    /// Who may write to you.
    pub fn message_policy(self, p: Policy) -> Self {
        self.put("message_policy", p.as_str())
    }

    fn check(&self) -> Result<()> {
        for (name, limit) in TEXTS {
            if let (Some(l), Some(Value::String(s))) = (limit, self.set.get(*name)) {
                l.check(name, s)?;
            }
        }
        Ok(())
    }
}

/// A link for your profile.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NewLink {
    /// What it's called.
    pub label: String,
    /// Where it goes, `http://` or `https://`.
    pub url: String,
}

/// Whose friend requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Direction {
    /// Sent to you.
    Incoming,
    /// Sent by you.
    Outgoing,
}

impl MyAccount<'_> {
    fn act(&self, m: Method, template: &str, id: &str) -> Result<()> {
        self.0.done(Request::to(m, template, &[id])?)
    }

    /// Changes your profile and gives back the new one. *Source: in use.*
    pub fn update_profile(&self, up: &ProfileUpdate) -> Result<Profile> {
        if up.set.is_empty() {
            return Err(Error::invalid("profile", "nothing to change"));
        }
        self.0.check(|| up.check())?;
        self.0.json(Request::to(Method::Patch, "/me/profile", &[])?.body(up.set.clone().into()))
    }

    /// Replaces all your links. To add one, read the old ones from your profile first. *Source: site code.*
    pub fn set_links(&self, links: &[NewLink]) -> Result<()> {
        self.0.check(|| {
            for l in links {
                filled("label", &l.label)?;
                let url = l.url.to_ascii_lowercase();
                if !url.starts_with("https://") && !url.starts_with("http://") {
                    return Err(Error::invalid("url", "expected http:// or https://"));
                }
            }
            Ok(())
        })?;
        self.0.done(Request::to(Method::Put, "/me/links", &[])?.body(json!({ "links": links })))
    }

    /// Removes one link. *Source: site code.*
    pub fn remove_link(&self, id: &LinkId) -> Result<()> {
        self.act(Method::Delete, "/me/links/{}", id.as_str())
    }

    /// Adds an uploaded picture to your theme's set, up to 12. It's then visible to whoever sees your profile and
    /// has the address `/api/v1/media/<id>`. *Source: site code.*
    pub fn add_theme_picture(&self, id: &MediaId) -> Result<()> {
        self.act(Method::Put, "/me/profile/theme-media/{}", id.as_str())
    }

    /// Takes a picture out of your theme's set. *Source: site code.*
    pub fn remove_theme_picture(&self, id: &MediaId) -> Result<()> {
        self.act(Method::Delete, "/me/profile/theme-media/{}", id.as_str())
    }

    /// Friend requests, a page of them. *Source: live.*
    pub fn friend_requests(&self, d: Direction, n: u32) -> Result<FriendRequests> {
        self.0.check(|| page(n))?;
        let d = match d {
            Direction::Incoming => "incoming",
            Direction::Outgoing => "outgoing",
        };
        self.0.json(Request::get("/me/requests", &[])?.query("direction", d).query("page", n))
    }

    /// All friend requests, page by page.
    pub fn friend_requests_iter(&self, d: Direction) -> Paged<FriendRequest> {
        let (site, mut n) = (self.0.clone(), 1);
        Paged::new(
            |r: &FriendRequest| r.id.as_str(),
            move || {
                let p = site.me().friend_requests(d, n)?;
                n += 1;
                Ok(Batch { more: p.has_more, items: p.items })
            },
        )
    }

    /// Asks someone to be friends, or says yes if they asked first. *Source: in use.*
    pub fn add_friend(&self, who: &UserId) -> Result<()> {
        self.act(Method::Put, "/me/friends/{}", who.as_str())
    }

    /// Takes back your request, turns down theirs, or ends the friendship, whichever there is. *Source: in use.*
    pub fn remove_friend(&self, who: &UserId) -> Result<()> {
        self.act(Method::Delete, "/me/friends/{}", who.as_str())
    }

    /// People in your favorites. *Source: live, but only an empty list was seen.*
    pub fn favorites(&self) -> Result<Vec<Person>> {
        self.0.json(Request::get("/me/favorites", &[])?)
    }

    /// Adds someone to your favorites. They'll see your posts for favorites. *Source: in use.*
    pub fn add_favorite(&self, who: &UserId) -> Result<()> {
        self.act(Method::Put, "/me/favorites/{}", who.as_str())
    }

    /// Takes someone out of your favorites. *Source: in use.*
    pub fn remove_favorite(&self, who: &UserId) -> Result<()> {
        self.act(Method::Delete, "/me/favorites/{}", who.as_str())
    }

    /// People you've blocked. Their photos come from [`Media::blocked_avatar`].
    /// *Source: live, but only an empty list was seen.*
    pub fn blocks(&self) -> Result<Vec<Person>> {
        self.0.json(Request::get("/me/blocks", &[])?)
    }

    /// Blocks someone: no messages, no requests, nothing. *Source: in use.*
    pub fn block(&self, who: &UserId) -> Result<()> {
        self.act(Method::Put, "/me/blocks/{}", who.as_str())
    }

    /// Unblocks them. *Source: site code.*
    pub fn unblock(&self, who: &UserId) -> Result<()> {
        self.act(Method::Delete, "/me/blocks/{}", who.as_str())
    }

    /// Your relationship roles, pending ones too. *Source: live, but only an empty list was seen.*
    pub fn relationships(&self) -> Result<Vec<Relationship>> {
        self.0.json(Request::get("/me/relationships", &[])?)
    }

    /// Asks someone for a role. The site offers `Partner`, `Close bond`, `Rival`, `Mentor`, `Creator/Supporter`
    /// and `Collaborator`, your own word can have up to 35 characters. *Source: site code.*
    pub fn request_relationship(&self, who: &UserId, label: &str) -> Result<()> {
        self.0.check(|| {
            filled("label", label)?;
            limits::RELATIONSHIP.check("label", label)
        })?;
        let body = json!({ "user_id": who.as_str(), "label": label });
        self.0.done(Request::to(Method::Post, "/me/relationships", &[])?.body(body))
    }

    /// Says yes to a role. *Source: site code.*
    pub fn accept_relationship(&self, id: &RelationshipId) -> Result<()> {
        self.act(Method::Put, "/me/relationships/{}", id.as_str())
    }

    /// Turns down, takes back or ends a role, for both of you. *Source: site code.*
    pub fn end_relationship(&self, id: &RelationshipId) -> Result<()> {
        self.act(Method::Delete, "/me/relationships/{}", id.as_str())
    }
}
