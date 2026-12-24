//! The moderators' and administrators' panel.
//!
//! **Everything here is read out of the site's code and was never called.** The requests are what the site sends, the
//! answers are put together from the fields it shows. Expect surprises.

use crate::http::{Method, Request};
use crate::limits::{self, NETWORK_REASON, STAFF_REASON, TextLimit, filled, page, range};
use crate::macros::{model, open_enum};
use crate::*;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The panel. From [`Client::staff`]. The server decides what your role may do.
#[derive(Debug, Clone, Copy)]
pub struct Staff<'a>(pub(crate) &'a Client);

/// Lists with an offset move in steps of this size.
pub const STEP: u32 = 30;
/// A year, the longest restriction there is.
const YEAR_HOURS: u32 = 8_760;
/// Thirty days in minutes, the longest pin or editing window.
const MONTH_MINUTES: u32 = 43_200;

open_enum! {
    /// Kinds of sanctions.
    pub enum SanctionKind {
        /// Out for good.
        Ban = "ban",
        /// Out until someone looks into it.
        Freeze = "freeze",
        /// Out for a while.
        Temporary = "temporary",
        /// No blog entries for a while.
        Blog = "blog",
        /// No bulletins for a while.
        Bulletin = "bulletin",
        /// No comments for a while.
        Comment = "comment",
        /// No forum topics for a while.
        Forum = "forum",
        /// No layouts for a while.
        Layout = "layout",
        /// No new photo for a while.
        Avatar = "avatar",
    }

    /// Which sanctions to list.
    pub enum SanctionStatus {
        /// In force.
        Active = "active",
        /// Ran out.
        Expired = "expired",
        /// Lifted early.
        Revoked = "revoked",
        /// Every one.
        All = "all",
    }

    /// Which accounts to list.
    pub enum UserFilter {
        /// Every one.
        All = "all",
        /// With a check mark.
        Verified = "verified",
        /// Locked out.
        Suspended = "suspended",
    }

    /// Two piles of cases.
    pub enum ReportQueue {
        /// Reports.
        Moderation = "moderation",
        /// Support tickets.
        Support = "support",
    }

    /// What an api application may read.
    pub enum AppScope {
        /// Public profiles.
        PeopleRead = "people:read",
        /// Public posts.
        EntriesRead = "entries:read",
    }
}

