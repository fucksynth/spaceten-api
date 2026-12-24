use crate::http::{Method, Request};
use crate::limits::{self, ENTRIES_PAGE, filled, page, pictures};
use crate::paged::Batch;
use crate::*;
use serde_json::{Value, json};

/// Posts of every kind: blogs, bulletins, the forum, layouts. From [`Client::entries`].
/// Reading works without a session, except for the lists that are about you.
#[derive(Debug, Clone, Copy)]
pub struct Entries<'a>(pub(crate) &'a Client);

/// Which posts to list.
///
/// ```
/// use spaceten_api::{EntriesQuery, EntryKind};
/// let top_dark_layouts = EntriesQuery::new(EntryKind::Layout).popular().tag("dark");
/// ```
#[derive(Debug, Clone)]
pub struct EntriesQuery {
    kind: EntryKind,
    popular: bool,
    full: bool,
    page: u32,
    author: Option<UserId>,
    category: Option<CategoryId>,
    tag: Option<String>,
    mark: Option<Mark>,
    closed: bool,
    subscribed: bool,
    friends: bool,
}

impl EntriesQuery {
    /// Posts of one kind, newest first, the first page.
    pub fn new(kind: EntryKind) -> Self {
        EntriesQuery {
            kind,
            popular: false,
            full: false,
            page: 1,
            author: None,
            category: None,
            tag: None,
            mark: None,
            closed: false,
            subscribed: false,
            friends: false,
        }
    }

    /// Best first.
    pub fn popular(mut self) -> Self {
        self.popular = true;
        self
    }

    /// With whole texts instead of previews. Heavy, the site itself never does it.
    pub fn full(mut self) -> Self {
        self.full = true;
        self
    }

    /// Which page, from 1 to 1000. A page is always 20 posts.
    pub fn page(mut self, n: u32) -> Self {
        self.page = n;
        self
    }

    /// Only by this person.
    pub fn author(mut self, who: &UserId) -> Self {
        self.author = Some(who.clone());
        self
    }

    /// Only in this section.
    pub fn category(mut self, id: &CategoryId) -> Self {
        self.category = Some(id.clone());
        self
    }

    /// Only with this tag, for layouts.
    pub fn tag(mut self, tag: &str) -> Self {
        self.tag = Some(tag.to_owned());
        self
    }

    /// Only what you marked. Needs a session.
    pub fn marked(mut self, m: Mark) -> Self {
        self.mark = Some(m);
        self
    }

    /// Only closed forum topics.
    pub fn closed(mut self) -> Self {
        self.closed = true;
        self
    }

    /// Only blogs you follow. Needs a session.
    pub fn subscribed(mut self) -> Self {
        self.subscribed = true;
        self
    }

    /// Only bulletins of your friends. Needs a session.
    pub fn friends(mut self) -> Self {
        self.friends = true;
        self
    }
}

/// How long a bulletin stays up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lifespan {
    /// One day.
    Day = 1,
    /// Five days.
    FiveDays = 5,
    /// Ten days, what the site picks for you.
    #[default]
    TenDays = 10,
}

/// A post being written, new or an edit of an old one.
///
/// ```
/// use spaceten_api::{Draft, Lifespan, Visibility};
/// let d = Draft::bulletin("movie night", "friday at 8, my place").visibility(Visibility::Friends).lifespan(Lifespan::Day);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    kind: EntryKind,
    title: String,
    body: String,
    visibility: Visibility,
    allow_comments: Option<bool>,
    theme_css: Option<String>,
    category: Option<CategoryId>,
    lifespan: Option<Lifespan>,
    media: Option<Vec<MediaId>>,
    tags: Option<Vec<String>>,
}

impl Draft {
    fn new(kind: EntryKind, title: &str, body: &str) -> Self {
        Draft {
            kind,
            title: title.to_owned(),
            body: body.to_owned(),
            visibility: Visibility::Public,
            allow_comments: None,
            theme_css: None,
            category: None,
            lifespan: None,
            media: None,
            tags: None,
        }
    }

