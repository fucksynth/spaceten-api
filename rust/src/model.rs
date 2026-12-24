//! What the server sends. Unknown fields never break anything: the main models keep them in `extra`.

use crate::macros::{model, open_enum};
use crate::*;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::time::SystemTime;

open_enum! {
    /// What someone may do on the site.
    pub enum Role {
        /// Everyone.
        Member = "member",
        /// Removes posts and hands out restrictions.
        Moderator = "moderator",
        /// Everything.
        Admin = "admin",
        /// Answers support tickets.
        Support = "support",
    }

    /// Who may comment on your profile or write to you.
    pub enum Policy {
        /// Anyone signed in.
        Everyone = "everyone",
        /// Friends only.
        Friends = "friends",
        /// Nobody.
        Nobody = "none",
    }

    /// How you and another person stand.
    pub enum Friendship {
        /// You're friends.
        Accepted = "accepted",
        /// You asked, they haven't answered.
        Outgoing = "outgoing",
        /// They asked, it's your turn.
        Incoming = "incoming",
    }

    /// Kinds of posts.
    pub enum EntryKind {
        /// A blog entry.
        Blog = "blog",
        /// A bulletin, gone after 1, 5 or 10 days.
        Bulletin = "bulletin",
        /// A forum topic.
        Forum = "forum",
        /// A ready-made look for a profile.
        Layout = "layout",
    }

    /// Who can see a post. A bulletin or a layout can be `Public`, `Friends` or `Private`, a blog entry any of these.
    pub enum Visibility {
        /// Everyone.
        Public = "public",
        /// Friends.
        Friends = "friends",
        /// People in your favorites.
        Favorites = "favorites",
        /// Anyone who has the link.
        LinkOnly = "link_only",
        /// Only you.
        Private = "private",
    }

    /// Marks you can leave on a post.
    pub enum Mark {
        /// A like, everybody sees the count.
        Like = "like",
        /// Your own bookmark.
        Favorite = "favorite",
    }

    /// Tabs of the notifications page.
    pub enum NotificationCategory {
        /// Comments, replies, likes, mentions, subscriptions.
        Activity = "activity",
        /// Friend requests.
        Friends = "friends",
        /// Relationship requests.
        Relationships = "relationships",
    }

    /// What a notification is about. Things on posts come as `<kind>.comment`, `<kind>.reply` and `<kind>.liked`,
    /// those land in `Other`, see [`Notification::about`].
    pub enum NotificationKind {
        /// Someone wants to be friends.
        FriendRequest = "friend.request",
        /// Someone said yes.
        FriendAccepted = "friend.accepted",
        /// Someone asked for a relationship role.
        RelationshipRequest = "relationship.request",
        /// They agreed.
        RelationshipAccepted = "relationship.accepted",
        /// They didn't.
        RelationshipDeclined = "relationship.declined",
        /// Someone mentioned you.
        Mention = "mention",
        /// Someone follows your blog now.
        BlogSubscribed = "blog.subscribed",
    }

    /// How far the server is with an uploaded picture.
    pub enum MediaState {
        /// Still working on it.
        Pending = "pending",
        /// Ready to use.
        Ready = "ready",
        /// Couldn't make sense of it.
        Rejected = "rejected",
    }

    /// Where a report stands.
    pub enum ReportStatus {
        /// Waiting for a moderator.
        Open = "open",
        /// Looked at and acted on.
        Resolved = "resolved",
        /// Closed without action.
        Dismissed = "dismissed",
    }
}

// people