model! {
    /// The numbers on the first page.
    pub struct Stats {
        /// `total`, `new_day`, `verified`, `suspended`.
        accounts: BTreeMap<String, i64>,
        /// People online: `now` (5 minutes), `hour`, `day`.
        activity: BTreeMap<String, i64>,
        /// `bulletins`, `bulletins_day`, `blogs`, `forum_topics`, `layouts`.
        entries: BTreeMap<String, i64>,
        /// `total`, `new_day`.
        comments: BTreeMap<String, i64>,
        /// `open`, `new_day`, `closed`, `support_open`.
        reports: BTreeMap<String, i64>,
        /// When they were counted.
        measured_at: Option<Timestamp>,
    }

    /// One day, in utc.
    pub struct DayStats(day: String = "`2026-12-15`.") {
        /// New accounts.
        accounts: i64,
        /// Published posts.
        posts: i64,
        /// Comments.
        comments: i64,
        /// Reports.
        reports: i64,
        /// Support tickets.
        tickets: i64,
    }

    /// An account as the staff sees it.
    pub struct StaffUser(id: UserId = "Who it is.") {
        /// Their nick.
        username: String,
        /// Their name.
        display_name: String,
        /// What they may do.
        role: Role,
        /// Has a check mark.
        verified: bool,
        /// What for.
        verification_reason: Option<String>,
        /// Has a supporter's badge.
        support_badge: bool,
        /// When they joined.
        created_at: Option<Timestamp>,
        /// Locked out.
        disabled: bool,
        /// How exactly.
        block_kind: Option<SanctionKind>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }

    /// A sanction.
    pub struct Sanction(id: SanctionId = "For lifting it.") {
        /// Whose.
        account_id: Option<UserId>,
        /// What kind.
        kind: SanctionKind,
        /// Why, the person sees this.
        reason: String,
        /// Until when. `None` means for good or until lifted.
        expires_at: Option<Timestamp>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }

    /// A report or a support ticket with everything around it.
    pub struct Case(id: ReportId = "The case.") {
        /// Where it stands.
        status: ReportStatus,
        /// What it's about.
        category: ReportCategory,
        /// In their words.
        reason: String,
        /// When it came in.
        created_at: Timestamp,
        /// When it should be looked at.
        review_by: Option<Timestamp>,
        /// Nick of who sent it, `None` for a guest.
        reporter: Option<String>,
        /// Their id.
        reporter_id: Option<UserId>,
        /// Their name.
        reporter_name: Option<String>,
        /// Where to write back.
        contact_email: Option<Secret>,
        /// Their full name.
        full_name: Option<Secret>,
        /// Their country.
        country: Option<String>,
        /// They stated it's true.
        good_faith: bool,
        /// Address of what was reported.
        content_url: Option<String>,
        /// An earlier case.
        related_case_id: Option<String>,
        /// What kind of thing was reported.
        target_kind: Option<String>,
        /// Whose it is.
        target_account_id: Option<UserId>,
        /// Their nick.
        target_username: Option<String>,
        /// Their name.
        target_name: Option<String>,
        /// Their role.
        target_role: Option<Role>,
        /// The reported photo.
        target_avatar_id: Option<MediaId>,
        /// Title of the reported post.
        target_title: Option<String>,
        /// A bit of its text.
        target_excerpt: Option<String>,
        /// When it was decided.
        decided_at: Option<Timestamp>,
        /// By whom.
        decided_by: Option<String>,
        /// What they wrote back.
        decision_note: Option<String>,
        /// The content is gone.
        content_removed: bool,
        /// Why.
        removal_reason: Option<String>,
        /// What the author got for it.
        sanctions: Vec<Sanction>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }

    /// An address many accounts signed in from.
    pub struct Network(ip: String = "The address.") {
        /// How many accounts.
        matching_count: i64,
        /// When it was noticed.
        flagged_at: Option<Timestamp>,
        /// Nobody can sign in from it.
        blocked: bool,
        /// Waiting for someone to look.
        pending: bool,
    }

    /// Everything about one address.
    pub struct NetworkDetails(ip: String = "The address.") {
        /// Accounts that signed in from it.
        accounts: Vec<StaffUser>,
        /// Group sanctions.
        batches: Vec<NetworkBatch>,
        /// Set if it's blocked.
        block: Option<NetworkBlock>,
        /// Set if someone looked at it.
        review: Option<NetworkReview>,
    }

    /// A blocked address.
    pub struct NetworkBlock {
        /// Since when.
        blocked_at: Timestamp,
        /// Why.
        reason: String,
    }

    /// What was decided about an address.
    pub struct NetworkReview {
        /// Automatic bans skip it.
        auto_exempt: bool,
    }

    /// A sanction for everybody behind one address.
    pub struct NetworkBatch(id: BatchId = "For lifting it.") {
        /// What kind.
        kind: SanctionKind,
        /// Why.
        reason: String,
        /// When.
        created_at: Timestamp,
        /// How many are still under it.
        active: i64,
        /// When it was lifted.
        lifted_at: Option<Timestamp>,
    }

    /// An address one account signed in from.
    pub struct UserNetwork(ip: String = "The address.") {
        /// The first time.
        first_seen: Timestamp,
        /// The last time.
        last_seen: Timestamp,
        /// With what.
        client_type: String,
    }

    /// One sign-in of an account.
    pub struct UserNetworkSession {
        /// From where.
        ip: String,
        /// With what.
        client_type: String,
        /// The browser or program.
        device: Option<String>,
        /// When.
        created_at: Timestamp,
        /// When it ended early.
        revoked_at: Option<Timestamp>,
    }

    /// At most `max_count` posts in `window_minutes`, per account.
    pub struct PublicationLimit {
        /// How many.
        max_count: u32,
        /// In how many minutes, 1 to 1440.
        window_minutes: u32,
    }

    /// A pinned post.
    pub struct Pin(id: EntryId = "The post.") {
        /// What it is.
        kind: EntryKind,
        /// Its title.
        title: String,
        /// Until when.
        pinned_until: Option<Timestamp>,
    }

    /// A section with its place in the list.
    pub struct StaffCategory(id: CategoryId = "The section.") {
        /// Its name in addresses.
        slug: String,
        /// Its name.
        name: String,
        /// What it's for.
        description: String,
        /// The heading it's listed under.
        group_name: String,
        /// Place of the group, lower comes first.
        group_order: u32,
        /// Place in the group, lower comes first.
        display_order: u32,
        /// Closed for new posts.
        archived: bool,
    }

    /// A registered api application.
    pub struct App(id: AppId = "The application.") {
        /// Its name.
        name: String,
        /// What it's for.
        description: String,
        /// It has an icon, see [`Staff::app_icon`].
        icon_id: Option<MediaId>,
        /// Addresses its key works from, empty means any.
        allowed_networks: Vec<String>,
        /// What it may read.
        scopes: Vec<AppScope>,
        /// When the key was last changed.
        rotated_at: Option<Timestamp>,
        /// Set if the key doesn't work anymore.
        revoked_at: Option<Timestamp>,
    }

    /// A page of applications.
    pub struct Apps {
        /// The applications.
        items: Vec<App>,
        /// There's another page.
        has_more: bool,
    }

    /// A new key. The server shows it this once.
    pub struct AppKey(key: Secret = "The key.") {
        /// Which application.
        name: String,
    }
}

