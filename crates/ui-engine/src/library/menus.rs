//! The rows' menus (the ⋮ key; RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P3, step 8), from
//! `src/lib/menus.ts`: what a track's, a folder's (or a view's group's), a playlist's, a playlist
//! entry's, a list card's, an album's and Details' own menu offer, whether each item can be chosen,
//! and doing it.
//!
//! - **Which items.** By what the row is, what the root is (one's own, someone's shared with one, a
//!   folder only read, an iPod), what the person may change (an editor and up: S3), how many tracks
//!   the item acts on (the selection, when the track is in it), and whether there is another tab to
//!   copy to. What only the interface knows yet comes with the menu ([`MenuFacts`]: an iPod to send
//!   to). One's role is the account's (P5 step 5), a family song's favourite its root's own
//!   playlists.
//! - **Choosing one** is the engine's where it can be (a dialog, a playlist changed, tracks played or
//!   queued, a group or a track shown) and the interface's where it is still its own
//!   ([`MenuAct`]: a pane shown, the iPod's dialogs, an artist's picture).
//!
//! Each item's glyph and the row it shares are the interface's, by its id.

use super::playlist::Change;
use super::shelf::{Group, How, ToPlay};
use super::{DialogTab, PlaylistMode};
use super::{Library, Patch, Request};
use crate::domain::lists::{ListKind, SMART_KEY};
use crate::domain::roles::Role;
use crate::domain::tracks::order_detail_playlist;
use crate::domain::types::TreeRowKind;
use crate::wire::Text;
use serde::{Deserialize, Serialize};

/// What a menu is for.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(remote = "Self", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum MenuFor {
    /// A tree row: a track, a folder or group, a playlist, or a playlist's entry.
    Row {
        /// Its key.
        key: String,
    },
    /// A track in Details' album sheet (which adds "Show in library").
    Track {
        /// Its id.
        track: String,
    },
    /// An album's card in Details.
    Album {
        /// Its title.
        title: String,
        /// Its tracks, in the order they play.
        tracks: Vec<String>,
    },
    /// A list's card in Details (all songs, the liked ones, a playlist).
    List {
        /// What list.
        kind: ListKind,
        /// Its name.
        name: String,
        /// A playlist's file.
        #[serde(default)]
        path: Option<String>,
        /// Its tracks, in its order.
        tracks: Vec<String>,
    },
    /// What Details shows (its own ⋮): its songs queued; an artist's picture.
    Shown {
        /// The artist it shows, if it shows one.
        #[serde(default)]
        artist: Option<String>,
    },
}
crate::tag_first::tag_first!(MenuFor);

/// What only the interface knows yet, given with the menu.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct MenuFacts {
    /// There is an iPod to send the root's songs to: "Copy to…" is offered, with no other tab too.
    pub send_to_ipod: bool,
    /// The root is an iPod opened in a browser that its songs can be taken off (B5 of
    /// RECORD/2026-12-23.ipod-web-writing.WIP.md): known only some time after it opens.
    pub remove_from_ipod: bool,
    /// The root's server has a shared queue the person may add to
    /// (ROADMAP/2026-12-24/shared-queue.md, Q2).
    pub shared_queue: bool,
}

/// An item of a menu.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MenuItem {
    /// What it does (its glyph and row are the interface's, by it).
    pub id: String,
    /// What it says.
    pub label: Text,
    /// It removes or deletes.
    pub danger: bool,
    /// A rule above it.
    pub rule: bool,
    /// Shown, but not to be chosen.
    pub disabled: bool,
}

/// Which pane comes into view (a phone's).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Pane {
    /// The library's tree.
    Library,
    /// Details.
    Details,
}