model! {
    /// A person in a list.
    pub struct Person(id: UserId = "Who it is.") {
        /// Their nick, part of the profile's address.
        username: String,
        /// Their name.
        display_name: String,
        /// Has a check mark.
        verified: bool,
        /// Has a supporter's badge.
        support_badge: bool,
        /// The profile photo.
        avatar_id: Option<MediaId>,
        /// Not in every list.
        status: String,
        /// On the site right now. Not in every list.
        online: bool,
        /// When they joined. Not in every list.
        created_at: Option<Timestamp>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }

    /// A link on a profile.
    pub struct ProfileLink(id: LinkId = "For removing it.") {
        /// What it's called.
        label: String,
        /// Where it goes.
        url: String,
    }

    /// A relationship role shown on a profile.
    pub struct ProfileRelationship(id: String = "Can't be told from the answer whether this is the person or the role. To get to the person use `username`.") {
        /// The role: `Partner`, `Rival` or their own word.
        label: String,
        /// Nick of the other person.
        username: String,
        /// Their name.
        display_name: String,
        /// Their photo.
        avatar_id: Option<MediaId>,
        /// Has a check mark.
        verified: bool,
        /// Has a supporter's badge.
        support_badge: bool,
    }

    /// A whole profile.
    pub struct Profile(id: UserId = "Who it is.") {
        /// Their nick.
        username: String,
        /// Their name.
        display_name: String,
        /// Has a check mark.
        verified: bool,
        /// What the check mark is for.
        verification_reason: Option<String>,
        /// Has a supporter's badge.
        support_badge: bool,
        /// One of the first hundred.
        early_member: bool,
        /// One of the first to use the app.
        early_app_user: bool,
        /// When they joined.
        created_at: Timestamp,
        /// The profile photo.
        avatar_id: Option<MediaId>,
        /// What they're up to.
        status: String,
        /// Their mood.
        mood: String,
        /// A few words about them.
        intro: String,
        /// The line under the name.
        identity_label: String,
        /// About me. Html, the server doesn't clean it.
        about: String,
        /// Who I'd like to meet. Html, the server doesn't clean it.
        meet: String,
        /// The old single field for interests.
        interests: String,
        /// Interests, html too.
        interests_general: String,
        /// Music.
        interests_music: String,
        /// Movies.
        interests_movies: String,
        /// Tv.
        interests_television: String,
        /// Books.
        interests_books: String,
        /// Heroes.
        interests_heroes: String,
        /// The theme. Html and css exactly as they typed it, scripts included. Clean it before showing it.
        html_css_code: String,
        /// An imported old look.
        legacy_html: bool,
        /// Only friends see the content.
        private: bool,
        /// The owner marked it as sensitive. The site asks before showing it.
        sensitive_content: bool,
        /// Who may comment.
        comment_policy: Policy,
        /// Whether you may.
        can_comment: bool,
        /// How you two stand, `None` for strangers.
        friendship: Option<Friendship>,
        /// You have them in your favorites.
        favorite: bool,
        /// Visits.
        views_count: i64,
        /// Friends.
        friend_count: i64,
        /// Comments on the profile.
        comment_count: i64,
        /// Pictures uploaded for the theme, up to 12.
        theme_media: Vec<MediaId>,
        /// Links to other sites.
        links: Vec<ProfileLink>,
        /// Confirmed relationship roles.
        relationships: Vec<ProfileRelationship>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }
}

// you

model! {
    /// Who's signed in.
    pub struct Me(id: UserId = "You.") {
        /// Your nick.
        username: String,
        /// Your name.
        display_name: String,
        /// What you may do.
        role: Role,
        /// You have a check mark.
        verified: bool,
        /// You have a supporter's badge.
        support_badge: bool,
        /// This sign-in, as it shows up in the list of sessions.
        session_id: Option<SessionId>,
    }

    /// Account settings. Change the privacy ones with [`MyAccount::update_profile`](crate::MyAccount::update_profile).
    pub struct AccountSettings {
        /// The e-mail. Personal, so it stays out of `Debug`.
        email: Secret,
        /// Your nick.
        username: String,
        /// Interface language.
        language: String,
        /// The profile is for friends only.
        private: bool,
        /// Who may comment on your profile.
        comment_policy: Policy,
        /// Who may write to you.
        message_policy: Policy,
        /// Others see when you're online.
        show_presence: bool,
        /// The e-mail is confirmed.
        email_verified: bool,
        /// It counts as confirmed without a code.
        email_verified_by_policy: bool,
        /// Signing in takes a second step.
        two_factor_enabled: bool,
    }

    /// A signed-in device.
    pub struct SignIn(id: SessionId = "For ending it.") {
        /// The browser or program, as it introduced itself.
        device: String,
        /// `web` and others.
        client_type: String,
        /// Since when.
        created_at: Timestamp,
        /// Until when, 30 days later.
        expires_at: Timestamp,
        /// It's this one.
        current: bool,
    }

    /// A friend request. Answer it with the person's id.
    pub struct FriendRequest(id: UserId = "The other person.") {
        /// Their nick.
        username: String,
        /// Their name.
        display_name: String,
        /// Has a check mark.
        verified: bool,
        /// Has a supporter's badge.
        support_badge: bool,
        /// Their photo.
        avatar_id: Option<MediaId>,
        /// Who asked.
        requester_id: Option<UserId>,
        /// When.
        created_at: Timestamp,
    }

    /// A page of friend requests.
    pub struct FriendRequests {
        /// The requests.
        items: Vec<FriendRequest>,
        /// How many there are in total.
        total: i64,
        /// Which page this is.
        page: i64,
        /// There's another page.
        has_more: bool,
    }

    /// One of your relationship roles, agreed on or not.
    pub struct Relationship(id: RelationshipId = "For accepting or ending it.") {
        /// The role.
        label: String,
        /// Both agreed.
        accepted: bool,
        /// Who was asked. If that's you and it isn't accepted, it's your turn.
        recipient_id: Option<UserId>,
        /// Nick of the other person.
        username: String,
        /// Their name.
        display_name: String,
        /// Their photo.
        avatar_id: Option<MediaId>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }
}

