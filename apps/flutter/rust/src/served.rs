//! Where a root's music is on a server (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step
//! 5, P7 step 6c): its library (one's own, or someone's shared with one), or a folder of its
//! machine; and how the session file and the tabs closed lately name it, so it is opened again as
//! it was: `jackbird-server:<shelf>|<address>` (no shelf: one's own) and
//! `jackbird-server-folder:<address>|<path>` (the path last: it may hold a `|`).

/// A root whose music is on a server.
#[derive(Clone, Debug, PartialEq)]
pub enum Served {
    /// Its library: one's own (no shelf), or someone's shared with one.
    Library { server: String, shelf: Option<u64> },
    /// A folder of its machine, by its path there.
    Folder { server: String, path: String },
}

const LIBRARY_MARK: &str = "jackbird-server:";
const FOLDER_MARK: &str = "jackbird-server-folder:";

impl Served {
    /// How the session names it.
    pub fn mark(&self) -> String {
        match self {
            Served::Library { server, shelf } => format!(
                "{LIBRARY_MARK}{}|{server}",
                shelf.map(|shelf| shelf.to_string()).unwrap_or_default()
            ),
            Served::Folder { server, path } => format!("{FOLDER_MARK}{server}|{path}"),
        }
    }

    /// What a name the session kept says; none for a folder of this device.
    pub fn of_mark(saved: &str) -> Option<Served> {
        if let Some(rest) = saved.strip_prefix(FOLDER_MARK) {
            let (server, path) = rest.split_once('|')?;
            return (!server.is_empty() && !path.is_empty()).then(|| Served::Folder {
                server: server.to_string(),
                path: path.to_string(),
            });
        }
        let (shelf, server) = saved.strip_prefix(LIBRARY_MARK)?.split_once('|')?;
        let shelf = if shelf.is_empty() {
            None
        } else {
            Some(shelf.parse().ok()?)
        };
        Some(Served::Library {
            server: server.to_string(),
            shelf,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_named_and_read_back_as_it_was() {
        let all = [
            Served::Library {
                server: "https://music.example.org".into(),
                shelf: None,
            },
            Served::Library {
                server: "http://192.168.1.20:4646".into(),
                shelf: Some(7),
            },
            Served::Folder {
                server: "https://music.example.org".into(),
                path: "/srv/music/A | B".into(),
            },
        ];
        for served in all {
            assert_eq!(
                Served::of_mark(&served.mark()),
                Some(served.clone()),
                "{}",
                served.mark()
            );
        }
        assert_eq!(
            Served::of_mark("jackbird-server:|https://music.example.org"),
            Some(Served::Library {
                server: "https://music.example.org".into(),
                shelf: None
            })
        );
        assert_eq!(
            Served::of_mark("jackbird-server-folder:https://a.example|/srv"),
            Some(Served::Folder {
                server: "https://a.example".into(),
                path: "/srv".into()
            })
        );
        // A folder of this device, and what is not a name at all.
        assert_eq!(Served::of_mark("/music/Vinyl rips"), None);
        assert_eq!(Served::of_mark("jackbird-server:x|https://a.example"), None);
        assert_eq!(Served::of_mark("jackbird-server-folder:https://a.example"), None);
    }
}
