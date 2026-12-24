use crate::http::{Method, Request, typed};
use crate::limits::filled;
use crate::macros::model;
use crate::*;
use serde_json::{Map, Value, json};

/// Signing in and out, the account, sessions, two-factor. From [`Client::auth`].
#[derive(Debug, Clone, Copy)]
pub struct Auth<'a>(pub(crate) &'a Client);

/// A captcha to show to a person. There's nothing here to solve it with, on purpose.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[non_exhaustive]
pub struct Captcha {
    /// Which captcha this is.
    pub id: String,
    /// The picture as a data url, ready for an `<img>`. It's 128x37.
    pub image: String,
}

impl Captcha {
    /// The picture as a file: its type (`image/png`) and bytes. `None` if the site sent something unusual.
    pub fn picture(&self) -> Option<(&str, Vec<u8>)> {
        let (kind, data) = self.image.strip_prefix("data:")?.split_once(";base64,")?;
        Some((kind, unbase64(data)?))
    }

    /// What the person typed. A captcha works once, so this uses it up. After any attempt get a new one.
    pub fn answer(self, text: &str) -> CaptchaAnswer {
        CaptchaAnswer { captcha_id: self.id, captcha: text.trim().to_owned() }
    }
}

/// An answered captcha, good for one call.
#[derive(Debug)]
pub struct CaptchaAnswer {
    captcha_id: String,
    captcha: String,
}

impl CaptchaAnswer {
    pub(crate) fn put(self, body: &mut Value) {
        body["captcha_id"] = self.captcha_id.into();
        body["captcha"] = self.captcha.into();
    }
}

/// The server wants a code: from an authenticator app or from an e-mail. Pass this along with the code.
#[derive(Debug, Clone)]
pub struct Ticket(Secret);

/// How signing in went.
#[derive(Debug, Clone)]
#[must_use = "a code may still be needed"]
pub enum Login {
    /// You're in, the client has the session.
    Done(Me),
    /// One more step: ask for the code.
    CodeNeeded(Ticket),
}

/// How changing the account went.
#[derive(Debug, Clone)]
#[must_use = "a code may still be needed"]
pub enum AccountChange {
    /// Done. What came back of the account.
    Done(AccountNames),
    /// One more step: [`Auth::confirm_account`] with the code from the e-mail.
    CodeNeeded(AccountTicket),
}

/// A change of the account waiting for a code.
#[derive(Clone)]
pub struct AccountTicket(Map<String, Value>);

impl std::fmt::Debug for AccountTicket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AccountTicket(<hidden>)")
    }
}

model! {
    /// The public part of the account after a change. Empty if the server didn't send it.
    pub struct AccountNames {
        /// Your nick.
        username: Option<String>,
        /// Your name.
        display_name: Option<String>,
    }

    /// What an authenticator app needs.
    pub struct TwoFactorSetup(ticket: Secret = "For [`Auth::enable_two_factor`].") {
        /// The secret to type in by hand.
        secret: Secret,
        /// The same as a qr code, a data url.
        image: Secret,
    }

    /// A qr code that signs in another device. Anyone who sees it can use it.
    pub struct QrCode(image: Secret = "The picture, a data url.") {
    }
}

/// A new account.
#[derive(Debug, Clone)]
pub struct Registration {
    /// The e-mail.
    pub email: Secret,
    /// The password.
    pub password: Secret,
    /// The name.
    pub display_name: String,
    /// The nick, the server makes one up if it's missing.
    pub username: Option<String>,
    /// The person has read the rules and agrees. That's theirs to say, not the program's.
    pub agree: bool,
}

/// Changes to the account. Leave out what stays.
#[derive(Debug, Clone, Default)]
pub struct AccountUpdate {
    /// The password you have now, always needed.
    pub current_password: Secret,
    /// A new password, 12 to 128 characters.
    pub new_password: Option<Secret>,
    /// A new e-mail.
    pub email: Option<Secret>,
    /// A new nick. The old address of the profile stops working.
    pub username: Option<String>,
    /// A new name.
    pub display_name: Option<String>,
    /// Change nothing, just send a code to confirm the e-mail you have.
    pub verify_email: bool,
    /// The two-factor code, if that's on.
    pub factor: Option<Secret>,
}

fn opt(s: Option<&Secret>) -> Value {
    s.map_or(Value::Null, |s| s.expose().into())
}

fn proof(password: &Secret, factor: Option<&Secret>) -> Value {
    json!({ "current_password": password.expose(), "factor": opt(factor) })
}