/// What a menu's item asks of the interface, where it is still its own.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum MenuAct {
    /// A pane in view.
    Pane {
        /// Which.
        pane: Pane,
    },
    /// A track shown in the library (the engine opened the rows above it): the list scrolls to it.
    Revealed {
        /// Its root.
        root: String,
        /// The track.
        track: String,
    },
    /// "Copy to…" asked: the interface looks for the iPods (whether each can be written).
    CopyAsked,
    /// Songs to send to the iPod "Copy to…" was answered with (the iPod's dialog; which one, the
    /// interface knows).
    SendToIpod {
        /// Their root.
        root: String,
        /// The songs.
        tracks: Vec<String>,
    },
    /// Songs of someone's music shared with one, to add to one's own (the service's `adopt`).
    Adopt {
        /// Their root.
        root: String,
        /// The songs.
        tracks: Vec<String>,
    },
    /// Songs to take off an iPod (the iPod's dialog).
    RemoveFromIpod {
        /// Their root.
        root: String,
        /// The songs.
        tracks: Vec<String>,
    },
    /// Songs of the family library to add to its shared queue (the service's `queue/add`).
    SharedQueue {
        /// Their root.
        root: String,
        /// The songs.
        tracks: Vec<String>,
    },
    /// An artist's picture to choose (the picture dialog).
    ArtistPicture {
        /// The artist.
        artist: String,
    },
}

/// The menu open.
#[derive(Default)]
pub(super) struct Menu {
    open: Option<(MenuFor, MenuFacts)>,
    items: Vec<MenuItem>,
}

fn item(id: &str, label: Text) -> MenuItem {
    MenuItem {
        id: id.into(),
        label,
        ..MenuItem::default()
    }
}

fn ruled(mut item: MenuItem) -> MenuItem {
    item.rule = true;
    item
}

fn danger(mut item: MenuItem) -> MenuItem {
    item.danger = true;
    item
}

fn disabled(mut item: MenuItem, off: bool) -> MenuItem {
    item.disabled = off;
    item
}

/// The items that change the folders: only for editors and up (S3).
const CHANGES: [&str; 9] = [
    "playlist",
    "edit",
    "rename",
    "renameList",
    "remove",
    "delete",
    "up",
    "down",
    "out",
];
/// In the family library, anyone edits their own version and keeps their own playlists (F3).
/// What one may not do in a family library one may not change (renaming is each one's own there,
/// their names: 2026-12-17).
const LIBRARY_CHANGES: [&str; 1] = ["remove"];

/// What a listener may not do in someone's music shared with them.
const SHARED_CHANGES: [&str; 2] = ["remove", "adopt"];

impl Library {
    /// A menu opened: its items, by what it is for.
    pub(super) fn open_menu(&mut self, target: MenuFor, facts: MenuFacts) {
        self.menu.items = self.menu_items(&target, &facts);
        self.menu.open = Some((target, facts));
    }

    /// The items of the menu open, as last made.
    pub(super) fn menu_view(&self) -> &[MenuItem] {
        &self.menu.items
    }

    fn menu_items(&self, target: &MenuFor, facts: &MenuFacts) -> Vec<MenuItem> {
        match target {
            MenuFor::Row { key } => self.row_menu(key, facts),
            MenuFor::Track { track } => self.track_menu(track, true, facts),
            MenuFor::Album { .. } => self.allowed(self.album_menu(facts)),
            MenuFor::List { kind, tracks, .. } => {
                let copy = self.copy_item(1, facts).filter(|_| !tracks.is_empty());
                self.allowed(list_menu(*kind, tracks.is_empty(), copy))
            }
            MenuFor::Shown { artist } => {
                let mut items = vec![
                    item("next", Text::counted("menu.playNext", 1)),
                    item("queue", Text::counted("menu.addToQueue", 1)),
                ];
                items.extend(self.copy_item(1, facts));
                if let Some(artist) = artist {
                    items.push(ruled(item("picture", Text::new("artist.picture").with("name", artist))));
                }
                items
            }
        }
    }

    /// What the person may do here: a listener's menus, and a folder only read, leave out what
    /// changes the files; someone's music shared with one is theirs to rearrange (SH-D4).
    fn allowed(&self, items: Vec<MenuItem>) -> Vec<MenuItem> {
        let caps = self.active_root().map(|root| root.caps).unwrap_or_default();
        let left_out: &[&str] = if caps.family && caps.shared {
            // Adding to one's own music is an editor's, as an upload is.
            if self.can(Role::Editor) {
                &LIBRARY_CHANGES
            } else {
                &SHARED_CHANGES
            }
        } else if self.can(Role::Editor) && !caps.read_only {
            &[]
        } else if caps.family {
            &LIBRARY_CHANGES
        } else {
            &CHANGES
        };
        items
            .into_iter()
            .filter(|item| !left_out.contains(&item.id.as_str()))
            .collect()
    }

