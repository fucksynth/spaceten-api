use crate::http::{Method, Request};
use crate::limits::ACK_BATCH;
use crate::paged::Batch;
use crate::*;
use serde_json::json;

/// Counters and the notifications feed. From [`Client::notifications`]. Needs a session.
#[derive(Debug, Clone, Copy)]
pub struct NotificationsApi<'a>(pub(crate) &'a Client);

impl NotificationsApi<'_> {
    /// Unread counters. The [inbox socket](Client::inbox_socket) brings the same without asking. The site itself
    /// asks at most once a minute. *Source: live.*
    pub fn summary(&self) -> Result<Counts> {
        self.0.json(Request::get("/notifications/summary", &[])?)
    }

    /// A page of notifications, newest first. `before` is [`next_before`](Notifications::next_before) of the
    /// previous page. Reading doesn't mark anything. *Source: live.*
    pub fn list(&self, c: &NotificationCategory, before: Option<&NotificationId>) -> Result<Notifications> {
        self.0.json(Request::get("/notifications", &[])?.query("category", c).query_opt("before", before))
    }

    /// All notifications of a tab, page by page.
    pub fn iter(&self, c: &NotificationCategory) -> Paged<Notification> {
        let (site, c) = (self.0.clone(), c.clone());
        let mut before: Option<NotificationId> = None;
        let mut cursors = std::collections::HashSet::new();
        Paged::new(
            |n: &Notification| n.id.as_str(),
            move || {
                let p = site.notifications().list(&c, before.as_ref())?;
                // Cursors are opaque. Even a longer cycle like a → b → a must stop.
                let more = p
                    .next_before
                    .as_ref()
                    .is_some_and(|next| !next.as_str().is_empty() && cursors.insert(next.clone()));
                before = p.next_before;
                Ok(Batch { more, items: p.items })
            },
        )
    }

    /// Marks notifications as shown. *Source: in use.*
    pub fn mark_seen(&self, ids: &[NotificationId]) -> Result<()> {
        self.ack(ids, "seen")
    }

    /// Marks notifications as opened. *Source: in use.*
    pub fn mark_read(&self, ids: &[NotificationId]) -> Result<()> {
        self.ack(ids, "read")
    }

    /// A hundred at a time, like the site.
    fn ack(&self, ids: &[NotificationId], state: &str) -> Result<()> {
        for part in ids.chunks(ACK_BATCH) {
            let body = json!({ "ids": part, "state": state });
            self.0.done(Request::to(Method::Post, "/notifications/ack", &[])?.body(body))?;
        }
        Ok(())
    }

    /// Which notifications you get. *Source: live.*
    pub fn settings(&self) -> Result<NotificationSettings> {
        self.0.json(Request::get("/notifications/settings", &[])?)
    }

    /// Changes that. All five go together, so start from [`settings`](Self::settings). *Source: in use.*
    pub fn set_settings(&self, s: &NotificationSettings) -> Result<()> {
        self.0.done(Request::to(Method::Put, "/notifications/settings", &[])?.body(json!(s)))
    }
}