    /// A blog entry. Html works in the text, up to 24000 characters.
    pub fn blog(title: &str, body: &str) -> Self {
        Self::new(EntryKind::Blog, title, body)
    }

    /// A bulletin, plain text up to 10000 characters.
    pub fn bulletin(title: &str, body: &str) -> Self {
        Self::new(EntryKind::Bulletin, title, body)
    }

    /// A forum topic, plain text up to 10000 characters. It always goes into a section.
    pub fn forum(category: &CategoryId, title: &str, body: &str) -> Self {
        Self::new(EntryKind::Forum, title, body).category(category)
    }

    /// A layout: code for a profile, up to 24000 characters.
    pub fn layout(title: &str, code: &str) -> Self {
        Self::new(EntryKind::Layout, title, code)
    }

    /// An edit of a post you opened with [`Entries::get`]. Posts from a list don't have their text, those are an
    /// error. Pictures stay as they are unless you set them, tags can't be changed.
    pub fn edit(e: &Entry) -> Result<Self> {
        let body =
            e.body.as_deref().ok_or_else(|| Error::invalid("body", "open the post first, lists come without it"))?;
        let mut d = Self::new(e.kind.clone(), &e.title, body).visibility(e.visibility.clone());
        if e.kind != EntryKind::Forum {
            d.allow_comments = Some(e.allow_comments);
        }
        if e.kind != EntryKind::Layout {
            d.category = e.category_id.clone();
        }
        if e.kind == EntryKind::Blog {
            d.theme_css = Some(e.theme_css.clone());
        }
        if e.kind == EntryKind::Bulletin {
            let at = |t: Option<&Timestamp>| t.and_then(Timestamp::to_system_time);
            let left =
                at(e.expires_at.as_ref()).zip(at(Some(&e.created_at))).and_then(|(b, a)| b.duration_since(a).ok());
            d.lifespan = Some(match left.map(|d| (d.as_secs() + 43_200) / 86_400) {
                Some(1) => Lifespan::Day,
                Some(5) => Lifespan::FiveDays,
                _ => Lifespan::TenDays,
            });
        }
        Ok(d)
    }

    /// Another title.
    pub fn title(mut self, s: &str) -> Self {
        self.title = s.to_owned();
        self
    }

    /// Another text.
    pub fn body(mut self, s: &str) -> Self {
        self.body = s.to_owned();
        self
    }

    /// Who can see it. Everyone if you don't say. Forum topics are always public.
    pub fn visibility(mut self, v: Visibility) -> Self {
        self.visibility = v;
        self
    }

    /// Comments on or off. On if you don't say. Not for the forum.
    pub fn allow_comments(mut self, on: bool) -> Self {
        self.allow_comments = Some(on);
        self
    }

    /// Css for the page of a blog entry, up to 16000 characters.
    pub fn theme_css(mut self, css: &str) -> Self {
        self.theme_css = Some(css.to_owned());
        self
    }

    /// The section, from [`Entries::categories`]. Not for layouts.
    pub fn category(mut self, id: &CategoryId) -> Self {
        self.category = Some(id.clone());
        self
    }

    /// How long a bulletin stays up.
    pub fn lifespan(mut self, l: Lifespan) -> Self {
        self.lifespan = Some(l);
        self
    }

    /// Pictures, ids from [`Media::upload`]. Up to 4, layouts can have more. Not for the forum. For an edit this
    /// is the whole new list.
    pub fn media(mut self, ids: impl IntoIterator<Item = MediaId>) -> Self {
        self.media = Some(ids.into_iter().collect());
        self
    }

    /// Tags of a layout, up to 12. They're put in lower case, doubles and empty ones drop out.
    pub fn tags<S: AsRef<str>>(mut self, tags: impl IntoIterator<Item = S>) -> Self {
        let mut out: Vec<String> = vec![];
        for t in tags {
            let t = t.as_ref().trim().to_lowercase();
            if !t.is_empty() && !out.contains(&t) {
                out.push(t);
            }
        }
        self.tags = Some(out);
        self
    }