    /// Where songs are added: a list of one's own, or, in someone's music shared with one, one's
    /// own music ("Añadir a mi colección", the owner, 2026-12-17: one's lists hold one's own
    /// music's songs only, SH-D8, so adding theirs to one failed).
    fn add_item(&self, count: u32) -> MenuItem {
        let shared = self
            .active_root()
            .is_some_and(|root| root.caps.family && root.caps.shared);
        if shared {
            item("adopt", Text::counted("menu.adopt", count))
        } else {
            item("playlist", Text::counted("menu.addToPlaylist", count))
        }
    }

    /// In a folder of a server's machine, its songs added to one's own music there too (the owner,
    /// 2026-12-20: "las canciones de las carpetas compartidas también deberían poder añadirse a la
    /// colección de cada uno"): an editor's, as an upload is.
    fn collect_item(&self, count: u32) -> Option<MenuItem> {
        let served = self.active_root().is_some_and(|root| root.caps.served);
        (served && self.can(Role::Editor)).then(|| item("adopt", Text::counted("menu.adopt", count)))
    }

    /// Whether the active root's songs have another tab to be copied to.
    fn can_copy(&self) -> bool {
        self.active.is_some() && self.roots.len() > 1
    }

    /// What a track's menu acts on: the selection, in the order it plays, when the track is in it;
    /// else the track alone.
    fn menu_targets(&self, track: &str) -> Vec<String> {
        let Some(root) = self.active_root() else {
            return vec![track.into()];
        };
        if !root.selected.iter().any(|id| id == track) {
            return vec![track.into()];
        }
        let chosen: Vec<_> = root
            .tracks
            .iter()
            .filter(|one| root.selected.contains(&one.id))
            .cloned()
            .collect();
        order_detail_playlist(&chosen, &*self.collator)
            .into_iter()
            .map(|track| track.id)
            .collect()
    }

    /// A track's menu: with the selection when the track is in it (the labels say how many).
    fn track_menu(&self, track: &str, sheet: bool, facts: &MenuFacts) -> Vec<MenuItem> {
        let root = self.active_root();
        let count = root
            .filter(|root| root.selected.iter().any(|id| id == track))
            .map_or(1, |root| root.selected.len() as u32);
        let mut items = vec![
            item("next", Text::counted("menu.playNext", count)),
            item("queue", Text::counted("menu.addToQueue", count)),
        ];
        // The family's shared queue, where the person may add to it.
        if facts.shared_queue && root.is_some_and(|root| root.caps.family) {
            items.push(item("sharedQueue", Text::counted("menu.addToSharedQueue", count)));
        }
        items.push(self.add_item(count));
        items.extend(self.collect_item(count));
        items.extend([
            ruled(item("album", Text::new("menu.goToAlbum"))),
            item("artist", Text::new("menu.goToArtist")),
        ]);
        // "More like this" (2b): a song with genres or a classification to be compared by.
        let comparable = root
            .and_then(|root| root.tracks.iter().find(|one| one.id == track))
            .is_some_and(crate::domain::alike::comparable);
        if comparable {
            items.push(item("alike", Text::new("menu.moreLike")));
            items.push(item("radio", Text::new("menu.startRadio")));
        }
        if sheet {
            items.push(item("show", Text::new("menu.showInLibrary")));
        }
        items.extend(self.copy_item(count, facts));
        // The family library: one's favourites (F3).
        let song = root
            .filter(|root| root.caps.family && root.served.is_some())
            .and_then(|root| Some((root, root.tracks.iter().find(|one| one.id == track)?)));
        if let Some((root, song)) = song {
            let label = if root.is_favourite(&song.relative_path) {
                "menu.unfavourite"
            } else {
                "menu.favourite"
            };
            items.push(item("favourite", Text::new(label)));
        }
        // Two rows where the interface pairs them (the owner, 2026-12-20): Info and Edit, Rename
        // and Delete.
        items.extend([
            ruled(item("info", Text::new("menu.info"))),
            item("edit", Text::new("menu.edit")),
            item("rename", Text::counted("menu.rename", count)),
            danger(ruled(item("remove", Text::counted("menu.remove", count)))),
        ]);
        let Some(root) = root.filter(|root| root.caps.ipod) else {
            return self.allowed(items);
        };
        // An iPod's songs are its database's: never edited, renamed or removed as a folder's files
        // are. Only Apple's library has them taken off it: in the desktop app, or in a browser that
        // can write to it.
        let mut kept: Vec<MenuItem> = items
            .into_iter()
            .filter(|item| !["edit", "rename", "remove", "playlist"].contains(&item.id.as_str()))
            .collect();
        if root.caps.ipod_apple || facts.remove_from_ipod {
            kept.push(danger(ruled(item(
                "removeFromIpod",
                Text::counted("menu.removeFromIpod", count),
            ))));
        }
        kept
    }

