use crate::http::{Method, Request};
use crate::limits::{self, pictures};
use crate::paged::Batch;
use crate::socket::random;
use crate::*;
use serde_json::{Value, json};

/// The messenger. From [`Client::chat`]. Needs a session.
#[derive(Debug, Clone, Copy)]
pub struct Chat<'a>(pub(crate) &'a Client);

/// Who to suggest for a new conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CandidatesView {
    /// Anyone.
    All,
    /// The newest people, this is what the site shows first.
    #[default]
    New,
    /// Who's on the site right now.
    Online,
}

/// A message to send. If sending fails, send the very same one again: it carries an id that keeps the server from
/// taking it twice.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct OutgoingMessage {
    client_id: String,
    body: String,
    reply_to: Option<MessageId>,
    media: Vec<MediaId>,
}

impl OutgoingMessage {
    /// A text, up to 8000 characters and 400 lines.
    pub fn text(body: &str) -> Self {
        OutgoingMessage { client_id: uuid(), body: body.to_owned(), reply_to: None, media: vec![] }
    }

    /// Pictures without a text, up to 4. Ids from [`Media::upload`], one can be used in many messages.
    pub fn pictures(media: impl IntoIterator<Item = MediaId>) -> Self {
        Self::text("").with_pictures(media)
    }

    /// Adds pictures.
    pub fn with_pictures(mut self, media: impl IntoIterator<Item = MediaId>) -> Self {
        self.media.extend(media);
        self
    }

    /// Makes it an answer to a message.
    pub fn reply_to(mut self, id: &MessageId) -> Self {
        self.reply_to = Some(id.clone());
        self
    }

    /// The id the message comes back with, see [`Message::client_id`]. Shown the message before it's sent? That's
    /// how you recognize it.
    pub fn client_id(&self) -> &str {
        &self.client_id
    }
}

