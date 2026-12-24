//! The endpoints, in groups. You get a group from the [`Client`], like `client.chat()`.

mod auth;
mod chat;
mod comments;
mod entries;
mod me;
mod media;
mod notifications;
mod people;
mod reports;
pub mod staff;

pub use auth::*;
pub use chat::*;
pub use comments::*;
pub use entries::*;
pub use me::*;
pub use media::*;
pub use notifications::*;
pub use people::*;
pub use reports::*;
pub use staff::Staff;

use crate::{Client, Donations, Result, http::Request};

macro_rules! groups {
    ($($(#[$m:meta])* $f:ident => $t:ident),* $(,)?) => {
        impl Client {
            $($(#[$m])* pub fn $f(&self) -> $t<'_> { $t(self) })*
        }
    };
}

groups! {
    /// Signing in and out, the account, sessions, two-factor.
    auth => Auth,
    /// Finding people and reading profiles.
    people => People,
    /// Your profile, friends, favorites, blocks, relationships.
    me => MyAccount,
    /// The messenger.
    chat => Chat,
    /// Blogs, bulletins, the forum, layouts.
    entries => Entries,
    /// Comments on profiles and posts.
    comments => Comments,
    /// What happened while you were away.
    notifications => NotificationsApi,
    /// Pictures.
    media => Media,
    /// Reports and support requests.
    reports => Reports,
    /// The moderators' panel.
    staff => Staff,
}

impl Client {
    /// Where donations to the site go. *Source: live.*
    pub fn donations(&self) -> Result<Donations> {
        self.json(Request::get("/support/donations", &[])?)
    }
}
