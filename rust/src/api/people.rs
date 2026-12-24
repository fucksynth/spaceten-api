use crate::http::{Method, Request};
use crate::limits::{PEOPLE_PAGE, PEOPLE_SEARCH, page, range};
use crate::paged::Batch;
use crate::*;

/// Finding people and reading profiles. From [`Client::people`]. Works without a session.
///
/// Where a method takes `impl AsRef<str>`, a [`UserId`] and a username both do.
#[derive(Debug, Clone, Copy)]
pub struct People<'a>(pub(crate) &'a Client);

/// Which people to list.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub enum PeopleView {
    /// All of them.
    #[default]
    All,
    /// The newest first.
    New,
    /// Only who's on the site right now.
    Online,
}

/// What to look for.
#[derive(Debug, Clone, Default)]
pub struct PeopleQuery {
    view: PeopleView,
    q: Option<String>,
    page: Option<u32>,
    limit: Option<u32>,
}

impl PeopleQuery {
    /// Everyone, the first page.
    pub fn new() -> Self {
        Self::default()
    }

    /// Who to list.
    pub fn view(mut self, v: PeopleView) -> Self {
        self.view = v;
        self
    }

    /// Part of a nick or a name, up to 80 characters.
    pub fn search(mut self, q: &str) -> Self {
        self.q = Some(q.to_owned());
        self
    }

    /// Which page, from 1 to 1000.
    pub fn page(mut self, n: u32) -> Self {
        self.page = Some(n);
        self
    }

    /// How many on a page, up to 48. The server's own choice is 24.
    pub fn limit(mut self, n: u32) -> Self {
        self.limit = Some(n);
        self
    }
}

impl People<'_> {
    /// A page of people. *Source: live.*
    pub fn list(&self, q: &PeopleQuery) -> Result<Vec<Person>> {
        self.0.check(|| {
            page(q.page.unwrap_or(1))?;
            range("limit", q.limit.unwrap_or(1), 1, PEOPLE_PAGE)?;
            PEOPLE_SEARCH.check("q", q.q.as_deref().unwrap_or_default())
        })?;
        let view = match q.view {
            PeopleView::All => None,
            PeopleView::New => Some("new"),
            PeopleView::Online => Some("online"),
        };
        let q = Request::get("/people", &[])?
            .query_opt("view", view)
            .query_opt("q", q.q.as_deref())
            .query_opt("page", q.page)
            .query_opt("limit", q.limit);
        self.0.json(q)
    }

    /// All of them, page by page, starting with the query's page.
    pub fn iter(&self, q: &PeopleQuery) -> Paged<Person> {
        let (site, mut q) = (self.0.clone(), q.clone());
        let size = q.limit.unwrap_or(PEOPLE_PAGE);
        let mut n = q.page.unwrap_or(1);
        q.limit = Some(size);
        Paged::new(
            |p: &Person| p.id.as_str(),
            move || {
                q.page = Some(n);
                let items = site.people().list(&q)?;
                let more = items.len() >= size as usize && n < limits::LAST_PAGE;
                if more {
                    n += 1;
                }
                Ok(Batch { more, items })
            },
        )
    }

    /// Someone's profile. Doesn't count as a visit. *Source: live.*
    ///
    /// A private profile of someone who isn't your friend is an error, most likely 403 or 404.
    pub fn get(&self, who: impl AsRef<str>) -> Result<Profile> {
        self.0.json(Request::get("/people/{}", &[who.as_ref()])?)
    }

    /// The same, but it does count: their view counter goes up. Only for when a person really opened the profile.
    /// *Source: site code.*
    pub fn visit(&self, who: impl AsRef<str>) -> Result<Profile> {
        self.0.json(Request::get("/people/{}", &[who.as_ref()])?.flag("count_view", true))
    }

    /// Someone's friends, all at once. There are no pages here. *Source: live.*
    pub fn friends(&self, who: impl AsRef<str>) -> Result<Vec<Person>> {
        self.0.json(Request::get("/people/{}/friends", &[who.as_ref()])?)
    }

    /// Search in someone's friends. *Source: site code.*
    pub fn search_friends(&self, who: impl AsRef<str>, q: &str) -> Result<Vec<Person>> {
        self.0.json(Request::get("/people/{}/friends", &[who.as_ref()])?.query("q", q))
    }

    /// How many follow someone's blog, and if you do. *Source: live.*
    pub fn blog_subscription(&self, who: &UserId) -> Result<BlogSubscription> {
        self.0.json(Request::get("/people/{}/blog-subscription", &[who.as_str()])?)
    }

    /// Follow someone's blog, they get a notification. *Source: in use.*
    pub fn subscribe_to_blog(&self, who: &UserId) -> Result<()> {
        self.0.done(Request::to(Method::Put, "/people/{}/blog-subscription", &[who.as_str()])?)
    }

    /// Stop following. *Source: in use.*
    pub fn unsubscribe_from_blog(&self, who: &UserId) -> Result<()> {
        self.0.done(Request::to(Method::Delete, "/people/{}/blog-subscription", &[who.as_str()])?)
    }
}
