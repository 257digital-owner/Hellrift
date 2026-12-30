//! The Inter-Dimensional Plane for the program on a PC, which has no page beside it: the player's own browser is asked to
//! open it, and what is won there comes home through a door on this machine that only this one visit knows.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::time::Duration;

/// Where the Plane is. Nothing but the hero's class, strength and blessings goes along.
const PLANE: &str = "https://257digital-owner.github.io/Hellrift/3d/";

/// The door a visitor to the Plane comes home by.
pub struct Way {
    door: TcpListener,
    word: String,
}

impl Way {
    /// Opens the door, and the browser on the far side of it.
    pub fn open(level: u32, hero: &str) -> Option<Self> {
        let door = TcpListener::bind(("127.0.0.1", 0)).ok()?;
        door.set_nonblocking(true).ok()?;
        let port = door.local_addr().ok()?.port();
        // From the clock and from where this lies in memory: enough that no other page can guess it.
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        let word = format!("{:016x}", (now ^ (&raw const door as u64).rotate_left(29)).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let address = format!("{PLANE}?gate={level}&hero={}&home={port}-{word}", hero.replace(' ', "%20"));
        browse(&address).then_some(Self { door, word })
    }

    /// What was brought home, once somebody has come through.
    pub fn back(&self) -> Option<String> {
        while let Ok((mut caller, _)) = self.door.accept() {
            if let Some(said) = self.hear(&mut caller) {
                return Some(said);
            }
        }
        None
    }

    fn hear(&self, caller: &mut TcpStream) -> Option<String> {
        caller.set_nonblocking(false).ok()?;
        caller.set_read_timeout(Some(Duration::from_millis(400))).ok()?;
        let mut asked = [0u8; 8192];
        let n = caller.read(&mut asked).ok()?;
        let said = brought(&String::from_utf8_lossy(&asked[..n]), &self.word);
        let (code, words) = if said.is_some() { ("200 OK", "You are back in the Reach. You can close this page and go on in the game.") } else { ("404 Not Found", "There is nothing here.") };
        let page = format!("<!doctype html><meta charset=utf-8><title>Hellrift</title><body style='background:#0b0610;color:#f4e6c8;font:24px Georgia,serif;text-align:center;padding-top:30vh'>{words}<script>setTimeout(function(){{window.close()}},1500)</script>");
        let _ = write!(caller, "HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{page}", page.len());
        said
    }
}

/// Reads `GET /<word>?done=<what was done> HTTP/1.1`, if it is that.
fn brought(request: &str, word: &str) -> Option<String> {
    let path = request.strip_prefix("GET /")?.split_whitespace().next()?;
    let done = path.strip_prefix(word)?.strip_prefix("?done=")?;
    let mut out = String::new();
    let mut rest = done.chars();
    while let Some(c) = rest.next() {
        match c {
            '%' => {
                let code: String = rest.by_ref().take(2).collect();
                out.push(char::from(u8::from_str_radix(&code, 16).ok().filter(u8::is_ascii)?));
            }
            '+' => out.push(' '),
            c => out.push(c),
        }
    }
    Some(out)
}

/// Asks the system to show an address in the player's browser.
fn browse(address: &str) -> bool {
    let (program, first): (&str, &[&str]) = if cfg!(windows) { ("rundll32", &["url.dll,FileProtocolHandler"]) } else if cfg!(target_os = "macos") { ("open", &[]) } else { ("xdg-open", &[]) };
    Command::new(program).args(first).arg(address).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_who_knows_the_word_comes_home() {
        let ask = |path: &str| brought(&format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"), "abc123");
        assert_eq!(ask("/abc123?done=Monk%202%2031%20won%3BMonk%203%209%20left").as_deref(), Some("Monk 2 31 won;Monk 3 9 left"));
        assert_eq!(ask("/abc123?done=").as_deref(), Some(""));
        assert!(ask("/wrong?done=Monk%202%2031%20won").is_none() && ask("/favicon.ico").is_none() && ask("/abc123?done=%zz").is_none());
        assert!(brought("POST /abc123?done=x HTTP/1.1", "abc123").is_none());
    }

    #[test]
    fn what_is_said_at_the_door_is_heard_and_answered() {
        let way = Way { door: TcpListener::bind(("127.0.0.1", 0)).expect("a free door"), word: "w0rd".to_owned() };
        way.door.set_nonblocking(true).expect("it does not wait");
        assert!(way.back().is_none());
        let at = way.door.local_addr().expect("it has a place");
        let caller = std::thread::spawn(move || {
            let mut line = TcpStream::connect(at).expect("open");
            write!(line, "GET /w0rd?done=Monk%201%2020%20won HTTP/1.1\r\n\r\n").expect("said");
            let mut answer = String::new();
            line.read_to_string(&mut answer).expect("answered");
            answer
        });
        let said = (0..200).find_map(|_| { std::thread::sleep(Duration::from_millis(5)); way.back() });
        assert_eq!(said.as_deref(), Some("Monk 1 20 won"));
        assert!(caller.join().expect("it went well").starts_with("HTTP/1.1 200"));
    }
}