    /// A folder's (or a view's group's) menu; a playlist's offers deleting it rather than adding it
    /// to one. A list's (`list`: a playlist, a smart or an automatic one) starts a radio from its
    /// songs (2c); an artist's, an album's or a folder's does not (the owner, 2026-12-20: "no tiene
    /// sentido empezar radio desde albums o artistas").
    fn folder_menu(&self, playlist: bool, list: bool, facts: &MenuFacts) -> Vec<MenuItem> {
        let mut items = vec![
            item("play", Text::new("menu.play")),
            item("next", Text::counted("menu.playNext", 1)),
            item("queue", Text::counted("menu.addToQueue", 1)),
        ];
        if list {
            items.push(item("radio", Text::new("menu.startRadio")));
        }
        if !playlist {
            items.push(self.add_item(1));
            items.extend(self.collect_item(1));
        }
        items.extend(self.copy_item(1, facts));
        items.push(ruled(item("details", Text::new("menu.openInDetails"))));
        if playlist {
            items.push(danger(ruled(item("delete", Text::new("menu.deletePlaylist")))));
        }
        items
    }

    /// "Copy to…", in every menu of songs (the owner, 2026-12-31: "usaría siempre la opción de
    /// 'Copiar a...' en todos los menús"): another tab or an iPod, which its dialog asks. Apart from
    /// adding them, a rule above it (2026-12-17: "falta el borde entre añadir y copiar").
    fn copy_item(&self, count: u32, facts: &MenuFacts) -> Option<MenuItem> {
        (self.can_copy() || facts.send_to_ipod).then(|| ruled(item("copyTo", Text::counted("menu.copyTo", count))))
    }

    fn album_menu(&self, facts: &MenuFacts) -> Vec<MenuItem> {
        let mut items = vec![
            item("play", Text::new("menu.play")),
            item("next", Text::counted("menu.playNext", 1)),
            item("queue", Text::counted("menu.addToQueue", 1)),
            self.add_item(1),
        ];
        items.extend(self.collect_item(1));
        items.extend(self.copy_item(1, facts));
        items.push(ruled(item("artist", Text::new("menu.goToArtist"))));
        items.push(item("show", Text::new("menu.showInLibrary")));
        items
    }

    /// A tree row's menu: a track's, a folder's or group's, a playlist's, or a playlist entry's
    /// (found or missing).
    fn row_menu(&self, key: &str, facts: &MenuFacts) -> Vec<MenuItem> {
        let Some(row) = self.row_of(key) else { return Vec::new() };
        if row.kind == Some(TreeRowKind::Album) {
            let playlist = row.playlist.is_some();
            let list = playlist || key.starts_with(SMART_KEY) || key.starts_with(crate::domain::lists::AUTO_KEY);
            let mut items = self.allowed(self.folder_menu(playlist, list, facts));
            // A smart list's (2d): forgotten here too.
            if key.starts_with(SMART_KEY) {
                items.push(danger(ruled(item("deleteSmart", Text::new("menu.deleteSmartList")))));
            }
            return items;
        }
        let entry = match (&row.playlist, row.playlist_index) {
            (Some(path), Some(index)) => {
                let count = self
                    .active_root()
                    .and_then(|root| root.playlists.iter().find(|one| &one.path == path))
                    .map_or(0, |one| one.entries.len() as u32);
                entry_items(index, count)
            }
            _ => Vec::new(),
        };
        let Some(track) = &row.track_id else {
            let mut entry = entry;
            if let Some(first) = entry.first_mut() {
                first.rule = false;
            }
            return entry;
        };
        let items = self.track_menu(track, false, facts);
        if entry.is_empty() {
            return self.allowed(items);
        }
        // The entry's own items go before the track's danger zone.
        let at = items.iter().position(|item| item.danger).unwrap_or(items.len());
        let mut all = items;
        let rest = all.split_off(at);
        all.extend(entry);
        all.extend(rest);
        self.allowed(all)
    }