/// A sanction to hand out.
#[derive(Debug, Clone, PartialEq)]
pub struct NewSanction {
    /// What kind.
    pub kind: SanctionKind,
    /// Why, the person sees this.
    pub reason: String,
    /// For how long, 1 to 8760. `None` for a ban and a freeze, required for everything else.
    pub hours: Option<u32>,
}

impl NewSanction {
    fn check(&self, limit: TextLimit) -> Result<()> {
        filled("reason", &self.reason)?;
        limit.check("reason", &self.reason)?;
        let open_ended = matches!(self.kind, SanctionKind::Ban | SanctionKind::Freeze);
        match self.hours {
            Some(_) if open_ended => Err(Error::invalid("hours", "a ban or a freeze has no end")),
            None if !open_ended => Err(Error::invalid("hours", "this kind needs a duration")),
            Some(h) => range("hours", h, 1, YEAR_HOURS),
            None => Ok(()),
        }
    }

    fn json(&self) -> Value {
        json!({ "kind": self.kind, "reason": self.reason, "duration_hours": self.hours })
    }
}

/// How to close a case.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Verdict {
    /// The answer to whoever reported it, always needed.
    pub note: String,
    /// Sanctions for the author.
    pub sanctions: Vec<NewSanction>,
    /// Set to remove the content, with the reason its author will see.
    pub remove_content: Option<String>,
}

/// A change of one restriction.
#[derive(Debug, Clone, PartialEq)]
pub struct PermissionChange {
    /// What's restricted: a kind of post, comments or the photo.
    pub kind: SanctionKind,
    /// The restriction you saw in force, `None` if there was none. If that has changed meanwhile, you get a 409.
    pub expected: Option<SanctionId>,
    /// For how long from now, 1 to 8760. `None` lifts it.
    pub hours: Option<u32>,
}

/// Which cases to list.
#[derive(Debug, Clone)]
pub struct CaseQuery {
    /// Reports or tickets.
    pub queue: ReportQueue,
    /// `None` means all.
    pub status: Option<ReportStatus>,
    /// Kind of the reported thing, like `comment`. `None` means all.
    pub target: Option<String>,
    /// Search words, up to 120 characters.
    pub q: String,
    /// How many to skip, in steps of [`STEP`].
    pub offset: u32,
}

