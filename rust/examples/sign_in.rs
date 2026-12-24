//! Signs in: you look at the captcha and type it yourself. `cargo run --example sign_in`
//!
//! The password shows up while you type it, the standard library can't hide it. A real program should.

use spaceten_api::{Client, Error, Login, Secret};
use std::io::Write;

fn ask(what: &str) -> std::io::Result<String> {
    print!("{what}: ");
    std::io::stdout().flush()?;
    let mut s = String::new();
    std::io::stdin().read_line(&mut s)?;
    Ok(s.trim_end_matches(['\r', '\n']).to_owned())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let site = Client::new()?;
    let email = ask("e-mail")?;
    let password = Secret::from(ask("password")?);
    let login = loop {
        // a captcha works once, so every attempt starts with a new one
        let captcha = site.auth().captcha()?;
        let (_, png) = captcha.picture().ok_or("that's not a picture")?;
        let file = std::env::temp_dir().join("spaceten-captcha.png");
        std::fs::write(&file, png)?;
        let text = ask(&format!("open {} and type what it says", file.display()))?;
        let _ = std::fs::remove_file(&file);
        match site.auth().login(&email, &password, captcha.answer(&text)) {
            Err(Error::CaptchaNeeded { detail }) => println!("{detail}"),
            other => break other?,
        }
    };
    let me = match login {
        Login::Done(me) => me,
        Login::CodeNeeded(ticket) => site.auth().login_code(&ticket, &ask("code")?)?,
    };
    println!("hi, {}", me.display_name);
    // a program would seal site.session() and keep it for next time, see Session. here we just leave
    site.auth().logout()?;
    Ok(())
}