impl Chat<'_> {
    /// Your conversations. *Source: in use.*
    pub fn conversations(&self) -> Result<Vec<Conversation>> {
        self.0.json(Request::get("/chat/conversations", &[])?)
    }

    /// Opens the conversation with someone, makes one if there isn't any. The answer may be just the id.
    /// *Source: in use.*
    pub fn open(&self, who: &UserId) -> Result<Conversation> {
        self.0.json(Request::to(Method::Post, "/chat/conversations", &[])?.body(json!({ "user_id": who.as_str() })))
    }

    /// Deletes a conversation **for both of you**, with everything in it. There's no way back.
    /// To clear only your side there's [`clear`](Self::clear). *Source: site code.*
    pub fn delete_for_both(&self, id: &ConversationId) -> Result<()> {
        self.0.done(Request::to(Method::Delete, "/chat/conversations/{}", &[id.as_str()])?)
    }

    /// Up to 20 people to start a conversation with. *Source: live.*
    pub fn candidates(&self, view: CandidatesView) -> Result<Vec<Person>> {
        let view = match view {
            CandidatesView::All => "all",
            CandidatesView::New => "new",
            CandidatesView::Online => "online",
        };
        self.0.json(Request::get("/chat/candidates", &[])?.query("view", view))
    }

    /// The newest messages. Reading them here doesn't mark them read, [`mark_read`](Self::mark_read) does.
    /// *Source: in use.*
    pub fn messages(&self, id: &ConversationId) -> Result<MessagePage> {
        self.0.json(Request::get("/chat/conversations/{}/messages", &[id.as_str()])?)
    }

    /// Messages older than a position. To land on a message at position `p`, ask for `p + 1`. *Source: in use.*
    pub fn messages_before(&self, id: &ConversationId, position: i64) -> Result<MessagePage> {
        self.0.json(Request::get("/chat/conversations/{}/messages", &[id.as_str()])?.query("before", position))
    }

    /// Messages with these words, up to 120 characters. *Source: in use.*
    pub fn search(&self, id: &ConversationId, q: &str) -> Result<MessagePage> {
        self.0.check(|| limits::CHAT_SEARCH.check("q", q))?;
        self.0.json(Request::get("/chat/conversations/{}/messages", &[id.as_str()])?.query("q", q))
    }

    /// The whole conversation from the newest message to the oldest, page by page.
    pub fn history(&self, id: &ConversationId) -> Paged<Message> {
        let (site, id) = (self.0.clone(), id.clone());
        let mut before: Option<i64> = None;
        Paged::new(
            |m: &Message| m.id.as_str(),
            move || {
                let p = match before {
                    None => site.chat().messages(&id)?,
                    Some(b) => site.chat().messages_before(&id, b)?,
                };
                // a cursor that doesn't go down would walk in circles
                let more = p.next_before.is_some_and(|n| before.is_none_or(|b| n < b));
                before = p.next_before;
                let mut items = p.messages;
                items.sort_by_key(|m| std::cmp::Reverse(m.position));
                Ok(Batch { items, more })
            },
        )
    }

    /// Sends a message. Nobody wrote down what the server answers, so you get the message only if it looks like
    /// one. To be sure, read the conversation again and look for the [`client_id`](OutgoingMessage::client_id).
    /// *Source: in use.*
    pub fn send(&self, id: &ConversationId, m: &OutgoingMessage) -> Result<Option<Message>> {
        if m.body.trim().is_empty() && m.media.is_empty() {
            return Err(Error::invalid("body", "neither text nor a picture"));
        }
        self.0.check(|| {
            limits::MESSAGE.check("body", &m.body)?;
            pictures(&m.media)
        })?;
        let body = json!({ "client_id": m.client_id, "body": m.body, "reply_to": m.reply_to, "media": m.media });
        self.0.maybe(Request::to(Method::Post, "/chat/conversations/{}/messages", &[id.as_str()])?.body(body))
    }

    fn act(&self, c: &ConversationId, m: &MessageId, body: Value) -> Result<()> {
        let path = "/chat/conversations/{}/messages/{}";
        self.0.done(Request::to(Method::Patch, path, &[c.as_str(), m.as_str()])?.body(body))
    }

    /// Changes the text of your message. *Source: in use.*
    pub fn edit_message(&self, c: &ConversationId, m: &MessageId, body: &str) -> Result<()> {
        self.0.check(|| limits::MESSAGE.check("body", body))?;
        self.act(c, m, json!({ "action": "edit", "body": body }))
    }

    /// Hides a message from you, the other person still has it. *Source: in use.*
    pub fn hide_message(&self, c: &ConversationId, m: &MessageId) -> Result<()> {
        self.act(c, m, json!({ "action": "hide" }))
    }

    /// Deletes your message for both of you. *Source: in use.*
    pub fn delete_message(&self, c: &ConversationId, m: &MessageId) -> Result<()> {
        self.act(c, m, json!({ "action": "delete" }))
    }

    /// Pins a message or unpins it. *Source: in use.*
    pub fn pin_message(&self, c: &ConversationId, m: &MessageId, pinned: bool) -> Result<()> {
        self.act(c, m, json!({ "action": "pin", "pinned": pinned }))
    }

    /// Reacts to a message, `None` takes your reaction back. The site offers [`REACTIONS`]. *Source: in use.*
    pub fn react(&self, c: &ConversationId, m: &MessageId, emoji: Option<&str>) -> Result<()> {
        self.act(c, m, json!({ "action": "react", "reaction": emoji }))
    }

    fn prefer(&self, c: &ConversationId, body: Value) -> Result<()> {
        self.0.done(Request::to(Method::Patch, "/chat/conversations/{}/preferences", &[c.as_str()])?.body(body))
    }

    /// Marks everything up to this position as read, the other person sees it. *Source: in use.*
    pub fn mark_read(&self, c: &ConversationId, position: i64) -> Result<()> {
        self.prefer(c, json!({ "read_through": position }))
    }

    /// Pins the conversation to the top of your list. *Source: in use.*
    pub fn pin(&self, c: &ConversationId, on: bool) -> Result<()> {
        self.prefer(c, json!({ "pinned": on }))
    }

    /// Turns its notifications off or on. *Source: in use.*
    pub fn mute(&self, c: &ConversationId, on: bool) -> Result<()> {
        self.prefer(c, json!({ "muted": on }))
    }

    /// Clears the history for you. The other person keeps theirs. *Source: site code.*
    pub fn clear(&self, c: &ConversationId) -> Result<()> {
        self.prefer(c, json!({ "clear": true }))
    }
}

/// The reactions the site offers, for messages and comments alike.
pub const REACTIONS: [&str; 8] = ["❤️", "👍", "😂", "😮", "😢", "🔥", "👎", "💯"];

/// A random uuid, version 4.
fn uuid() -> String {
    let (a, b) = (random(), random());
    let (c, d) = (a & 0xffff_ffff_ffff_0fff | 0x4000, b & 0x3fff_ffff_ffff_ffff | 0x8000_0000_0000_0000);
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", c >> 32, c >> 16 & 0xffff, c & 0xffff, d >> 48, d & 0xffff_ffff_ffff)
}

#[cfg(test)]
mod tests {
    #[test]
    fn uuids() {
        let u = super::uuid();
        let lens: Vec<usize> = u.split('-').map(str::len).collect();
        assert_eq!(lens, [8, 4, 4, 4, 12]);
        assert_eq!(&u[14..15], "4");
        assert!("89ab".contains(&u[19..20]), "{u}");
        assert_ne!(u, super::uuid());
    }
}