// posts

model! {
    /// A post. Lists leave out the text and bring `preview` instead.
    pub struct Entry(id: EntryId = "The post.") {
        /// Blog, bulletin, forum or layout.
        kind: EntryKind,
        /// The title.
        title: String,
        /// The whole text. Only when you open one post or ask for a list with [`EntriesQuery::full`](crate::EntriesQuery::full).
        body: Option<String>,
        /// The first couple hundred characters. Only in short lists.
        preview: Option<String>,
        /// Css of a blog entry. Only when you open it.
        theme_css: String,
        /// Imported from somewhere old.
        legacy_html: bool,
        /// Who can see it.
        visibility: Visibility,
        /// Who wrote it.
        author_id: UserId,
        /// Their nick.
        username: String,
        /// Their name.
        display_name: String,
        /// Has a check mark.
        verified: bool,
        /// Has a supporter's badge.
        support_badge: bool,
        /// Their photo.
        avatar_id: Option<MediaId>,
        /// The section.
        category_id: Option<CategoryId>,
        /// Its name.
        category_name: Option<String>,
        /// Its name in addresses.
        category_slug: Option<String>,
        /// When it was posted.
        created_at: Timestamp,
        /// When it last changed.
        updated_at: Timestamp,
        /// Until when the author can edit it: 30 minutes for blogs and bulletins, no limit if `None`.
        editable_until: Option<Timestamp>,
        /// When a bulletin disappears.
        expires_at: Option<Timestamp>,
        /// No more replies.
        closed: bool,
        /// Pinned by a moderator.
        pinned: bool,
        /// Until when it's pinned. Counts even if `pinned` is false, see [`Entry::is_pinned`].
        pinned_until: Option<Timestamp>,
        /// Comments are on.
        allow_comments: bool,
        /// Likes.
        likes: i64,
        /// Comments.
        comment_count: i64,
        /// What you marked it with.
        my_marks: Vec<Mark>,
        /// Pictures.
        media: Vec<MediaId>,
        /// Tags, layouts have them.
        tags: Vec<String>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }

    /// A section of the blogs, the bulletins or the forum.
    pub struct Category(id: CategoryId = "The section.") {
        /// Its name in addresses.
        slug: String,
        /// Its name.
        name: String,
        /// What it's for.
        description: String,
        /// The heading it's listed under.
        group_name: String,
        /// Closed for new posts.
        archived: bool,
        /// Posts in it.
        topics_count: i64,
    }

    /// A tag on layouts and how often it's used.
    pub struct LayoutTag {
        /// The tag.
        label: String,
        /// How many layouts have it.
        count: i64,
    }

    /// Who follows a blog.
    pub struct BlogSubscription {
        /// How many people.
        subscribers: i64,
        /// You're one of them.
        subscribed: bool,
    }
}

fn open(until: Option<&Timestamp>, at: SystemTime) -> bool {
    until.is_none_or(|t| t.to_system_time().is_none_or(|t| at < t))
}

impl Entry {
    /// Can its author still edit it at this moment. Give it a little slack, your clock and the server's differ.
    pub fn is_editable_at(&self, at: SystemTime) -> bool {
        open(self.editable_until.as_ref(), at)
    }

    /// Is it pinned at this moment.
    pub fn is_pinned(&self, at: SystemTime) -> bool {
        self.pinned || self.pinned_until.as_ref().and_then(Timestamp::to_system_time).is_some_and(|t| at < t)
    }
}

// comments