impl Auth<'_> {
    fn post(&self, path: &str, body: Value) -> Result<Request> {
        Ok(Request::to(Method::Post, path, &[])?.body(body))
    }

    fn login_step(&self, r: Request) -> Result<Login> {
        let v: Value = self.0.json(r)?;
        match v["ticket"].as_str() {
            Some(t) => Ok(Login::CodeNeeded(Ticket(t.into()))),
            None => typed(v, "POST /auth/login".into()).map(Login::Done),
        }
    }

    /// Who's signed in. [`Error::NotLoggedIn`] if nobody is, so it's also the way to check a saved session.
    /// *Source: live.*
    pub fn me(&self) -> Result<Me> {
        self.0.json(Request::get("/auth/me", &[])?)
    }

    /// A new captcha. Show it to a person. *Source: live.*
    pub fn captcha(&self) -> Result<Captcha> {
        self.0.json(Request::get("/auth/captcha", &[])?)
    }

    /// Signs in. A refused password comes as [`Error::Status`] with the server's words. *Source: in use.*
    pub fn login(&self, email: &str, password: &Secret, captcha: CaptchaAnswer) -> Result<Login> {
        let mut body = json!({ "email": email, "password": password.expose() });
        captcha.put(&mut body);
        self.login_step(self.post("/auth/login", body)?)
    }

    /// The second step of signing in. *Source: in use.*
    pub fn login_code(&self, ticket: &Ticket, code: &str) -> Result<Me> {
        self.0.json(self.post("/auth/login/factor", json!({ "ticket": ticket.0.expose(), "code": code }))?)
    }

    /// Makes an account. *Source: site code.*
    pub fn register(&self, new: &Registration, captcha: CaptchaAnswer) -> Result<Login> {
        let mut body = json!({
            "email": new.email.expose(),
            "password": new.password.expose(),
            "display_name": new.display_name,
            "username": new.username,
            "agree": new.agree,
        });
        captcha.put(&mut body);
        self.login_step(self.post("/auth/register", body)?)
    }

    /// The second step of making an account, with the code from the e-mail. *Source: site code.*
    pub fn register_code(&self, ticket: &Ticket, code: &str) -> Result<Me> {
        self.0.json(self.post("/auth/register/confirm", json!({ "ticket": ticket.0.expose(), "code": code }))?)
    }

    /// Signs out on the server and forgets the session here. If the server can't be reached, the session stays,
    /// so you can try again or call [`Client::clear_session`]. *Source: in use.*
    pub fn logout(&self) -> Result<()> {
        match self.0.done(Request::to(Method::Post, "/auth/logout", &[])?) {
            Ok(()) | Err(Error::NotLoggedIn { .. }) => {
                self.0.session_over();
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    /// Sends a code for a new password to the e-mail. *Source: site code.*
    pub fn reset_password(&self, email: &str, captcha: CaptchaAnswer) -> Result<Ticket> {
        let mut body = json!({ "email": email });
        captcha.put(&mut body);
        self.ticket(self.post("/auth/password/reset", body)?)
    }

    /// Sets the new password. `factor` is the two-factor code, if that's on. *Source: site code.*
    pub fn reset_password_code(
        &self,
        ticket: &Ticket,
        code: &str,
        new_password: &Secret,
        factor: Option<&Secret>,
    ) -> Result<()> {
        let body = json!({
            "ticket": ticket.0.expose(),
            "code": code,
            "new_password": new_password.expose(),
            "factor": opt(factor),
        });
        self.0.done(self.post("/auth/password/reset/confirm", body)?)
    }

    fn ticket(&self, r: Request) -> Result<Ticket> {
        #[derive(serde::Deserialize)]
        struct T {
            ticket: Secret,
        }
        self.0.json::<T>(r).map(|t| Ticket(t.ticket))
    }

    /// Account settings. *Source: live.*
    pub fn account(&self) -> Result<AccountSettings> {
        self.0.json(Request::get("/auth/account", &[])?)
    }

    /// Changes the e-mail, the password or the names. *Source: site code.*
    pub fn update_account(&self, up: &AccountUpdate) -> Result<AccountChange> {
        self.0.check(|| match &up.new_password {
            Some(p) if !(12..=128).contains(&p.expose().encode_utf16().count()) => {
                Err(Error::invalid("new_password", "expected 12 to 128 characters"))
            }
            _ => Ok(()),
        })?;
        let body = json!({
            "current_password": up.current_password.expose(),
            "new_password": opt(up.new_password.as_ref()),
            "email": opt(up.email.as_ref()),
            "username": up.username,
            "display_name": up.display_name,
            "verify_email": up.verify_email,
            "factor": opt(up.factor.as_ref()),
        });
        let r = Request::to(Method::Patch, "/auth/account", &[])?.body(body);
        match self.0.value(r)? {
            Value::Object(m) if m.contains_key("ticket") => Ok(AccountChange::CodeNeeded(AccountTicket(m))),
            v @ Value::Object(_) => typed(v, "PATCH /auth/account".into()).map(AccountChange::Done),
            _ => Ok(AccountChange::Done(AccountNames::default())),
        }
    }

    /// The second step of changing the account. *Source: site code.*
    pub fn confirm_account(&self, ticket: &AccountTicket, code: &str) -> Result<AccountNames> {
        // the site sends back everything that came with the ticket
        let mut body = ticket.0.clone();
        body.insert("code".into(), code.into());
        Ok(self.0.maybe(self.post("/auth/account/confirm", body.into())?)?.unwrap_or_default())
    }

    /// Where you're signed in. *Source: live.*
    pub fn sessions(&self) -> Result<Vec<SignIn>> {
        self.0.json(Request::get("/auth/sessions", &[])?)
    }

    /// Signs out another device. Ending the current one is the same as signing out, use [`logout`](Self::logout)
    /// for that. *Source: in use.*
    pub fn end_session(&self, id: &SessionId) -> Result<()> {
        self.0.done(Request::to(Method::Delete, "/auth/sessions/{}", &[id.as_str()])?)
    }

    /// The first step of two-factor: a secret for an authenticator app. *Source: site code.*
    pub fn set_up_two_factor(&self, password: &Secret) -> Result<TwoFactorSetup> {
        self.0.json(self.post("/auth/2fa/setup", proof(password, None))?)
    }

    /// The second step: a code from the app turns it on. The backup codes are shown this once.
    /// *Source: site code.*
    pub fn enable_two_factor(&self, setup: &TwoFactorSetup, code: &str) -> Result<Vec<Secret>> {
        self.codes("/auth/2fa/enable", json!({ "ticket": setup.ticket.expose(), "code": code }))
    }

    /// New backup codes. The old ones stop working and other devices get signed out. *Source: site code.*
    pub fn new_backup_codes(&self, password: &Secret, factor: Option<&Secret>) -> Result<Vec<Secret>> {
        self.codes("/auth/2fa/backup-codes", proof(password, factor))
    }

    fn codes(&self, path: &str, body: Value) -> Result<Vec<Secret>> {
        #[derive(serde::Deserialize)]
        struct C {
            backup_codes: Vec<Secret>,
        }
        self.0.json::<C>(self.post(path, body)?).map(|c| c.backup_codes)
    }

    /// Turns two-factor off. Other devices get signed out. *Source: site code.*
    pub fn disable_two_factor(&self, password: &Secret, factor: Option<&Secret>) -> Result<()> {
        self.0.done(self.post("/auth/2fa/disable", proof(password, factor))?)
    }

    /// A one-time qr code that signs in another device as you. *Source: in use.*
    pub fn make_qr(&self, factor: Option<&Secret>) -> Result<QrCode> {
        self.0.json(self.post("/auth/qr", json!({ "factor": opt(factor) }))?)
    }

    /// Signs in with what another device's qr code says: the whole link or just the token. *Source: in use.*
    pub fn login_qr(&self, link: &Secret) -> Result<Me> {
        let s = link.expose().trim();
        let token = s.rsplit_once('#').map_or(s, |(_, t)| t);
        self.0.check(|| {
            match token.len() == 43 && token.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) {
                true => Ok(()),
                false => Err(Error::invalid("qr code", "not a sign-in link of this site")),
            }
        })?;
        self.0.json(self.post("/auth/qr/consume", json!({ "token": token }))?)
    }

    /// The first step of deleting the account: sends a code to the e-mail. *Source: site code.*
    pub fn delete_account(&self, password: &Secret, factor: Option<&Secret>) -> Result<Ticket> {
        filled("current_password", password.expose())?;
        self.ticket(self.post("/auth/account/delete", proof(password, factor))?)
    }

    /// The second step. The account is gone for good, there's no way back. *Source: site code.*
    pub fn delete_account_forever(&self, ticket: Ticket, code: &str) -> Result<()> {
        self.0
            .done(self.post("/auth/account/delete/confirm", json!({ "ticket": ticket.0.expose(), "code": code }))?)?;
        self.0.session_over();
        Ok(())
    }
}

/// Plain base64, as in data urls.
fn unbase64(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=');
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for four in s.as_bytes().chunks(4) {
        let mut n = 0u32;
        for b in four {
            let v = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            n = n << 6 | u32::from(v);
        }
        match four.len() {
            4 => out.extend(&n.to_be_bytes()[1..]),
            3 => out.extend(&(n >> 2).to_be_bytes()[2..]),
            2 => out.push((n >> 4) as u8),
            _ => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64() {
        for (a, b) in
            [("", ""), ("Zg==", "f"), ("Zm8=", "fo"), ("Zm9v", "foo"), ("Zm9vYmE=", "fooba"), ("Zm9vYg", "foob")]
        {
            assert_eq!(unbase64(a).unwrap(), b.as_bytes());
        }
        assert_eq!(unbase64("+/+/"), Some(vec![0xfb, 0xff, 0xbf]));
        assert_eq!(unbase64("Z"), None);
        assert_eq!(unbase64("Zm 9"), None);
    }
}
