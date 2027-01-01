//! Which app opens what. Files and links use `xdg-mime`, so choices land in the
//! standard `mimeapps.list` that `xdg-open` and every desktop read. The terminal
//! has no finished standard; `bd_desktop::default_terminal` follows the proposal.
use bd_desktop::{catalog, default_terminal};
use std::process::{Command, Stdio};

/// One thing to open, such as web links.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    pub name: &'static str,
    /// An app is offered if it opens the first, and is given each it can open.
    types: &'static [&'static str],
    /// And any other type starting like this.
    family: Option<&'static str>,
}
const fn kind(
    name: &'static str,
    types: &'static [&'static str],
    family: Option<&'static str>,
) -> Kind {
    Kind {
        name,
        types,
        family,
    }
}
pub const TERMINAL: Kind = kind("Terminal", &[], None);
pub const KINDS: [Kind; 9] = [
    kind(
        "Web links",
        &[
            "x-scheme-handler/https",
            "x-scheme-handler/http",
            "text/html",
            "application/xhtml+xml",
        ],
        None,
    ),
    TERMINAL,
    kind("Folders", &["inode/directory"], None),
    kind("Email", &["x-scheme-handler/mailto"], None),
    kind(
        "Torrents",
        &["x-scheme-handler/magnet", "application/x-bittorrent"],
        None,
    ),
    kind("Text", &["text/plain"], Some("text/")),
    kind("Images", &["image/png"], Some("image/")),
    kind("PDF", &["application/pdf"], None),
    kind("Video", &["video/mp4"], Some("video/")),
];
/// Text by name, but pages, appointments and contacts to people.
const NOT_TEXT: [&str; 5] = [
    "text/html",
    "text/calendar",
    "text/vcard",
    "text/x-vcard",
    "text/directory",
];
impl Kind {
    /// Those of an app's declared types this covers.
    fn covered(&self, declared: &str) -> Vec<String> {
        let wanted = |t: &&str| {
            self.types.contains(t)
                || self
                    .family
                    .is_some_and(|family| t.starts_with(family) && !NOT_TEXT.contains(t))
        };
        let types = declared.split(';').map(str::trim).filter(wanted);
        types.map(str::to_owned).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub id: String,
    pub name: String,
}
/// What opens one kind now, and what else could.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub kind: Kind,
    pub current: Option<App>,
    pub apps: Vec<App>,
}

fn run(program: &str, args: &[&str]) -> Result<String, &'static str> {
    let output = Command::new("/usr/bin/timeout")
        .args(["--kill-after=1s", "10s", program])
        .args(args)
        .env("LC_ALL", "C")
        .env_remove("BD_CONTROL_TOKEN")
        .env_remove("BD_CONTROL_SOCKET")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "xdg-utils is not installed")?;
    if !output.status.success() || output.stdout.len() > 64 * 1024 {
        return Err("The system could not read or save default apps");
    }
    String::from_utf8(output.stdout).map_err(|_| "Unreadable default app")
}
fn xdg_mime(args: &[&str]) -> Result<String, &'static str> {
    run("/usr/bin/xdg-mime", args)
}
/// Every app linked to this kind, also those a person added themself.
fn linked(kind: &Kind) -> Vec<String> {
    let listed = run("/usr/bin/gio", &["mime", kind.types[0]]).unwrap_or_default();
    listed
        .lines()
        .filter_map(|line| line.strip_prefix('\t'))
        .map(|id| id.trim().to_owned())
        .collect()
}
fn current(kind: &Kind) -> Option<String> {
    let id = xdg_mime(&["query", "default", kind.types[0]]).ok()?;
    Some(id.trim().to_owned()).filter(|id| !id.is_empty())
}
/// A name for a default that is not offered, such as a helper hidden from menus.
fn named(id: String) -> App {
    let name = catalog::xdg_roots()
        .iter()
        .find_map(|root| catalog::entry_value(&root.join(&id), "Name"));
    App {
        name: name.unwrap_or_else(|| id.trim_end_matches(".desktop").to_owned()),
        id,
    }
}
/// Installed apps with the types they say they open.
fn handlers() -> Vec<(App, String)> {
    let found = catalog::discover(&catalog::xdg_roots()).applications;
    found
        .into_iter()
        .filter_map(|app| {
            let types = catalog::entry_value(&app.source, "MimeType").unwrap_or_default();
            // xdg-open gives no terminal to an app that needs one.
            if catalog::entry_value(&app.source, "Terminal").as_deref() == Some("true") {
                return None;
            }
            let app = App {
                id: app.id,
                name: app.name,
            };
            Some((app, types))
        })
        .collect()
}
fn able(kind: &Kind, linked: &[String], app: &App, types: &str) -> bool {
    types.split(';').any(|t| t.trim() == kind.types[0]) || linked.contains(&app.id)
}