impl CaseQuery {
    /// Open cases of one pile.
    pub fn open(queue: ReportQueue) -> Self {
        CaseQuery { queue, status: Some(ReportStatus::Open), target: None, q: String::new(), offset: 0 }
    }
}

/// A section to make or to change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CategoryEdit {
    /// Its name, up to 100 characters.
    pub name: String,
    /// The heading it's listed under, up to 100 characters.
    pub group_name: String,
    /// What it's for, up to 1000 characters.
    pub description: String,
    /// Place of the group, 0 to 10000. Goes for every section in it.
    pub group_order: u32,
    /// Place in the group, 0 to 10000.
    pub display_order: u32,
    /// No new posts, the old ones stay.
    pub archived: bool,
}

/// An api application to register or to change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppEdit {
    /// Its name, up to 80 characters.
    pub name: String,
    /// What it's for, up to 600 characters and 12 lines.
    pub description: String,
    /// Addresses or cidr ranges its key works from. Empty means any.
    pub allowed_networks: Vec<String>,
    /// What it may read, at least one.
    pub scopes: Vec<AppScope>,
    /// `None` leaves the icon alone, `Some(None)` takes it away.
    pub icon: Option<Option<MediaId>>,
}

const NAME_100: TextLimit = TextLimit { chars: 100, lines: None };
const DESCRIPTION: TextLimit = TextLimit { chars: 1_000, lines: None };
const APP_NAME: TextLimit = TextLimit { chars: 80, lines: None };
const APP_ABOUT: TextLimit = TextLimit { chars: 600, lines: Some(12) };
const CASE_SEARCH: TextLimit = TextLimit { chars: 120, lines: None };
const CHECK_MARK: TextLimit = TextLimit { chars: 160, lines: None };
const SLUG: TextLimit = TextLimit { chars: 64, lines: None };

fn required(field: &'static str, s: &str, l: TextLimit) -> Result<()> {
    filled(field, s)?;
    l.check(field, s)
}

