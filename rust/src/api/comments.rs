use crate::http::{Method, Request};
use crate::limits::{COMMENT, LAST_PAGE, page, pictures};
use crate::paged::Batch;
use crate::*;
use serde_json::{Value, json};

/// Comments on profiles and posts. From [`Client::comments`]. Reading works without a session.
#[derive(Debug, Clone, Copy)]
pub struct Comments<'a>(pub(crate) &'a Client);

/// What the comments are on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommentsOn {
    /// A profile, by id or username.
    Profile(String),
    /// A post of any kind.
    Entry(EntryId),
}

impl CommentsOn {
    /// A profile, by id or username.
    pub fn profile(who: impl AsRef<str>) -> Self {
        Self::Profile(who.as_ref().to_owned())
    }

    /// A post of any kind.
    pub fn entry(id: &EntryId) -> Self {
        Self::Entry(id.clone())
    }

    fn at(&self, m: Method) -> Result<Request> {
        match self {
            Self::Profile(who) => Request::to(m, "/people/{}/comments", &[who]),
            Self::Entry(id) => Request::to(m, "/entries/{}/comments", &[id.as_str()]),
        }
    }
}

/// A comment being written.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewComment {
    body: String,
    media: Vec<MediaId>,
    parent: Option<CommentId>,
}

impl NewComment {
    /// A text, up to 10000 characters and 400 lines. Can be empty if there are pictures.
    pub fn new(body: &str) -> Self {
        NewComment { body: body.to_owned(), ..Self::default() }
    }

    /// Pictures, up to 4. Ids from [`Media::upload`].
    pub fn media(mut self, ids: impl IntoIterator<Item = MediaId>) -> Self {
        self.media = ids.into_iter().collect();
        self
    }

    /// Makes it an answer to another comment.
    pub fn reply_to(mut self, id: &CommentId) -> Self {
        self.parent = Some(id.clone());
        self
    }
}

impl Comments<'_> {
    /// All comments in one flat list, whatever their number: the server ignores any limit here. Put threads together
    /// with `parent_id`. *Source: live.*
    pub fn all(&self, on: &CommentsOn) -> Result<Vec<Comment>> {
        self.0.json(on.at(Method::Get)?)
    }

    /// A page of threads, from 1 to 1000. *Source: live.*
    pub fn threads(&self, on: &CommentsOn, n: u32) -> Result<Threads> {
        self.0.check(|| page(n))?;
        self.0.json(on.at(Method::Get)?.flag("threaded", true).query("page", n))
    }

    /// The short version the site shows on a profile. *Source: site code.*
    pub fn preview(&self, on: &CommentsOn) -> Result<Threads> {
        self.0.json(on.at(Method::Get)?.flag("threaded", true).query("page", 1).flag("profile_preview", true))
    }

    /// All threads, page by page.
    pub fn threads_iter(&self, on: &CommentsOn) -> Paged<Thread> {
        let (site, on, mut n) = (self.0.clone(), on.clone(), 1);
        Paged::new(
            |t: &Thread| t.root.id.as_str(),
            move || {
                let p = site.comments().threads(&on, n)?;
                n += 1;
                Ok(Batch { more: p.has_more && n <= LAST_PAGE, items: p.threads })
            },
        )
    }

    /// One thread with a page of its answers. *Source: live.*
    pub fn thread(&self, on: &CommentsOn, root: &CommentId, n: u32) -> Result<Threads> {
        self.0.check(|| page(n))?;
        self.0.json(on.at(Method::Get)?.flag("threaded", true).query("thread_id", root).query("page", n))
    }

    /// All answers in a thread, page by page.
    pub fn replies(&self, on: &CommentsOn, root: &CommentId) -> Paged<Comment> {
        let (site, on, root, mut n) = (self.0.clone(), on.clone(), root.clone(), 1);
        Paged::new(
            |c: &Comment| c.id.as_str(),
            move || {
                let p = site.comments().thread(&on, &root, n)?;
                n += 1;
                let items = p.threads.into_iter().next().map(|t| t.replies).unwrap_or_default();
                Ok(Batch { more: p.has_more && n <= LAST_PAGE, items })
            },
        )
    }

    /// One comment, with the profile or post it's on. Needs a session. *Source: site code.*
    pub fn get(&self, id: &CommentId) -> Result<Comment> {
        self.0.json(Request::get("/comments/{}", &[id.as_str()])?)
    }

    /// Posts a comment. On the forum every one needs a captcha, elsewhere none does: without it you get
    /// [`Error::CaptchaNeeded`] from the server.
    ///
    /// Nobody wrote down what the server answers, so you get the comment only if it looks like one.
    /// *Source: in use.*
    pub fn post(&self, on: &CommentsOn, c: &NewComment, captcha: Option<CaptchaAnswer>) -> Result<Option<Comment>> {
        if c.body.trim().is_empty() && c.media.is_empty() {
            return Err(Error::invalid("body", "neither text nor a picture"));
        }
        self.0.check(|| {
            COMMENT.check("body", &c.body)?;
            pictures(&c.media)
        })?;
        let mut body = json!({ "body": c.body, "media": c.media, "parent_id": c.parent });
        if let Some(a) = captcha {
            a.put(&mut body);
        }
        self.0.maybe(on.at(Method::Post)?.body(body))
    }

    /// Changes your comment, within 30 minutes after posting. `media` is the whole new list of pictures, `None`
    /// leaves them alone. *Source: site code.*
    pub fn edit(&self, id: &CommentId, body: &str, media: Option<&[MediaId]>) -> Result<()> {
        self.0.check(|| {
            COMMENT.check("body", body)?;
            pictures(media.unwrap_or_default())
        })?;
        let mut b = json!({ "body": body });
        if let Some(m) = media {
            b["media"] = json!(m);
        }
        self.0.done(Request::to(Method::Patch, "/comments/{}", &[id.as_str()])?.body(b))
    }

    /// Deletes your comment, or someone's on your page. *Source: in use.*
    pub fn delete(&self, id: &CommentId) -> Result<()> {
        self.0.done(Request::to(Method::Delete, "/comments/{}", &[id.as_str()])?)
    }

    /// Pins a comment on your post. *Source: site code.*
    pub fn pin(&self, entry: &EntryId, id: &CommentId) -> Result<()> {
        self.0.done(Request::to(Method::Put, "/entries/{}/comments/{}/pin", &[entry.as_str(), id.as_str()])?)
    }

    /// Unpins it. *Source: site code.*
    pub fn unpin(&self, entry: &EntryId, id: &CommentId) -> Result<()> {
        self.0.done(Request::to(Method::Delete, "/entries/{}/comments/{}/pin", &[entry.as_str(), id.as_str()])?)
    }

    /// Reacts to a comment, `None` takes your reaction back. The site offers [`REACTIONS`]. *Source: in use.*
    pub fn react(&self, id: &CommentId, emoji: Option<&str>) -> Result<Reactions> {
        let body: Value = json!({ "reaction": emoji });
        self.0.json(Request::to(Method::Patch, "/comments/{}/reaction", &[id.as_str()])?.body(body))
    }
}
