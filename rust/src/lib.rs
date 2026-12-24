//! A blocking client for [spaceten](https://144.31.192.138).
//!
//! ```no_run
//! use spaceten_api::{Client, PeopleQuery};
//!
//! # fn main() -> Result<(), spaceten_api::Error> {
//! let site = Client::new()?;
//! for person in site.people().list(&PeopleQuery::new().limit(5))? {
//!     println!("{} (@{})", person.display_name, person.username);
//! }
//! # Ok(()) }
//! ```
//!
//! # How it's laid out
//!
//! A [`Client`] is a cheap handle (clone it, share it between threads). The endpoints sit in groups:
//! [`auth`](Client::auth), [`people`](Client::people), [`me`](Client::me), [`chat`](Client::chat),
//! [`entries`](Client::entries), [`comments`](Client::comments), [`notifications`](Client::notifications),
//! [`media`](Client::media), [`reports`](Client::reports), [`staff`](Client::staff).
//! The sockets are [`Client::inbox_socket`] and [`Client::conversation_socket`].
//!
//! Every call blocks. In an async program run it on the blocking pool of your runtime.
//!
//! # Signing in
//!
//! The session is yours to keep: hand one over with [`ClientBuilder::session`], read it back with
//! [`Client::session`], and store it somewhere safe. Nothing in this crate writes it to disk, logs it or shows
//! it in `Debug`. See [`Session`].
//!
//! # Captcha
//!
//! Some calls want a captcha: signing in, new posts, forum replies. Get one with
//! [`Auth::captcha`](api::Auth::captcha), show the picture to a person, and pass on what they typed. A
//! [`CaptchaAnswer`] works once, the types make sure you can't reuse it.
//!
//! # When the site changes
//!
//! Fields this crate doesn't know are ignored (the main models keep them in `extra`), missing ones and `null`
//! fall back to a default, and enum values it has never seen survive as `Other`. For a brand new endpoint
//! there's [`Client::call`].
//!
//! # Where the facts come from
//!
//! There's no official documentation. Each method says how sure we are:
//!
//! - **live**: the shape of the answer was seen in a real answer of the server;
//! - **in use**: our own programs call it, so the request works, but the answer wasn't written down;
//! - **site code**: read out of the site's own javascript, never called by us.

mod error;
mod http;
mod ids;
mod macros;
mod paged;
mod session;
mod socket;
mod time;

pub mod api;
pub mod limits;
pub mod model;

pub use api::*;
pub use error::{Error, FieldError, Result};
pub use http::{Client, ClientBuilder, DEFAULT_SITE, Method};
pub use ids::*;
pub use model::*;
pub use paged::Paged;
pub use session::{Secret, Session};
pub use socket::{ChatUpdate, ConversationSocket, InboxSocket, InboxUpdate, SocketEnd, SocketOptions};
pub use time::Timestamp;
