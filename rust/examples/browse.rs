//! Looks around without signing in: `cargo run --example browse -- [username]`

use spaceten_api::{Client, CommentsOn, EntriesQuery, EntryKind, PeopleQuery, PeopleView, Result};
use std::time::Duration;

fn main() -> Result<()> {
    let site = Client::new()?;

    println!("online now:");
    for p in site.people().list(&PeopleQuery::new().view(PeopleView::Online).limit(5))? {
        println!("  {} (@{})", p.display_name, p.username);
    }

    println!("fresh blogs:");
    // a little pause between pages, the site is small
    let blogs = site.entries().iter(&EntriesQuery::new(EntryKind::Blog)).pause(Duration::from_secs(1));
    for e in blogs.take(5) {
        let e = e?;
        println!("  {}, by {}, {} comments", e.title, e.display_name, e.comment_count);
    }

    if let Some(who) = std::env::args().nth(1) {
        let p = site.people().get(&who)?;
        println!("{}: {} friends, {} views, mood: {}", p.display_name, p.friend_count, p.views_count, p.mood);
        let c = site.comments().threads(&CommentsOn::profile(&who), 1)?;
        println!("  {} comments on the profile", c.total);
    }
    Ok(())
}
