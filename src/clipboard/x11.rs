use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

use super::{ClipboardBackend, ContentType};

const TIMEOUT_MS: u64 = 2000;
const POLL_SLEEP_MS: u64 = 5;

struct X11Atoms {
    clipboard: Atom,
    targets: Atom,
    utf8_string: Atom,
    text_plain_utf8: Atom,
    image_png: Atom,
    image_bmp: Atom,
    incr: Atom,
    property: Atom,
}

pub struct X11Clipboard {
    conn: Mutex<RustConnection>,
    helper_window: Window,
    atoms: X11Atoms,
}

impl X11Clipboard {
    pub fn new() -> Result<Self> {
        let (conn, screen_num) =
            x11rb::connect(None).context("Failed to connect to X11 display")?;
        let screen = &conn.setup().roots[screen_num];
        let root = screen.root;

        let atoms = X11Atoms {
            clipboard: intern_atom(&conn, b"CLIPBOARD")?,
            targets: intern_atom(&conn, b"TARGETS")?,
            utf8_string: intern_atom(&conn, b"UTF8_STRING")?,
            text_plain_utf8: intern_atom(&conn, b"text/plain;charset=utf-8")?,
            image_png: intern_atom(&conn, b"image/png")?,
            image_bmp: intern_atom(&conn, b"image/bmp")?,
            incr: intern_atom(&conn, b"INCR")?,
            property: intern_atom(&conn, b"DEBCLIP")?,
        };

        let helper_window = conn.generate_id().context("generate_id")?;
        conn.create_window(
            0, // depth = CopyFromParent
            helper_window,
            root,
            0, // x
            0, // y
            1, // width
            1, // height
            0, // border_width
            WindowClass::INPUT_ONLY,
            0, // visual = CopyFromParent
            &CreateWindowAux::new(),
        )
        .context("create helper window")?;
        conn.flush()?;

        Ok(Self {
            conn: Mutex::new(conn),
            helper_window,
            atoms,
        })
    }

    fn read_selection(&self, target: Atom) -> Result<Option<Vec<u8>>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| anyhow::anyhow!("Mutex poisoned: {e}"))?;

        let owner_reply = conn
            .get_selection_owner(self.atoms.clipboard)
            .context("get_selection_owner")?
            .reply()?;
        if owner_reply.owner == 0 {
            return Ok(None);
        }

        conn.convert_selection(
            self.helper_window,
            self.atoms.clipboard,
            target,
            self.atoms.property,
            0u32, // CURRENT_TIME
        )
        .context("convert_selection")?;
        conn.flush().context("flush")?;

        let start = Instant::now();
        loop {
            if start.elapsed() > Duration::from_millis(TIMEOUT_MS) {
                return Ok(None);
            }

            if let Ok(Some(event)) = conn.poll_for_event() {
                if let Event::SelectionNotify(sev) = event {
                    if sev.requestor == self.helper_window && sev.selection == self.atoms.clipboard
                    {
                        let property = match sev.property {
                            p if p != 0 => p,
                            _ => return Ok(None),
                        };
                        return self.read_property(&conn, property);
                    }
                }
                continue;
            }

            std::thread::sleep(Duration::from_millis(POLL_SLEEP_MS));
        }
    }

    fn read_property(&self, conn: &RustConnection, property: Atom) -> Result<Option<Vec<u8>>> {
        let reply = conn
            .get_property(
                false,
                self.helper_window,
                property,
                AtomEnum::ANY,
                0,
                0x1FFFFFFF,
            )
            .context("get_property")?
            .reply()?;

        if reply.length == 0 {
            return Ok(Some(Vec::new()));
        }

        if reply.type_ == self.atoms.incr {
            return self.read_property_incr(conn, property);
        }

        let data: Vec<u8> = reply.value;
        Ok(Some(data))
    }

    fn read_property_incr(&self, conn: &RustConnection, property: Atom) -> Result<Option<Vec<u8>>> {
        conn.delete_property(self.helper_window, property)
            .context("delete_property (incr ack)")?;
        conn.flush()?;

        let start = Instant::now();
        let mut data = Vec::new();

        loop {
            if start.elapsed() > Duration::from_millis(TIMEOUT_MS * 3) {
                return Ok(None);
            }

            if let Ok(Some(event)) = conn.poll_for_event() {
                if let Event::PropertyNotify(pnev) = event {
                    if pnev.window == self.helper_window
                        && pnev.atom == property
                        && pnev.state == Property::NEW_VALUE
                    {
                        let chunk_reply = conn
                            .get_property(
                                false,
                                self.helper_window,
                                property,
                                AtomEnum::ANY,
                                0,
                                0x1FFFFFFF,
                            )
                            .context("get_property incr chunk")?
                            .reply()?;

                        if chunk_reply.length == 0 {
                            return Ok(Some(data));
                        }

                        let value: Vec<u8> = chunk_reply.value;
                        data.extend_from_slice(&value);

                        conn.delete_property(self.helper_window, property)
                            .context("delete_property incr chunk")?;
                        conn.flush()?;
                    }
                }
                continue;
            }

            std::thread::sleep(Duration::from_millis(POLL_SLEEP_MS));
        }
    }

    fn get_targets(&self) -> Result<Vec<Atom>> {
        match self.read_selection(self.atoms.targets)? {
            Some(bytes) => {
                let mut atoms = Vec::new();
                for chunk in bytes.chunks(4) {
                    if chunk.len() == 4 {
                        atoms.push(u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                    }
                }
                Ok(atoms)
            }
            None => Ok(Vec::new()),
        }
    }

    fn has_target(&self, target: Atom) -> bool {
        self.get_targets()
            .map(|atoms| atoms.contains(&target))
            .unwrap_or(false)
    }
}