    /// An item of the menu open chosen.
    pub(super) fn choose_menu(&mut self, id: &str, requests: &mut Vec<Request>) {
        let Some((target, facts)) = self.menu.open.take() else {
            return;
        };
        self.menu.items.clear();
        // Only what the menu offered.
        if !self
            .menu_items(&target, &facts)
            .iter()
            .any(|item| item.id == id && !item.disabled)
        {
            return;
        }
        let Some(root) = self.active.clone() else { return };
        match target {
            MenuFor::Row { key } => self.on_row(&root, &key, id, requests),
            MenuFor::Track { track } => self.on_track(&root, &track, id, requests),
            MenuFor::Album { title, tracks } => self.on_album(&root, &Text::plain(&title), &tracks, id),
            MenuFor::List { name, path, tracks, .. } => self.on_list(&root, &name, path, &tracks, id, requests),
            MenuFor::Shown { artist } => match id {
                "picture" => {
                    if let Some(artist) = artist {
                        self.act(MenuAct::ArtistPicture { artist });
                    }
                }
                "copyTo" => {
                    if let Some(found) = self.to_play(None, None) {
                        self.copy_asked(&found.root, found.track_ids, found.label);
                    }
                }
                _ => {
                    if let Some(found) = self.to_play(None, None) {
                        self.queue(found, id);
                    }
                }
            },
        }
    }

    fn act(&mut self, act: MenuAct) {
        self.events.push(Patch::MenuAct(act));
    }

    fn queue(&mut self, found: ToPlay, id: &str) {
        let how = if id == "next" { How::Next } else { How::End };
        self.play_tracks(found, how);
    }

    /// The tracks given, of the active root, as they play: queued next or at the end, or played.
    fn tracks_to_play(&self, root: &str, tracks: &[String], label: Text) -> Option<ToPlay> {
        (!tracks.is_empty()).then(|| ToPlay {
            root: root.into(),
            track_ids: tracks.to_vec(),
            index: 0,
            label,
            toggle: None,
        })
    }

    /// What a track's menu's tracks are called: the track's title, else how many.
    fn targets_label(&self, track: &str, targets: &[String]) -> Text {
        let found = self
            .active_root()
            .and_then(|root| root.tracks.iter().find(|one| one.id == track));
        match found {
            Some(one) if targets.len() == 1 => Text::plain(if one.metadata.title.is_empty() {
                &one.name
            } else {
                &one.metadata.title
            }),
            _ => Text::counted("tracks.count", targets.len() as u32),
        }
    }

    fn ask_playlist(&mut self, root: &str, tracks: Vec<String>, label: Text) {
        if !tracks.is_empty() {
            let root = Some(root.to_string());
            self.open_playlist_dialog(PlaylistMode::Add, root, tracks, None, String::new(), label, false);
        }
    }

    fn copy_asked(&mut self, root: &str, tracks: Vec<String>, label: Text) {
        if !tracks.is_empty() {
            self.ask_copy(root.into(), tracks, label);
            self.act(MenuAct::CopyAsked);
        }
    }