model! {
    /// A comment.
    pub struct Comment(id: CommentId = "The comment.") {
        /// Who wrote it.
        author_id: UserId,
        /// The one it answers, `None` if it starts a thread.
        parent_id: Option<CommentId>,
        /// Name of the person it answers. Only in threads.
        reply_to_name: Option<String>,
        /// The text.
        body: String,
        /// Pictures.
        media: Vec<MediaId>,
        /// When.
        created_at: Timestamp,
        /// When it was last changed.
        edited_at: Option<Timestamp>,
        /// Until when the author can edit it, 30 minutes.
        editable_until: Option<Timestamp>,
        /// Pinned by the author of the post.
        pinned: bool,
        /// Their nick.
        username: String,
        /// Their name.
        display_name: String,
        /// Has a check mark.
        verified: bool,
        /// Has a supporter's badge.
        support_badge: bool,
        /// Their photo.
        avatar_id: Option<MediaId>,
        /// Emoji and how many people picked it.
        reactions: BTreeMap<String, i64>,
        /// The one you picked.
        my_reaction: Option<String>,
        /// The profile it's on. Only when you open one comment.
        profile_id: Option<UserId>,
        /// The post it's on. Only when you open one comment.
        entry_id: Option<EntryId>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }

    /// A comment with its answers.
    pub struct Thread(root: Comment = "The comment that started it.") {
        /// Some of the answers. Compare with `reply_count`, get the rest with
        /// [`Comments::replies`](crate::Comments::replies).
        replies: Vec<Comment>,
        /// How many answers there are.
        reply_count: i64,
    }

    /// A page of threads.
    pub struct Threads {
        /// The threads.
        threads: Vec<Thread>,
        /// There's another page.
        has_more: bool,
        /// All comments on the page, answers included.
        total: i64,
    }

    /// Reactions to a comment after you changed yours.
    pub struct Reactions {
        /// Emoji and how many people picked it.
        reactions: BTreeMap<String, i64>,
        /// The one you picked.
        my_reaction: Option<String>,
    }
}

impl Comment {
    /// Can its author still edit it at this moment. Give it a little slack, your clock and the server's differ.
    pub fn is_editable_at(&self, at: SystemTime) -> bool {
        open(self.editable_until.as_ref(), at)
    }
}

// the messenger

model! {
    /// A conversation in the list.
    pub struct Conversation(id: ConversationId = "The conversation.") {
        /// The other person.
        other_id: UserId,
        /// Their nick.
        username: String,
        /// Their name.
        display_name: String,
        /// Their photo.
        avatar_id: Option<MediaId>,
        /// Has a check mark.
        verified: bool,
        /// Has a supporter's badge.
        support_badge: bool,
        /// Their profile status.
        status: String,
        /// Messages you haven't read.
        unread: i64,
        /// Messages from them in total.
        from_them: i64,
        /// Pinned to the top.
        pinned: bool,
        /// No notifications.
        muted: bool,
        /// Changes when the conversation does. Nobody wrote down its type, so it's kept as it comes.
        version: Option<Value>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }

    /// The conversation as it comes with its messages.
    pub struct ConversationHead {
        /// The other person.
        other_id: UserId,
        /// Their nick.
        username: String,
        /// Their name.
        display_name: String,
        /// Their photo.
        avatar_id: Option<MediaId>,
        /// Their profile status.
        status: String,
        /// Pinned to the top.
        pinned: bool,
        /// No notifications.
        muted: bool,
        /// False if they don't take messages from you. See [`ConversationHead::may_send`].
        can_send: Option<bool>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }

    /// A message.
    pub struct Message(id: MessageId = "The message.") {
        /// The random id its sender gave it. That's how you recognize your own message you already show.
        client_id: Option<String>,
        /// Its number in the conversation, goes up.
        position: i64,
        /// Who wrote it.
        sender_id: UserId,
        /// The text. Can be empty, then it's just a picture.
        body: String,
        /// Pictures. The same one can be in many messages.
        media: Vec<MediaId>,
        /// The message it answers.
        reply_to: Option<MessageId>,
        /// A short version of that message.
        reply_preview: Option<ReplyPreview>,
        /// Who reacted with what.
        reactions: Vec<MessageReaction>,
        /// Pinned in the conversation.
        pinned: bool,
        /// For your own messages: they've seen it.
        read: bool,
        /// When.
        created_at: Timestamp,
        /// When it was last changed.
        edited_at: Option<Timestamp>,
        /// Deleted for everyone.
        deleted_at: Option<Timestamp>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }

    /// The quoted bit above an answer.
    pub struct ReplyPreview {
        /// Who wrote the original.
        sender_id: UserId,
        /// Its number, for jumping there.
        position: i64,
        /// Its text.
        body: String,
        /// Its first picture.
        media_id: Option<MediaId>,
        /// It's gone.
        deleted: bool,
    }

    /// One person's reaction to a message.
    pub struct MessageReaction {
        /// Who.
        account_id: UserId,
        /// The emoji.
        reaction: String,
    }

    /// A piece of a conversation.
    pub struct MessagePage {
        /// Who you're talking to.
        conversation: ConversationHead,
        /// Oldest first.
        messages: Vec<Message>,
        /// Pinned messages. `None` if the server didn't say.
        pins: Option<Vec<Message>>,
        /// Number of the newest event, the socket continues from it.
        cursor: Option<i64>,
        /// There are older messages, ask for the ones before this position.
        next_before: Option<i64>,
    }
}