impl Staff<'_> {
    fn act(&self, m: Method, path: &str, ids: &[&str], body: Option<Value>) -> Result<()> {
        let r = Request::to(m, path, ids)?;
        self.0.done(match body {
            Some(b) => r.body(b),
            None => r,
        })
    }

    /// Removes someone's post. Its author sees the reason.
    pub fn remove_entry(&self, id: &EntryId, reason: &str) -> Result<()> {
        self.0.check(|| required("reason", reason, STAFF_REASON))?;
        self.act(Method::Delete, "/entries/{}", &[id.as_str()], Some(json!({ "reason": reason })))
    }

    /// Removes someone's comment. Its author sees the reason.
    pub fn remove_comment(&self, id: &CommentId, reason: &str) -> Result<()> {
        self.0.check(|| required("reason", reason, STAFF_REASON))?;
        self.act(Method::Delete, "/comments/{}", &[id.as_str()], Some(json!({ "reason": reason })))
    }

    /// The numbers on the first page.
    pub fn stats(&self) -> Result<Stats> {
        self.0.json(Request::get("/staff/stats", &[])?)
    }

    /// Day by day. The site offers 7, 14 and 30 days.
    pub fn activity(&self, days: u32) -> Result<Vec<DayStats>> {
        self.0.json(Request::get("/staff/stats/activity", &[])?.query("days", days))
    }

    /// Accounts, by nick or name.
    pub fn users(&self, q: &str, filter: &UserFilter, n: u32) -> Result<Vec<StaffUser>> {
        self.0.check(|| {
            limits::PEOPLE_SEARCH.check("q", q)?;
            range("page", n, 1, 10_000)
        })?;
        self.0.json(Request::get("/staff/users", &[])?.query("q", q).query("status", filter).query("page", n))
    }

    /// Gives someone another role.
    pub fn set_role(&self, who: &UserId, role: &Role) -> Result<()> {
        self.act(Method::Patch, "/staff/users/{}/role", &[who.as_str()], Some(json!({ "role": role })))
    }

    /// Gives or takes a check mark. The reason is shown with it, up to 160 characters.
    pub fn set_verified(&self, who: &UserId, verified: bool, reason: &str) -> Result<()> {
        self.0.check(|| CHECK_MARK.check("reason", reason))?;
        let body = json!({ "verified": verified, "reason": reason });
        self.act(Method::Patch, "/staff/users/{}/verification", &[who.as_str()], Some(body))
    }

    /// Gives or takes a supporter's badge.
    pub fn set_support_badge(&self, who: &UserId, on: bool) -> Result<()> {
        let body = json!({ "support_badge": on });
        self.act(Method::Patch, "/staff/users/{}/support-badge", &[who.as_str()], Some(body))
    }

    /// Reports or tickets. Gives up to 31: if there are more than [`STEP`], there's another page.
    pub fn cases(&self, q: &CaseQuery) -> Result<Vec<Case>> {
        self.0.check(|| CASE_SEARCH.check("q", &q.q))?;
        let r = Request::get("/staff/reports", &[])?
            .query("queue", &q.queue)
            .query("status", q.status.as_ref().map_or("all", |s| s.as_str()))
            .query("target", q.target.as_deref().unwrap_or("all"))
            .query("q", &q.q)
            .query("limit", STEP + 1)
            .query("offset", q.offset);
        self.0.json(r)
    }

    /// Closes a case with a decision.
    pub fn resolve(&self, queue: &ReportQueue, id: &ReportId, v: &Verdict) -> Result<()> {
        self.0.check(|| {
            v.sanctions.iter().try_for_each(|s| s.check(STAFF_REASON))?;
            v.remove_content.as_deref().map_or(Ok(()), |r| required("removal_reason", r, STAFF_REASON))
        })?;
        let sanctions = v.sanctions.iter().map(NewSanction::json).collect::<Vec<_>>();
        let body = json!({
            "note": v.note,
            "sanctions": sanctions,
            "remove_content": v.remove_content.is_some(),
            "removal_reason": v.remove_content,
        });
        self.close(queue, "/staff/reports/{}/resolved", id, &v.note, body)
    }

    /// Closes a case without doing anything.
    pub fn dismiss(&self, queue: &ReportQueue, id: &ReportId, note: &str) -> Result<()> {
        let body = json!({ "note": note, "sanctions": [], "remove_content": false, "removal_reason": null });
        self.close(queue, "/staff/reports/{}/dismissed", id, note, body)
    }

    fn close(&self, queue: &ReportQueue, path: &str, id: &ReportId, note: &str, body: Value) -> Result<()> {
        self.0.check(|| required("note", note, STAFF_REASON))?;
        let support = (*queue == ReportQueue::Support).then_some("support");
        self.0.done(Request::to(Method::Patch, path, &[id.as_str()])?.query_opt("queue", support).body(body))
    }

    /// Looks for an account to sanction.
    pub fn find_accounts(&self, q: &str) -> Result<Vec<StaffUser>> {
        self.0.check(|| limits::PEOPLE_SEARCH.check("q", q))?;
        self.0.json(Request::get("/staff/moderation/accounts", &[])?.query("q", q))
    }

    /// Sanctions, everybody's or one account's.
    pub fn sanctions(&self, status: &SanctionStatus, who: Option<&UserId>, offset: u32) -> Result<Vec<Sanction>> {
        let r = Request::get("/staff/moderation/sanctions", &[])?.query("status", status).query("offset", offset);
        self.0.json(r.query_opt("account_id", who))
    }

    /// Hands out a sanction. A ban, a freeze or a temporary block signs the person out everywhere and replaces the
    /// block they have.
    pub fn sanction(&self, who: &UserId, s: &NewSanction) -> Result<()> {
        self.0.check(|| s.check(STAFF_REASON))?;
        self.act(Method::Post, "/staff/moderation/accounts/{}/sanctions", &[who.as_str()], Some(s.json()))
    }

    /// Lifts a sanction early. The note is required.
    pub fn lift_sanction(&self, who: &UserId, id: &SanctionId, note: &str) -> Result<()> {
        self.0.check(|| required("note", note, STAFF_REASON))?;
        let path = "/staff/moderation/accounts/{}/sanctions/{}/revoke";
        self.act(Method::Patch, path, &[who.as_str(), id.as_str()], Some(json!({ "note": note })))
    }

    /// What an account is kept from doing right now.
    pub fn permissions(&self, who: &UserId) -> Result<Vec<Sanction>> {
        self.0.json(Request::get("/staff/moderation/accounts/{}/permissions", &[who.as_str()])?)
    }

    /// Changes several restrictions at once. A 409 means they've changed meanwhile, read them again.
    pub fn set_permissions(&self, who: &UserId, changes: &[PermissionChange], reason: &str) -> Result<()> {
        self.0.check(|| {
            required("reason", reason, STAFF_REASON)?;
            changes.iter().filter_map(|c| c.hours).try_for_each(|h| range("hours", h, 1, YEAR_HOURS))
        })?;
        let changes = changes
            .iter()
            .map(|c| json!({ "kind": c.kind, "expected_id": c.expected, "duration_hours": c.hours }))
            .collect::<Vec<_>>();
        let body = json!({ "changes": changes, "reason": reason });
        self.act(Method::Patch, "/staff/moderation/accounts/{}/permissions", &[who.as_str()], Some(body))
    }

    /// Addresses five or more accounts signed in from within a day.
    pub fn networks(&self, offset: u32) -> Result<Vec<Network>> {
        self.0.json(Request::get("/staff/networks", &[])?.query("offset", offset))
    }

    /// One address: who signed in from it and what was done about it.
    pub fn network(&self, ip: &str, offset: u32) -> Result<NetworkDetails> {
        self.0.json(Request::get("/staff/networks/lookup", &[])?.query("ip", ip).query("offset", offset))
    }

    /// Addresses one account signed in from in the last 30 days.
    pub fn user_networks(&self, who: &UserId, offset: u32) -> Result<Vec<UserNetwork>> {
        self.0.json(Request::get("/staff/users/{}/networks", &[who.as_str()])?.query("offset", offset))
    }

    /// Recent sign-ins of one account.
    pub fn user_network_sessions(&self, who: &UserId) -> Result<Vec<UserNetworkSession>> {
        self.0.json(Request::get("/staff/users/{}/network-sessions", &[who.as_str()])?)
    }

    /// Keeps everyone behind an address from signing in.
    pub fn block_network(&self, ip: &str, reason: &str) -> Result<()> {
        self.0.check(|| required("reason", reason, NETWORK_REASON))?;
        self.act(Method::Put, "/staff/networks/{}/block", &[ip], Some(json!({ "reason": reason })))
    }

    /// Lets them in again.
    pub fn unblock_network(&self, ip: &str) -> Result<()> {
        self.act(Method::Delete, "/staff/networks/{}/block", &[ip], None)
    }

    /// Keeps automatic bans away from an address, or watches it again.
    pub fn exempt_network(&self, ip: &str, exempt: bool) -> Result<()> {
        self.act(Method::Patch, "/staff/networks/{}/review", &[ip], Some(json!({ "exempt": exempt })))
    }

    /// Sanctions every member account behind an address. Gives back how many that was.
    pub fn sanction_network(&self, ip: &str, s: &NewSanction) -> Result<i64> {
        self.0.check(|| s.check(NETWORK_REASON))?;
        let r = Request::to(Method::Post, "/staff/networks/{}/batches", &[ip])?.body(s.json());
        Ok(self.0.maybe::<Value>(r)?.and_then(|v| v["affected"].as_i64()).unwrap_or(0))
    }

    /// Lifts a group sanction.
    pub fn lift_network_sanction(&self, id: &BatchId, reason: &str) -> Result<()> {
        self.0.check(|| required("reason", reason, NETWORK_REASON))?;
        let body = json!({ "reason": reason });
        self.act(Method::Patch, "/staff/networks/batches/{}/lift", &[id.as_str()], Some(body))
    }

    /// Are five accounts from one address in a day banned automatically.
    pub fn automatic_bans(&self) -> Result<bool> {
        #[derive(serde::Deserialize)]
        struct P {
            automatic_bans: bool,
        }
        self.0.json::<P>(Request::get("/staff/networks/policy", &[])?).map(|p| p.automatic_bans)
    }

    /// Turns that on or off.
    pub fn set_automatic_bans(&self, on: bool) -> Result<()> {
        self.act(Method::Patch, "/staff/networks/policy", &[], Some(json!({ "automatic_bans": on })))
    }

    /// Do new accounts have to confirm their e-mail with a code.
    pub fn email_code_required(&self) -> Result<bool> {
        #[derive(serde::Deserialize)]
        struct P {
            email_code_required: bool,
        }
        self.0.json::<P>(Request::get("/staff/registration", &[])?).map(|p| p.email_code_required)
    }

    /// Turns that on or off.
    pub fn set_email_code_required(&self, on: bool) -> Result<()> {
        self.act(Method::Patch, "/staff/registration", &[], Some(json!({ "email_code_required": on })))
    }

    /// How many posts an account may make, by kind: `blog`, `bulletin`, `forum`, `layout`, `comment`.
    pub fn publication_limits(&self) -> Result<BTreeMap<String, PublicationLimit>> {
        self.0.json(Request::get("/staff/publication-limits", &[])?)
    }

    /// Changes those limits. Only the kinds you name change.
    pub fn set_publication_limits(&self, changed: &[(&str, u32, u32)]) -> Result<()> {
        self.0.check(|| changed.iter().try_for_each(|c| range("window_minutes", c.2, 1, 1_440)))?;
        let body: Map<String, Value> = changed
            .iter()
            .map(|(k, count, minutes)| (k.to_string(), json!({ "max_count": count, "window_minutes": minutes })))
            .collect();
        self.act(Method::Patch, "/staff/publication-limits", &[], Some(body.into()))
    }

    /// How many minutes authors can edit: `blog`, `bulletin`, `comment`.
    pub fn edit_windows(&self) -> Result<BTreeMap<String, u32>> {
        self.0.json(Request::get("/staff/edit-windows", &[])?)
    }

    /// Changes that, also for what's already posted. 0 to 43200 minutes, 0 means no editing. Only the kinds you
    /// name change.
    pub fn set_edit_windows(&self, changed: &[(&str, u32)]) -> Result<()> {
        self.0.check(|| changed.iter().try_for_each(|c| range("minutes", c.1, 0, MONTH_MINUTES)))?;
        let body: Map<String, Value> = changed.iter().map(|(k, m)| (k.to_string(), json!(m))).collect();
        self.act(Method::Patch, "/staff/edit-windows", &[], Some(body.into()))
    }

    /// Pinned posts.
    pub fn pins(&self) -> Result<Vec<Pin>> {
        self.0.json(Request::get("/staff/content-pins", &[])?)
    }

    /// Pins a blog entry, a bulletin or a topic by its address, for 1 to 43200 minutes.
    pub fn pin(&self, link: &str, minutes: u32) -> Result<()> {
        self.0.check(|| range("minutes", minutes, 1, MONTH_MINUTES))?;
        self.act(Method::Put, "/staff/content-pins", &[], Some(json!({ "link": link, "minutes": minutes })))
    }

    /// Unpins it.
    pub fn unpin(&self, id: &EntryId) -> Result<()> {
        self.act(Method::Delete, "/staff/content-pins/{}", &[id.as_str()], None)
    }

    /// Sections of the forum, the blogs or the bulletins, archived ones too.
    pub fn categories(&self, area: &EntryKind) -> Result<Vec<StaffCategory>> {
        self.0.json(Request::get("/staff/categories/{}", &[area.as_str()])?)
    }

    /// Adds a section. Without a slug the server makes one up.
    pub fn add_category(&self, area: &EntryKind, c: &CategoryEdit, slug: Option<&str>) -> Result<()> {
        self.0.check(|| {
            c.check()?;
            SLUG.check("slug", slug.unwrap_or_default())
        })?;
        let mut body = c.json();
        body["slug"] = json!(slug);
        self.act(Method::Post, "/staff/categories/{}", &[area.as_str()], Some(body))
    }

    /// Changes a section. The slug stays what it is.
    pub fn update_category(&self, area: &EntryKind, id: &CategoryId, c: &CategoryEdit) -> Result<()> {
        self.0.check(|| c.check())?;
        self.act(Method::Patch, "/staff/categories/{}/{}", &[area.as_str(), id.as_str()], Some(c.json()))
    }

    /// What the staff did lately, as it comes: its fields aren't known.
    pub fn audit(&self) -> Result<Value> {
        self.0.json(Request::get("/staff/audit", &[])?)
    }

    /// Registered api applications.
    pub fn apps(&self, n: u32) -> Result<Apps> {
        self.0.check(|| page(n))?;
        self.0.json(Request::get("/staff/apps", &[])?.query("page", n))
    }

    /// Registers an application. Keep the key safe, it can't be read again.
    pub fn add_app(&self, a: &AppEdit) -> Result<AppKey> {
        self.0.check(|| a.check())?;
        self.0.json(Request::to(Method::Post, "/staff/apps", &[])?.body(a.json()))
    }

    /// Changes an application. Its key stays.
    pub fn update_app(&self, id: &AppId, a: &AppEdit) -> Result<()> {
        self.0.check(|| a.check())?;
        self.act(Method::Put, "/staff/apps/{}", &[id.as_str()], Some(a.json()))
    }

    /// A new key. The old one stops working at once.
    pub fn rotate_app_key(&self, id: &AppId) -> Result<AppKey> {
        self.0.json(Request::to(Method::Post, "/staff/apps/{}/rotate", &[id.as_str()])?)
    }

    /// Turns the key off.
    pub fn revoke_app_key(&self, id: &AppId) -> Result<()> {
        self.act(Method::Delete, "/staff/apps/{}/key", &[id.as_str()], None)
    }

    /// The icon of an application.
    pub fn app_icon(&self, id: &AppId) -> Result<Picture> {
        self.0.media().picture("/staff/apps/{}/icon", id.as_str())
    }
}

impl CategoryEdit {
    fn check(&self) -> Result<()> {
        required("name", &self.name, NAME_100)?;
        required("group_name", &self.group_name, NAME_100)?;
        DESCRIPTION.check("description", &self.description)?;
        range("group_order", self.group_order, 0, 10_000)?;
        range("display_order", self.display_order, 0, 10_000)
    }

    fn json(&self) -> Value {
        json!({
            "name": self.name,
            "group_name": self.group_name,
            "description": self.description,
            "group_order": self.group_order,
            "display_order": self.display_order,
            "archived": self.archived,
        })
    }
}

impl AppEdit {
    fn check(&self) -> Result<()> {
        required("name", &self.name, APP_NAME)?;
        APP_ABOUT.check("description", &self.description)?;
        if self.scopes.is_empty() { Err(Error::invalid("scopes", "pick at least one")) } else { Ok(()) }
    }

    fn json(&self) -> Value {
        let mut b = json!({
            "name": self.name,
            "description": self.description,
            "allowed_networks": self.allowed_networks,
            "scopes": self.scopes,
        });
        if let Some(i) = &self.icon {
            b["icon_id"] = json!(i);
        }
        b
    }
}
