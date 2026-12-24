use crate::Result;
use std::collections::{HashSet, VecDeque};
use std::time::Duration;

pub(crate) struct Batch<T> {
    pub items: Vec<T>,
    pub more: bool,
}

type Fetch<T> = Box<dyn FnMut() -> Result<Batch<T>> + Send>;

/// Walks through a list page by page. The next page is only fetched when you get there.
///
/// Lists move while you read them, so the same item can show up on two pages. It's given out once.
/// After an error the walk is over, start a new one to try again.
pub struct Paged<T> {
    fetch: Fetch<T>,
    key: fn(&T) -> &str,
    seen: HashSet<String>,
    ready: VecDeque<T>,
    pause: Duration,
    started: bool,
    more: bool,
}

impl<T> Paged<T> {
    pub(crate) fn new(key: fn(&T) -> &str, fetch: impl FnMut() -> Result<Batch<T>> + Send + 'static) -> Self {
        Paged {
            fetch: Box::new(fetch),
            key,
            seen: HashSet::new(),
            ready: VecDeque::new(),
            pause: Duration::ZERO,
            started: false,
            more: true,
        }
    }

    /// Wait this long before each page after the first. Please do, if you're going to read a lot.
    pub fn pause(mut self, d: Duration) -> Self {
        self.pause = d;
        self
    }
}

impl<T> Iterator for Paged<T> {
    type Item = Result<T>;

    fn next(&mut self) -> Option<Self::Item> {
        while self.ready.is_empty() {
            if !self.more {
                return None;
            }
            if std::mem::replace(&mut self.started, true) && !self.pause.is_zero() {
                std::thread::sleep(self.pause);
            }
            match (self.fetch)() {
                Ok(b) => {
                    // an empty page is the end, whatever the server says. otherwise we could spin forever
                    self.more = b.more && !b.items.is_empty();
                    let (seen, key) = (&mut self.seen, self.key);
                    self.ready.extend(b.items.into_iter().filter(|x| seen.insert(key(x).to_owned())));
                }
                Err(e) => {
                    self.more = false;
                    return Some(Err(e));
                }
            }
        }
        self.ready.pop_front().map(Ok)
    }
}

impl<T> std::fmt::Debug for Paged<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Paged").field("ready", &self.ready.len()).field("more", &self.more).finish_non_exhaustive()
    }
}
