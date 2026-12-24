//! Ids are strings on the wire. Here each kind has its own type, so a media id can't end up where a person goes.

use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

/// Ids are uuids or numbers in a string. A bare number is accepted too, in case the site drops the quotes.
fn id<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    struct V;
    impl serde::de::Visitor<'_> for V {
        type Value = String;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an id")
        }
        fn visit_str<E>(self, s: &str) -> Result<String, E> {
            Ok(s.to_owned())
        }
        fn visit_string<E>(self, s: String) -> Result<String, E> {
            Ok(s)
        }
        fn visit_u64<E>(self, n: u64) -> Result<String, E> {
            Ok(n.to_string())
        }
        fn visit_i64<E>(self, n: i64) -> Result<String, E> {
            Ok(n.to_string())
        }
    }
    d.deserialize_any(V)
}

macro_rules! ids {
    ($($(#[$m:meta])* $name:ident),* $(,)?) => {$(
        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// The id as a string.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                id(d).map(Self)
            }
        }
        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self(s.to_owned())
            }
        }
        impl From<String> for $name {
            fn from(s: String) -> Self {
                Self(s)
            }
        }
        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    )*};
}

ids! {
    /// A person. Calls that also take a username accept any `AsRef<str>` instead.
    UserId,
    /// A post: blog entry, bulletin, forum topic or layout.
    EntryId,
    /// A comment on a profile or a post.
    CommentId,
    /// An uploaded picture.
    MediaId,
    /// A conversation in the messenger.
    ConversationId,
    /// A message in a conversation.
    MessageId,
    /// A section of the blogs, the bulletins or the forum.
    CategoryId,
    /// A line in the notifications feed, a number in a string.
    NotificationId,
    /// A link on a profile.
    LinkId,
    /// A relationship role between two people.
    RelationshipId,
    /// A signed-in device. This is the id from the sessions list, not the secret that signs you in.
    SessionId,
    /// A report or a support case, staff side.
    ReportId,
    /// A ban or a restriction, staff side.
    SanctionId,
    /// A group sanction for one ip address, staff side.
    BatchId,
    /// A registered api application, staff side.
    AppId,
}
