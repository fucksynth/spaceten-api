//! Shows unread counters as they change. Takes a session you already have from the `SPACETEN_SESSION` variable, in the
//! form `Session::expose_cookie_header` gives: `cargo run --example inbox`

use spaceten_api::{Client, InboxUpdate, Session, SocketOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let saved = std::env::var("SPACETEN_SESSION").map_err(|_| "put a session into SPACETEN_SESSION")?;
    let site = Client::builder().session(Session::from_cookie_header(&saved)?).build()?;
    println!("signed in as {}", site.auth().me()?.username);
    for u in site.inbox_socket(SocketOptions::inbox())?.iter() {
        match u {
            InboxUpdate::Changed { counts: Some(c), .. } => {
                println!("{} messages, {} requests, {} other", c.messages, c.friends + c.relationships, c.activity)
            }
            InboxUpdate::Down => println!("lost the connection, coming back"),
            InboxUpdate::End(why) => println!("that's it: {why:?}"),
            _ => {}
        }
    }
    Ok(())
}