pub fn load() -> Vec<Choice> {
    let handlers = handlers();
    let files = |kind: Kind| {
        let linked = linked(&kind);
        let apps: Vec<App> = handlers
            .iter()
            .filter(|(app, types)| able(&kind, &linked, app, types))
            .map(|(app, _)| app.clone())
            .collect();
        let current = current(&kind).map(|id| {
            let known = apps.iter().find(|app| app.id == id).cloned();
            known.unwrap_or_else(|| named(id))
        });
        Choice {
            kind,
            current,
            apps,
        }
    };
    let terminal = || {
        let installed = default_terminal::installed();
        let app = |app: &catalog::Application| App {
            id: app.id.clone(),
            name: app.name.clone(),
        };
        Choice {
            kind: TERMINAL,
            current: default_terminal::current(&installed).map(app),
            apps: installed.iter().map(app).collect(),
        }
    };
    KINDS
        .into_iter()
        .map(|kind| {
            if kind == TERMINAL {
                terminal()
            } else {
                files(kind)
            }
        })
        .collect()
}

/// Open this kind with that app from now on, and check that it took.
pub fn choose(kind: &Kind, id: &str) -> Result<(), String> {
    if *kind == TERMINAL {
        return default_terminal::choose(id).map_err(|error| error.to_string());
    }
    let (handlers, linked) = (handlers(), linked(kind));
    let (_, types) = handlers
        .iter()
        .find(|(app, types)| app.id == id && able(kind, &linked, app, types))
        .ok_or("That app is no longer installed")?;
    let mut types = kind.covered(types);
    if !types.iter().any(|t| t == kind.types[0]) {
        types.push(kind.types[0].into());
    }
    let mut args = vec!["default", id];
    args.extend(types.iter().map(String::as_str));
    xdg_mime(&args)?;
    if current(kind).as_deref() == Some(id) {
        Ok(())
    } else {
        Err("Saved, but another setting takes priority".into())
    }
}

/// Synthetic choices for pictures and tests.
pub fn fixture() -> Vec<Choice> {
    let app = |name: &str| App {
        id: format!("{name}.desktop"),
        name: name.into(),
    };
    KINDS
        .into_iter()
        .map(|kind| Choice {
            kind,
            current: (kind.name != "Email").then(|| app("Sample")),
            apps: match kind.name {
                "Email" => vec![],
                _ => vec![app("Another"), app("Sample")],
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_gets_only_what_it_opens_of_that_kind() {
        let of = |name: &str, types: &str| {
            let kind = KINDS.iter().find(|k| k.name == name).unwrap();
            let app = App {
                id: "a.desktop".into(),
                name: "A".into(),
            };
            (able(kind, &[], &app, types), kind.covered(types).join(" "))
        };
        let editor = "text/plain;text/x-rust;text/html;application/json;";
        assert_eq!(of("Text", editor), (true, "text/plain text/x-rust".into()));
        assert!(!of("Web links", editor).0);
        let browser = "text/html;x-scheme-handler/http;x-scheme-handler/https;image/png";
        assert_eq!(
            of("Web links", browser),
            (
                true,
                "text/html x-scheme-handler/http x-scheme-handler/https".into()
            )
        );
        assert_eq!(of("Images", browser), (true, "image/png".into()));
        let player = "video/mp4;video/webm;audio/mpeg";
        assert_eq!(of("Video", player), (true, "video/mp4 video/webm".into()));
    }
}