    /// Does the site want a captcha to publish this. Edits never need one.
    pub fn needs_captcha(&self) -> bool {
        self.kind != EntryKind::Layout
    }

    /// Things that don't belong to this kind of post. An error is better than losing them quietly.
    fn fits(&self) -> Result<()> {
        use EntryKind::*;
        let wrong = [
            ("theme_css", self.theme_css.is_some() && self.kind != Blog),
            ("lifespan", self.lifespan.is_some() && self.kind != Bulletin),
            ("tags", self.tags.is_some() && self.kind != Layout),
            ("category", self.category.is_some() && self.kind == Layout),
            ("media", self.media.is_some() && self.kind == Forum),
            ("allow_comments", self.allow_comments.is_some() && self.kind == Forum),
        ];
        match wrong.iter().find(|w| w.1) {
            Some((field, _)) => Err(Error::invalid(field, format!("a {} post doesn't have this", self.kind))),
            None => Ok(()),
        }
    }

    fn check(&self, new: bool) -> Result<()> {
        use EntryKind::*;
        let (title, body) = match self.kind {
            Layout => (limits::LAYOUT_TITLE, limits::LAYOUT_CODE),
            Blog => (limits::TITLE, limits::BLOG_BODY),
            _ => (limits::TITLE, limits::POST_BODY),
        };
        filled("title", &self.title)?;
        title.check("title", &self.title)?;
        body.check("body", &self.body)?;
        // a picture is enough. when editing we don't know if the post has some
        let has_media = self.media.as_ref().map_or(!new, |m| !m.is_empty());
        if !(matches!(self.kind, Blog | Bulletin) && has_media) {
            filled("body", &self.body)?;
        }
        limits::BLOG_CSS.check("theme_css", self.theme_css.as_deref().unwrap_or_default())?;
        if self.kind == Forum && self.category.is_none() {
            return Err(Error::invalid("category", "a forum topic needs a section"));
        }
        if self.kind != Layout {
            pictures(self.media.as_deref().unwrap_or_default())?;
        }
        if self.tags.as_ref().is_some_and(|t| t.len() > limits::TAGS) {
            return Err(Error::invalid("tags", format!("the site takes {}", limits::TAGS)));
        }
        Ok(())
    }

    /// The same fields the site's own form sends.
    fn json(&self, new: bool) -> Value {
        use EntryKind::*;
        let mut b = json!({ "title": self.title, "body": self.body, "visibility": self.visibility });
        if self.kind != Forum {
            b["allow_comments"] = self.allow_comments.unwrap_or(true).into();
        }
        if self.kind != Layout {
            b["category_id"] = json!(self.category);
        }
        if self.kind == Blog {
            b["theme_css"] = self.theme_css.as_deref().unwrap_or_default().into();
        }
        if self.kind == Bulletin {
            b["lifespan"] = (self.lifespan.unwrap_or_default() as u8).into();
        }
        if new {
            b["kind"] = json!(self.kind);
            if self.kind == Layout {
                b["media"] = json!([]);
                b["tags"] = json!(self.tags.as_deref().unwrap_or_default());
            }
        }
        if let Some(m) = &self.media {
            b["media"] = json!(m);
        }
        b
    }
}