    fn on_track(&mut self, root: &str, track: &str, id: &str, requests: &mut Vec<Request>) {
        let targets = self.menu_targets(track);
        let label = self.targets_label(track, &targets);
        match id {
            "next" | "queue" => {
                if let Some(found) = self.tracks_to_play(root, &targets, label) {
                    self.queue(found, id);
                }
            }
            "playlist" => self.ask_playlist(root, targets, label),
            "album" | "artist" => {
                let group = if id == "album" { Group::Album } else { Group::Artist };
                self.go_to_group(track, group);
                self.act(MenuAct::Pane { pane: Pane::Details });
            }
            "show" => self.reveal(root, track),
            "alike" => {
                self.more_like(track);
                self.act(MenuAct::Pane { pane: Pane::Details });
            }
            "radio" => {
                let name = self
                    .active_root()
                    .and_then(|one| one.tracks.iter().find(|one| one.id == track))
                    .map(|one| {
                        if one.metadata.title.trim().is_empty() {
                            one.name.clone()
                        } else {
                            one.metadata.title.trim().to_owned()
                        }
                    })
                    .unwrap_or_default();
                self.start_radio(root, &[track.to_owned()], Text::plain(&name));
            }
            "copyTo" => self.copy_asked(root, targets, label),
            "adopt" => self.act(MenuAct::Adopt {
                root: root.into(),
                tracks: targets,
            }),
            "sharedQueue" => self.act(MenuAct::SharedQueue {
                root: root.into(),
                tracks: targets,
            }),
            "removeFromIpod" => self.act(MenuAct::RemoveFromIpod {
                root: root.into(),
                tracks: targets,
            }),
            "favourite" => {
                let path = self
                    .active_root()
                    .and_then(|one| one.tracks.iter().find(|one| one.id == track))
                    .map(|one| one.relative_path.clone());
                if let Some(path) = path {
                    self.toggle_favourite(root, path, requests);
                }
            }
            "edit" | "info" | "rename" | "remove" => {
                let tab = match id {
                    "edit" => DialogTab::Edit,
                    "info" => DialogTab::Info,
                    "rename" => DialogTab::Rename,
                    _ => DialogTab::Danger,
                };
                self.open_dialog(tab, Some(track));
            }
            _ => {}
        }
    }

    /// A track shown in the library: its folders open, it the current row; the list scrolls to it.
    fn reveal(&mut self, root: &str, track: &str) {
        self.show_track(root, track, false);
        self.act(MenuAct::Revealed {
            root: root.into(),
            track: track.into(),
        });
    }

    fn on_folder(&mut self, root: &str, key: &str, id: &str) {
        match id {
            "play" => {
                self.set_current_row(Some(key.into()));
                self.play(Some(key), None, How::Play);
            }
            "next" => self.play(Some(key), None, How::Next),
            "queue" => self.play(Some(key), None, How::End),
            "radio" => {
                // A list's, in its order.
                if let Some(found) = self.to_play(Some(key), None) {
                    self.start_radio(root, &found.track_ids, found.label);
                }
            }
            "playlist" | "copyTo" | "adopt" => {
                if let Some(found) = self.to_play(Some(key), None) {
                    if id == "playlist" {
                        self.ask_playlist(root, found.track_ids, found.label);
                    } else if id == "adopt" {
                        self.act(MenuAct::Adopt {
                            root: root.into(),
                            tracks: found.track_ids,
                        });
                    } else {
                        self.copy_asked(root, found.track_ids, found.label);
                    }
                }
            }
            "details" => {
                self.set_current_row(Some(key.into()));
                self.act(MenuAct::Pane { pane: Pane::Details });
            }
            _ => {}
        }
    }

    fn on_row(&mut self, root: &str, key: &str, id: &str, requests: &mut Vec<Request>) {
        let Some(row) = self.row_of(key) else { return };
        if row.kind == Some(TreeRowKind::Album) {
            match (&row.playlist, id) {
                (_, "deleteSmart") => {
                    if let Some(name) = key.strip_prefix(SMART_KEY) {
                        self.delete_smart_list(name, requests);
                    }
                }
                (Some(path), "delete") => self.open_playlist_dialog(
                    PlaylistMode::Delete,
                    Some(root.into()),
                    Vec::new(),
                    Some(path.clone()),
                    row.label.clone(),
                    Text::default(),
                    false,
                ),
                _ => self.on_folder(root, key, id),
            }
            return;
        }
        if let (Some(path), Some(index), "up" | "down" | "out") = (&row.playlist, row.playlist_index, id) {
            let path = path.clone();
            let index = i64::from(index);
            let change = match id {
                "out" => Change::Remove { path, index },
                _ => {
                    let to = if id == "up" { index - 1 } else { index + 1 };
                    // The current row moves with the entry.
                    self.set_current_row(Some(format!("@pl:{path}#{to}")));
                    Change::Move { path, from: index, to }
                }
            };
            self.change_playlists(None, root.into(), change, requests);
            return;
        }
        if let Some(track) = &row.track_id {
            self.on_track(root, track, id, requests);
        }
    }