fn intern_atom(conn: &RustConnection, name: &[u8]) -> Result<Atom> {
    let atom_name = std::str::from_utf8(name).unwrap_or("<invalid utf8>");
    let reply = conn
        .intern_atom(false, name)
        .with_context(|| format!("intern atom {atom_name}"))?
        .reply()
        .with_context(|| format!("reply for atom {atom_name}"))?;
    Ok(reply.atom)
}

impl ClipboardBackend for X11Clipboard {
    fn get_text(&self) -> Result<String> {
        let target = if self.has_target(self.atoms.utf8_string) {
            self.atoms.utf8_string
        } else {
            self.atoms.text_plain_utf8
        };

        match self.read_selection(target)? {
            Some(bytes) => {
                let s = String::from_utf8_lossy(&bytes).into_owned();
                Ok(s)
            }
            None => Ok(String::new()),
        }
    }

    fn get_image(&self) -> Result<Option<Vec<u8>>> {
        if self.has_target(self.atoms.image_png) {
            self.read_selection(self.atoms.image_png)
        } else {
            Ok(None)
        }
    }

    fn set_text(&self, text: &str) -> Result<()> {
        let result = std::process::Command::new("xclip")
            .args(["-selection", "clipboard"])
            .stdin(std::process::Stdio::piped())
            .spawn();
        match result {
            Ok(mut child) => {
                use std::io::Write;
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(text.as_bytes())?;
                }
                child.wait()?;
                Ok(())
            }
            Err(e) => anyhow::bail!("xclip not found: {e}. Install: sudo apt install xclip"),
        }
    }

    fn set_image(&self, data: &[u8]) -> Result<()> {
        let result = std::process::Command::new("xclip")
            .args(["-selection", "clipboard", "-t", "image/png"])
            .stdin(std::process::Stdio::piped())
            .spawn();
        match result {
            Ok(mut child) => {
                use std::io::Write;
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(data)?;
                }
                child.wait()?;
                Ok(())
            }
            Err(e) => anyhow::bail!("xclip not found: {e}. Install: sudo apt install xclip"),
        }
    }

    fn content_type(&self) -> Result<ContentType> {
        let targets = self.get_targets()?;
        if targets.is_empty() {
            return Ok(ContentType::Empty);
        }

        if targets.contains(&self.atoms.image_png) || targets.contains(&self.atoms.image_bmp) {
            return Ok(ContentType::Image);
        }

        if targets.contains(&self.atoms.utf8_string)
            || targets.contains(&self.atoms.text_plain_utf8)
        {
            return Ok(ContentType::Text);
        }

        match self.get_text() {
            Ok(s) if !s.is_empty() => Ok(ContentType::Text),
            _ => Ok(ContentType::Empty),
        }
    }

    fn content_hash(&self) -> Result<Option<String>> {
        let ct = self.content_type()?;
        let bytes = match ct {
            ContentType::Text => self.get_text()?.into_bytes(),
            ContentType::Image => match self.get_image()? {
                Some(d) => d,
                None => return Ok(None),
            },
            ContentType::Empty => return Ok(None),
        };
        let hash = Sha256::digest(&bytes);
        Ok(Some(hex::encode(hash)))
    }
}

impl Drop for X11Clipboard {
    fn drop(&mut self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.destroy_window(self.helper_window);
            let _ = conn.flush();
        }
    }
}
