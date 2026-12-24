use crate::http::{Method, Request};
use crate::limits::UPLOAD_BYTES;
use crate::socket::random;
use crate::*;
use std::time::Duration;

/// Pictures. From [`Client::media`].
#[derive(Debug, Clone, Copy)]
pub struct Media<'a>(pub(crate) &'a Client);

/// A downloaded picture.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Picture {
    /// Its type, usually `image/webp`.
    pub content_type: String,
    /// The file.
    pub bytes: Vec<u8>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({}, {} bytes)", self.content_type, self.bytes.len())
    }
}

/// How long to wait for the server to process an upload. The default is what the site does: 10 looks 450 ms apart,
/// then 25 more 950 ms apart, about half a minute.
#[derive(Debug, Clone)]
pub struct Patience {
    /// How many times to look.
    pub tries: u32,
    /// Pause before each of the first 10.
    pub first: Duration,
    /// Pause before the rest.
    pub then: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Patience { tries: 35, first: Duration::from_millis(450), then: Duration::from_millis(950) }
    }
}

impl Media<'_> {
    /// Uploads a picture and waits until the server has processed it. The id then goes into a message, a comment, a
    /// post or a profile. Until it's attached to something only you can see the picture.
    ///
    /// Takes jpeg, png, webp and gif up to 10 MiB. The server turns everything into a still webp, animations lose
    /// all frames but one. *Source: in use.*
    pub fn upload(&self, file: &[u8]) -> Result<MediaId> {
        let id = self.upload_only(file)?;
        self.wait(&id, &Patience::default())?;
        Ok(id)
    }

    /// Uploads without waiting. You can't use the id before [`wait`](Self::wait) is happy with it.
    pub fn upload_only(&self, file: &[u8]) -> Result<MediaId> {
        // the type is in the first bytes. a file name would only tell the server things it doesn't need
        let kind = match file {
            [0xff, 0xd8, 0xff, ..] => Some(("jpeg", "jpg")),
            [0x89, b'P', b'N', b'G', ..] => Some(("png", "png")),
            [b'G', b'I', b'F', b'8', ..] => Some(("gif", "gif")),
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some(("webp", "webp")),
            _ => None,
        };
        let (kind, ext) = kind.ok_or_else(|| Error::invalid("picture", "only jpeg, png, webp and gif"))?;
        self.0.check(|| match file.len() > UPLOAD_BYTES {
            true => Err(Error::invalid("picture", "more than 10 MiB")),
            false => Ok(()),
        })?;
        let mark = format!("----spaceten{:016x}{:016x}", random(), random());
        let mut body = format!(
            "--{mark}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"picture.{ext}\"\r\n\
             Content-Type: image/{kind}\r\n\r\n"
        )
        .into_bytes();
        body.extend(file);
        body.extend(format!("\r\n--{mark}--\r\n").bytes());
        let r = Request::to(Method::Post, "/media", &[])?.raw(format!("multipart/form-data; boundary={mark}"), body);
        #[derive(serde::Deserialize)]
        struct New {
            id: MediaId,
        }
        self.0.json::<New>(r).map(|n| n.id)
    }

    /// How far the server is. Only for your own pictures. *Source: in use.*
    pub fn status(&self, id: &MediaId) -> Result<MediaStatus> {
        self.0.json(Request::get("/media/{}/status", &[id.as_str()])?)
    }

    /// Waits until a picture is ready. A hiccup on the way doesn't end the waiting.
    pub fn wait(&self, id: &MediaId, p: &Patience) -> Result<()> {
        for i in 0..p.tries {
            std::thread::sleep(if i < 10 { p.first } else { p.then });
            match self.status(id) {
                Ok(s) if s.state == MediaState::Ready => return Ok(()),
                Ok(s) if s.state == MediaState::Rejected => return Err(Error::MediaRejected(id.clone())),
                Err(e) if !e.is_temporary() => return Err(e),
                _ => {}
            }
        }
        Err(Error::MediaPending(id.clone()))
    }

    /// Downloads a picture. You can see it if you can see what it's attached to. *Source: live.*
    pub fn get(&self, id: &MediaId) -> Result<Picture> {
        self.picture("/media/{}", id.as_str())
    }

    /// The photo of someone you blocked, the usual one isn't given out anymore. A 404 if you haven't blocked
    /// them. *Source: site code.*
    pub fn blocked_avatar(&self, who: &UserId) -> Result<Picture> {
        self.picture("/media/blocked-avatar/{}", who.as_str())
    }

    pub(crate) fn picture(&self, path: &str, id: &str) -> Result<Picture> {
        let (content_type, bytes) = self.0.picture(Request::get(path, &[id])?)?;
        Ok(Picture { content_type, bytes })
    }

    /// The address of a picture, for an `<img>`. Anything that isn't public also needs the session.
    pub fn url(&self, id: &MediaId) -> String {
        format!("{}/api/v1/media/{id}", self.0.site())
    }
}