impl Entries<'_> {
    /// A page of posts, always 20. *Source: live.*
    pub fn list(&self, q: &EntriesQuery) -> Result<Vec<Entry>> {
        self.0.check(|| page(q.page))?;
        let r = Request::get("/entries", &[])?
            .query("kind", &q.kind)
            .flag("compact", !q.full)
            .query("page", q.page)
            .query("view", if q.popular { "popular" } else { "recent" })
            .query_opt("author", q.author.as_ref())
            .query_opt("category", q.category.as_ref())
            .query_opt("tag", q.tag.as_ref())
            .query_opt("mark", q.mark.as_ref())
            .flag("closed", q.closed)
            .flag("subscribed_only", q.subscribed)
            .flag("friends_only", q.friends);
        self.0.json(r)
    }

    /// All of them, page by page, starting with the query's page.
    ///
    /// ```no_run
    /// # fn go(site: spaceten_api::Client) -> Result<(), spaceten_api::Error> {
    /// use spaceten_api::{EntriesQuery, EntryKind};
    /// use std::time::Duration;
    /// let blogs = site.entries().iter(&EntriesQuery::new(EntryKind::Blog)).pause(Duration::from_secs(1));
    /// for e in blogs.take(50) {
    ///     println!("{}", e?.title);
    /// }
    /// # Ok(()) }
    /// ```
    pub fn iter(&self, q: &EntriesQuery) -> Paged<Entry> {
        let (site, mut q) = (self.0.clone(), q.clone());
        Paged::new(
            |e: &Entry| e.id.as_str(),
            move || {
                let items = site.entries().list(&q)?;
                let more = items.len() >= ENTRIES_PAGE && q.page < limits::LAST_PAGE;
                if more {
                    q.page += 1;
                }
                Ok(Batch { more, items })
            },
        )
    }

    /// Opens a post, with its whole text. *Source: live.*
    pub fn get(&self, id: &EntryId) -> Result<Entry> {
        self.0.json(Request::get("/entries/{}", &[id.as_str()])?)
    }

    /// Publishes a post and gives it back; the answer may be just the id.
    ///
    /// Everything but layouts needs a captcha, without one you get [`Error::CaptchaNeeded`] right away. The site
    /// also limits how many posts you can make in a while. *Source: in use.*
    pub fn create(&self, d: &Draft, captcha: Option<CaptchaAnswer>) -> Result<Entry> {
        d.fits()?;
        self.0.check(|| {
            d.check(true)?;
            match &captcha {
                None if d.needs_captcha() => {
                    Err(Error::CaptchaNeeded { detail: "publishing this needs a captcha".into() })
                }
                _ => Ok(()),
            }
        })?;
        let mut body = d.json(true);
        if let Some(c) = captcha {
            c.put(&mut body);
        }
        self.0.json(Request::to(Method::Post, "/entries", &[])?.body(body))
    }

    /// Changes your post, see [`Draft::edit`]. Blogs and bulletins only within 30 minutes after posting, see
    /// [`Entry::is_editable_at`]. *Source: site code.*
    pub fn update(&self, id: &EntryId, d: &Draft) -> Result<()> {
        d.fits()?;
        if d.kind == EntryKind::Layout && (d.tags.is_some() || d.media.is_some()) {
            return Err(Error::invalid("layout", "tags and pictures can't be changed after publishing"));
        }
        self.0.check(|| d.check(false))?;
        self.0.done(Request::to(Method::Patch, "/entries/{}", &[id.as_str()])?.body(d.json(false)))
    }

    /// Deletes your post. *Source: in use.*
    pub fn delete(&self, id: &EntryId) -> Result<()> {
        self.0.done(Request::to(Method::Delete, "/entries/{}", &[id.as_str()])?)
    }

    /// Likes a post or puts it in your favorites. *Source: in use.*
    pub fn mark(&self, id: &EntryId, m: &Mark) -> Result<()> {
        self.0.done(Request::to(Method::Put, "/entries/{}/marks/{}", &[id.as_str(), m.as_str()])?)
    }

    /// Takes the mark back. *Source: in use.*
    pub fn unmark(&self, id: &EntryId, m: &Mark) -> Result<()> {
        self.0.done(Request::to(Method::Delete, "/entries/{}/marks/{}", &[id.as_str(), m.as_str()])?)
    }

    /// Sections of the blogs, the bulletins or the forum. *Source: live.*
    pub fn categories(&self, kind: &EntryKind, include_archived: bool) -> Result<Vec<Category>> {
        self.0.json(Request::get("/categories/{}", &[kind.as_str()])?.flag("include_archived", include_archived))
    }

    /// Popular tags of layouts. *Source: live.*
    pub fn layout_tags(&self) -> Result<Vec<LayoutTag>> {
        self.0.json(Request::get("/layout-tags", &[])?)
    }
}