    fn on_album(&mut self, root: &str, title: &Text, tracks: &[String], id: &str) {
        let Some(first) = tracks.first().cloned() else { return };
        match id {
            "play" => {
                if let Some(found) = self.tracks_to_play(root, tracks, title.clone()) {
                    self.play_tracks(found, How::Play);
                }
            }
            "next" | "queue" => {
                if let Some(found) = self.tracks_to_play(root, tracks, title.clone()) {
                    self.queue(found, id);
                }
            }
            "playlist" => self.ask_playlist(root, tracks.to_vec(), title.clone()),
            "copyTo" => self.copy_asked(root, tracks.to_vec(), title.clone()),
            "adopt" => self.act(MenuAct::Adopt {
                root: root.into(),
                tracks: tracks.to_vec(),
            }),
            "artist" => self.go_to_group(&first, Group::Artist),
            "show" => self.reveal(root, &first),
            _ => {}
        }
    }

    fn on_list(
        &mut self,
        root: &str,
        name: &str,
        path: Option<String>,
        tracks: &[String],
        id: &str,
        requests: &mut Vec<Request>,
    ) {
        match id {
            "next" | "queue" => {
                if let Some(found) = self.tracks_to_play(root, tracks, Text::plain(name)) {
                    self.queue(found, id);
                }
            }
            "radio" => self.start_radio(root, tracks, Text::plain(name)),
            "copyTo" => self.copy_asked(root, tracks.to_vec(), Text::plain(name)),
            "deleteSmart" => self.delete_smart_list(name, requests),
            "renameList" | "delete" => {
                let mode = if id == "delete" {
                    PlaylistMode::Delete
                } else {
                    PlaylistMode::Rename
                };
                if path.is_some() {
                    let root = Some(root.to_string());
                    self.open_playlist_dialog(mode, root, Vec::new(), path, name.into(), Text::default(), false);
                }
            }
            "export" => self.export_list(root, name, tracks, requests),
            _ => {}
        }
    }
}

/// The items of a playlist entry's menu: move it, take it out.
fn entry_items(index: u32, count: u32) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if index > 0 {
        items.push(item("up", Text::new("menu.moveUp")));
    }
    if index + 1 < count {
        items.push(item("down", Text::new("menu.moveDown")));
    }
    items.push(danger(item("out", Text::new("menu.removeFromPlaylist"))));
    items[0].rule = true;
    items
}

/// A list's card menu: its songs queued, and, a playlist's file, renamed or deleted; any list
/// exported.
fn list_menu(kind: ListKind, none: bool, copy: Option<MenuItem>) -> Vec<MenuItem> {
    let playlist = kind == ListKind::Playlist;
    let mut items = vec![
        disabled(item("next", Text::counted("menu.playNext", 1)), none),
        disabled(item("queue", Text::counted("menu.addToQueue", 1)), none),
        disabled(item("radio", Text::new("menu.startRadio")), none),
    ];
    items.extend(copy);
    if playlist {
        items.push(ruled(item("renameList", Text::new("menu.renamePlaylist"))));
    }
    let mut export = disabled(item("export", Text::new("menu.exportPlaylist")), none);
    export.rule = !playlist;
    items.push(export);
    if playlist {
        items.push(danger(ruled(item("delete", Text::new("menu.deletePlaylist")))));
    }
    if kind == ListKind::Smart {
        items.push(danger(ruled(item("deleteSmart", Text::new("menu.deleteSmartList")))));
    }
    items
}
