use crate::http::{Method, Request};
use crate::limits::filled;
use crate::macros::open_enum;
use crate::*;
use serde_json::{Value, json};

/// Reports and support requests. From [`Client::reports`]. Works without a session, but then it takes a captcha.
#[derive(Debug, Clone, Copy)]
pub struct Reports<'a>(pub(crate) &'a Client);

open_enum! {
    /// What a report is about.
    pub enum ReportCategory {
        /// Breaks the community rules.
        Rules = "rules",
        /// Against the law.
        Illegal = "illegal",
        /// Someone else's work.
        Copyright = "copyright",
        /// Child safety. Say where it is, never attach or download it.
        ChildSafety = "child_safety",
        /// Personal data.
        Privacy = "privacy",
        /// You disagree with a decision.
        Appeal = "appeal",
        /// Help with the account or the site.
        Support = "support",
    }
}

/// What's being reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportTarget {
    /// A whole profile.
    Profile(UserId),
    /// Just the profile photo.
    Avatar(UserId),
    /// A comment.
    Comment(CommentId),
    /// A post of any kind.
    Entry(EntryId),
    /// Anything else, by its address.
    Link(String),
}

/// A report or a support request.
#[derive(Debug, Clone)]
pub struct NewReport {
    /// What it's about.
    pub category: ReportCategory,
    /// In your words.
    pub reason: String,
    /// What's being reported. A support request can do without.
    pub target: Option<ReportTarget>,
    /// Where to write back.
    pub contact_email: Option<Secret>,
    /// Your full name, for `Illegal` and `Copyright`.
    pub full_name: Option<Secret>,
    /// Your country, for `Illegal` and `Copyright`.
    pub country: Option<String>,
    /// The person states this is true to the best of their knowledge. That's theirs to say, not the program's.
    pub good_faith: bool,
    /// The code of an earlier case, for an appeal.
    pub related_case: Option<Secret>,
}

impl NewReport {
    /// The two things every report has. The rest are plain fields.
    pub fn new(category: ReportCategory, reason: &str) -> Self {
        NewReport {
            category,
            reason: reason.to_owned(),
            target: None,
            contact_email: None,
            full_name: None,
            country: None,
            good_faith: false,
            related_case: None,
        }
    }

    /// Points it at something.
    pub fn about(mut self, t: ReportTarget) -> Self {
        self.target = Some(t);
        self
    }
}

impl Reports<'_> {
    /// Sends a report. Signed in you don't need a captcha. *Source: site code.*
    pub fn send(&self, r: &NewReport, captcha: Option<CaptchaAnswer>) -> Result<ReportReceipt> {
        filled("reason", &r.reason)?;
        let secret = |s: &Option<Secret>| s.as_ref().map(|s| s.expose().to_owned());
        let mut body = json!({
            "category": r.category,
            "reason": r.reason,
            "profile_target": null,
            "content_url": null,
            "contact_email": secret(&r.contact_email),
            "full_name": secret(&r.full_name),
            "country": r.country,
            "good_faith": r.good_faith,
            "related_case": secret(&r.related_case),
        });
        let mut put = |k: &str, v: &str| body[k] = Value::from(v);
        match &r.target {
            Some(ReportTarget::Profile(id)) => {
                put("account_id", id.as_str());
                put("profile_target", "profile");
            }
            Some(ReportTarget::Avatar(id)) => {
                put("account_id", id.as_str());
                put("profile_target", "avatar");
            }
            Some(ReportTarget::Comment(id)) => put("comment_id", id.as_str()),
            Some(ReportTarget::Entry(id)) => put("entry_id", id.as_str()),
            Some(ReportTarget::Link(url)) => put("content_url", url),
            None => {}
        }
        if let Some(c) = captcha {
            c.put(&mut body);
        }
        self.0.json(Request::to(Method::Post, "/reports", &[])?.body(body))
    }

    /// Where a report stands. The code is all it takes, no session and no captcha. *Source: site code.*
    pub fn status(&self, case_code: &Secret) -> Result<ReportProgress> {
        let body = json!({ "case_code": case_code.expose().trim() });
        self.0.json(Request::to(Method::Post, "/reports/status", &[])?.body(body))
    }
}