impl ConversationHead {
    /// Can you write to them. Yes, unless the server says no.
    pub fn may_send(&self) -> bool {
        self.can_send != Some(false)
    }
}

// notifications

model! {
    /// Unread counters.
    pub struct Counts {
        /// Messages.
        messages: i64,
        /// Friend requests.
        friends: i64,
        /// Relationship requests.
        relationships: i64,
        /// Comments, likes and the rest.
        activity: i64,
    }

    /// Something that happened.
    pub struct Notification(id: NotificationId = "For marking it.") {
        /// The tab it's on.
        category: NotificationCategory,
        /// What happened.
        kind: NotificationKind,
        /// Where a click goes, an address on the site like `/requests`.
        path: String,
        /// When.
        created_at: Timestamp,
        /// When it was shown.
        seen_at: Option<Timestamp>,
        /// When it was opened.
        read_at: Option<Timestamp>,
        /// Who did it.
        actor_id: Option<UserId>,
        /// Their nick.
        username: Option<String>,
        /// Their name.
        display_name: Option<String>,
        /// Their photo. The server doesn't always send it.
        avatar_id: Option<MediaId>,
        /// Has a check mark.
        verified: bool,
        /// Has a supporter's badge.
        support_badge: bool,
        /// Words from the site itself, shown instead of the usual line.
        service_message: Option<String>,
        /// Fields this version doesn't know.
        #[serde(flatten)]
        extra: Map<String, Value>,
    }

    /// A page of notifications.
    pub struct Notifications {
        /// Newest first.
        items: Vec<Notification>,
        /// There are older ones, ask for those before this.
        next_before: Option<NotificationId>,
    }

    /// Which notifications you want.
    pub struct NotificationSettings {
        /// Messages.
        messages: bool,
        /// Friend requests.
        friends: bool,
        /// Relationship requests.
        relationships: bool,
        /// Comments, likes and the rest.
        activity: bool,
        /// Show who it is and what they wrote.
        previews: bool,
    }
}

impl Notification {
    /// For things on posts: where and what. `blog.liked` gives `("blog", "liked")`. The first part can also be
    /// `profile` or `feed`.
    pub fn about(&self) -> Option<(&str, &str)> {
        match &self.kind {
            NotificationKind::Other(s) => s.split_once('.'),
            _ => None,
        }
    }
}

// everything else

model! {
    /// An upload and how far it is.
    pub struct MediaStatus(id: MediaId = "The picture.") {
        /// How far.
        state: MediaState,
    }

    /// What you get for a report. Keep the code to yourself, it opens the case.
    pub struct ReportReceipt(case_code: Secret = "For [`Reports::status`](crate::Reports::status).") {
    }

    /// Where your report stands.
    pub struct ReportProgress(status: ReportStatus = "Open, resolved or dismissed.") {
        /// When it was decided.
        decided_at: Option<Timestamp>,
        /// What the moderator wrote.
        decision_note: Option<String>,
    }

    /// Where donations go.
    pub struct Donations {
        /// The main option.
        #[serde(flatten)]
        main: DonationAddress,
        /// All of them.
        options: Vec<DonationAddress>,
    }

    /// One way to donate. The site warns if an address changes while you look at it, do the same.
    pub struct DonationAddress {
        /// The currency.
        asset: String,
        /// The network.
        network: String,
        /// The address.
        address: String,
        /// A qr code, a data url with a png.
        image: String,
    }
}
