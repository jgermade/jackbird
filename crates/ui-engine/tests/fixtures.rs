//! The shared fixtures (`fixtures/helpers/*.json`, RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
//! D7): every case run against the Rust function its TypeScript name maps to. `npm test` runs the
//! same files against `src/helpers/`, so the two cannot drift. The cases of the helpers the engine
//! took over (their TypeScript deleted, P2) are in `tests/fixtures/`, written the same and run
//! only here. See `fixtures/helpers/README.md`.

use jackbird_ui_engine::domain::*;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// One function: its arguments in, its result out as JSON, or the error it gave.
type Call = fn(&[Value]) -> Result<Value, String>;

/// The argument at `at`, as the function takes it (a missing one is `null`).
fn arg<T: DeserializeOwned>(args: &[Value], at: usize) -> T {
    let value = args.get(at).cloned().unwrap_or(Value::Null);
    serde_json::from_value(value.clone()).unwrap_or_else(|error| panic!("argument {at} ({value}): {error}"))
}

/// A `{ "$date": "YYYY-MM-DDTHH:MM:SS(.sss)Z" }` argument, as milliseconds since 1970.
fn date(args: &[Value], at: usize) -> i64 {
    js::parse_time(args[at]["$date"].as_str().expect("a $date")).expect("an ISO time")
}

/// A `{ "$bytes": "<base64>" }` argument.
fn bytes(args: &[Value], at: usize) -> Vec<u8> {
    let text = args[at]["$bytes"].as_str().expect("$bytes");
    let digit = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let digits: Vec<u8> = text.bytes().filter(|&c| c != b'=').map(digit).collect();
    digits
        .chunks(4)
        .flat_map(|chunk| {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (at, &d)| n | u32::from(d) << (18 - 6 * at));
            let [_, a, b, c] = n.to_be_bytes();
            [a, b, c].into_iter().take(chunk.len() - 1)
        })
        .collect()
}

fn out(value: impl serde::Serialize) -> Result<Value, String> {
    Ok(serde_json::to_value(value).expect("a result as JSON"))
}

/// The Rust function of each TypeScript one, by `module.function`.
fn functions() -> BTreeMap<&'static str, Call> {
    let mut map: BTreeMap<&'static str, Call> = BTreeMap::new();
    map.insert("version.isNewerVersion", |a| {
        out(version::is_newer_version(
            arg::<Option<String>>(a, 0).as_deref(),
            arg::<Option<String>>(a, 1).as_deref(),
        ))
    });
    map.insert("track-id.uuidOf", |a| out(track_id::uuid_of(&arg::<Vec<u8>>(a, 0))?));
    map.insert("track-id.withTrackId", |a| {
        let mut metadata: Map<String, Value> = arg(a, 0);
        let current: Map<String, Value> = arg(a, 1);
        let id = |fields: &Map<String, Value>| fields.get("jackbirdTrackId").and_then(Value::as_str).map(String::from);
        let chosen = track_id::with_track_id(id(&metadata).as_deref(), id(&current).as_deref(), || "new".into());
        metadata.insert("jackbirdTrackId".into(), chosen.into());
        out(metadata)
    });
    map.insert("plays.countsAsPlayed", |a| {
        out(plays::counts_as_played(arg(a, 0), arg(a, 1)))
    });
    map.insert("roles.atLeast", |a| out(roles::at_least(arg(a, 0), arg(a, 1))));
    map.insert("roles.canManage", |a| out(roles::can_manage(arg(a, 0), arg(a, 1))));
    map.insert("roles.assignable", |a| out(roles::assignable(arg(a, 0))));
    map.insert("samples.parseSampleList", |a| {
        out(samples::parse_sample_list(&arg::<Value>(a, 0)))
    });
    map.insert("split.clampSplit", |a| out(split::clamp_split(arg(a, 0), arg(a, 1))));
    map.insert("split.parseSplit", |a| {
        out(split::parse_split(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("split.splitByKey", |a| {
        out(split::split_by_key(&arg::<String>(a, 0), arg(a, 1), arg(a, 2)))
    });
    map.insert("folders.withoutSongs", |a| {
        let tracks: Vec<Map<String, Value>> = arg(a, 2);
        let paths = tracks.iter().filter_map(|track| track["relativePath"].as_str());
        out(folders::without_songs(
            &arg::<Vec<types::TreeRow>>(a, 0),
            arg(a, 1),
            paths,
        ))
    });
    map.insert("follow.followFolder", |a| {
        out(follow::follow_folder(
            &arg(a, 0),
            arg::<Option<String>>(a, 1).as_deref(),
            &arg::<Vec<String>>(a, 2),
        ))
    });
    map.insert("follow.byCaret", |a| {
        out(follow::by_caret(&arg::<Vec<String>>(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("follow.oneTopOpen", |a| {
        out(follow::one_top_open(
            &arg::<Vec<String>>(a, 0),
            &arg::<Vec<String>>(a, 1),
            arg::<Option<String>>(a, 2).as_deref(),
        ))
    });
    map.insert("shown-views.shownViewsOf", |a| {
        out(shown_views::shown_views_of(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("shown-views.toggledView", |a| {
        out(shown_views::toggled_view(
            &arg::<Vec<types::LibraryView>>(a, 0),
            arg(a, 1),
            arg(a, 2),
        ))
    });
    map.insert("shown-views.viewShown", |a| {
        out(shown_views::view_shown(
            arg(a, 0),
            &arg::<Vec<types::LibraryView>>(a, 1),
        ))
    });
    map.insert("namediff.nameDiff", |a| {
        out(namediff::name_diff(&arg::<String>(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("quarantine.quarantinePath", |a| {
        out(quarantine::quarantine_path(&arg::<String>(a, 0), date(a, 1)))
    });
    map.insert("quarantine.inQuarantine", |a| {
        out(quarantine::in_quarantine(&arg::<String>(a, 0)))
    });
    map.insert("quarantine.folderOf", |a| {
        out(quarantine::folder_of(&arg::<String>(a, 0)))
    });
    map.insert("quarantine.expiredInQuarantine", |a| {
        let days = arg::<Option<i64>>(a, 2).unwrap_or(quarantine::QUARANTINE_DAYS);
        out(quarantine::expired_in_quarantine(
            &arg::<Vec<String>>(a, 0),
            date(a, 1),
            days,
        ))
    });
    map.insert("formats.audioFormatOf", |a| {
        out(formats::audio_format_of(&arg::<String>(a, 0)))
    });
    map.insert("formats.isAudioFile", |a| {
        out(formats::is_audio_file(&arg::<String>(a, 0)))
    });
    map.insert("formats.audioMimeType", |a| {
        out(formats::audio_mime_type(&arg::<String>(a, 0)))
    });
    map.insert("formats.formatLabel", |a| {
        out(formats::format_label(&arg::<String>(a, 0)))
    });
    map.insert("formats.codecOfKind", |a| {
        out(formats::codec_of_kind(&arg::<String>(a, 0)))
    });
    map.insert("formats.codecLabel", |a| {
        out(formats::codec_label(
            &arg::<String>(a, 0),
            arg::<Option<types::AudioProps>>(a, 1).as_ref(),
        ))
    });
    map.insert("formats.codecFamily", |a| {
        out(formats::codec_family(&arg::<String>(a, 0)))
    });
    map.insert("metadata.emptyMetadata", |_| out(metadata::empty_metadata()));
    map.insert("metadata.readsEveryField", |a| {
        out(metadata::reads_every_field(&arg(a, 0)))
    });
    map.insert("metadata.withEveryField", |a| {
        out(metadata::with_every_field(&arg(a, 0)))
    });
    map.insert("metadata.isCompilation", |a| out(metadata::is_compilation(&arg(a, 0))));
    map.insert("metadata.computeCommonMetadata", |a| {
        out(metadata::compute_common_metadata(&arg::<Vec<types::Track>>(a, 0)))
    });
    map.insert("metadata.getVariedFields", |a| {
        out(metadata::get_varied_fields(&arg::<Vec<types::Track>>(a, 0)))
    });
    map.insert("metadata.mergeDraft", |a| {
        let varied = metadata::VariedFields(arg(a, 2));
        let confirmed = arg::<Option<Vec<String>>>(a, 3).unwrap_or_default();
        out(metadata::merge_draft(&arg(a, 0), &arg(a, 1), &varied, &confirmed))
    });
    map.insert("stream-info.audioStart", |a| {
        out(stream_info::audio_start(&bytes(a, 0)))
    });
    map.insert("stream-info.streamInfoNeeds", |a| {
        out(stream_info::stream_info_needs(&bytes(a, 0)))
    });
    map.insert("stream-info.streamInfo", |a| {
        out(stream_info::stream_info(&bytes(a, 0)))
    });
    map.insert("stream-info.kilohertz", |a| out(stream_info::kilohertz(arg(a, 0))));
    map.insert("stream-info.streamQuality", |a| {
        let info: Value = arg(a, 0);
        let rate = info["rate"].as_u64().unwrap_or(0) as u32;
        let number = |key: &str| info[key].as_u64().unwrap_or(0) as u32;
        let channels = number("channels");
        out(stream_info::stream_quality(&match info["codec"].as_str() {
            Some("FLAC") => stream_info::StreamInfo::Flac {
                rate,
                bits: number("bits"),
                channels,
            },
            _ => stream_info::StreamInfo::Mp3 {
                rate,
                kbps: number("kbps"),
                vbr: info["vbr"] == true,
                channels,
            },
        }))
    });
    map.insert("levels.levelsOf", |a| {
        out(levels::levels_of(&arg::<Vec<types::TreeRow>>(a, 0)))
    });
    map.insert("levels.openOnEntering", |a| {
        out(levels::open_on_entering(
            &arg::<Vec<types::TreeRow>>(a, 0),
            &arg::<Vec<String>>(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("levels.openOnLeaving", |a| {
        out(levels::open_on_leaving(
            &arg::<Vec<types::TreeRow>>(a, 0),
            &arg::<Vec<String>>(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("levels.levelPanels", |a| {
        out(levels::level_panels(&arg::<Vec<types::TreeRow>>(a, 0)))
    });
    map.insert("order.isOrderOf", |a| {
        out(order::is_order_of(&arg::<Vec<f64>>(a, 0), arg(a, 1)))
    });
    map.insert("order.shuffledOrder", |a| {
        out(order::shuffled_order(arg(a, 0), arg(a, 1), || 0.0))
    });
    map.insert("order.upcoming", |a| {
        let queued = arg::<Option<i64>>(a, 3).unwrap_or(0);
        out(order::upcoming(arg(a, 0), arg(a, 1), &arg(a, 2), queued))
    });
    map.insert("order.nextIndex", |a| {
        let queued = arg::<Option<i64>>(a, 3).unwrap_or(0);
        out(order::next_index(arg(a, 0), arg(a, 1), &arg(a, 2), queued))
    });
    map.insert("order.previousIndex", |a| {
        out(order::previous_index(arg(a, 0), arg(a, 1), &arg(a, 2)))
    });
    map.insert("order.nextRepeat", |a| out(order::next_repeat(arg(a, 0))));
    map.insert("transition.transitionOf", |a| {
        out(transition::transition_of(&arg(a, 0)))
    });
    map.insert("transition.crossfadeSecondsOf", |a| {
        out(transition::crossfade_seconds_of(&arg(a, 0)))
    });
    map.insert("transition.overlapOf", |a| {
        out(transition::overlap_of(arg(a, 0), arg(a, 1), arg(a, 2)))
    });
    map.insert("transition.fadeLevels", |a| out(transition::fade_levels(arg(a, 0))));
    map.insert("transition.transitionStep", |a| {
        out(transition::transition_step(
            arg(a, 0),
            arg(a, 1),
            arg(a, 2),
            arg(a, 3),
            arg(a, 4),
        ))
    });
    map.insert("selection.nextSelection", |a| {
        out(selection::next_selection(
            &arg(a, 0),
            &arg::<String>(a, 1),
            arg(a, 2),
            &arg::<Vec<String>>(a, 3),
        ))
    });
    map.insert("selection.selectMany", |a| {
        out(selection::select_many(&arg(a, 0), &arg::<Vec<String>>(a, 1), arg(a, 2)))
    });
    map.insert("selection.chosenState", |a| {
        out(selection::chosen_state(
            &arg::<Vec<String>>(a, 0),
            &arg::<Vec<String>>(a, 1),
        ))
    });
    map.insert("selection.menuDialogTargets", |a| {
        out(selection::menu_dialog_targets(
            &arg::<Vec<String>>(a, 0),
            &arg::<String>(a, 1),
        ))
    });
    map.insert("selection.dialogTrackIds", |a| {
        let targets = arg::<Option<Vec<String>>>(a, 1);
        out(selection::dialog_track_ids(
            &arg::<Vec<String>>(a, 0),
            targets.as_deref(),
        ))
    });
    map.insert("scope.detailScope", |a| {
        out(scope::detail_scope(
            arg::<Option<scope::ScopedRoot>>(a, 0).as_ref(),
            &arg::<Vec<types::TreeRow>>(a, 1),
        ))
    });
    map.insert("scope.scopeCrumbs", |a| {
        out(scope::scope_crumbs(
            arg::<Option<scope::ScopedRoot>>(a, 0).as_ref(),
            &arg::<Vec<types::TreeRow>>(a, 1),
        ))
    });
    map.insert("meta-in.metaPath", |a| {
        out(meta_in::meta_path(&arg::<String>(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("tracks.inferDiscNumber", |a| out(tracks::infer_disc_number(&arg(a, 0))));
    map.insert("tracks.trackNumberOrder", |a| {
        out(tracks::track_number_order(&arg(a, 0)))
    });
    map.insert("tracks.orderDetailPlaylist", |a| {
        out(tracks::order_detail_playlist(&arg::<Vec<types::Track>>(a, 0), &icu()))
    });
    map.insert("tracks.collectFolderPaths", |a| {
        out(tracks::collect_folder_paths(&arg::<Vec<types::Track>>(a, 0)))
    });
    map.insert("tracks.tracksToVerify", |a| {
        out(tracks::tracks_to_verify(&arg::<Vec<types::Track>>(a, 0), arg(a, 1)))
    });
    map.insert("rename.fillPattern", |a| {
        let width = arg::<Option<usize>>(a, 2).unwrap_or(2);
        out(rename::fill_pattern(&arg::<String>(a, 0), &arg(a, 1), width))
    });
    map.insert("rename.safeName", |a| out(rename::safe_name(&arg::<String>(a, 0))));
    map.insert("rename.planRenames", |a| {
        out(rename::plan_renames(
            &arg::<Vec<types::Track>>(a, 0),
            &arg::<String>(a, 1),
            &arg::<Vec<String>>(a, 2),
        ))
    });
    map.insert("rename.readTags", |a| {
        out(rename::read_tags(&arg::<String>(a, 0), &arg(a, 1)))
    });
    map.insert("rename.planReads", |a| {
        out(rename::plan_reads(
            &arg::<Vec<types::Track>>(a, 0),
            &arg::<String>(a, 1),
        ))
    });
    map.insert("rename.fieldQuery", |a| {
        out(rename::field_query(&arg::<String>(a, 0), arg(a, 1)))
    });
    map.insert("rename.fieldsFor", |a| out(rename::fields_for(&arg::<String>(a, 0))));
    map.insert("rename.completeField", |a| {
        out(rename::complete_field(
            &arg::<String>(a, 0),
            arg(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("rename.inferredMetadata", |a| {
        out(rename::inferred_metadata(&arg::<String>(a, 0)))
    });
    map.insert("playlists.entryFor", |a| out(playlists::entry_for(&arg(a, 0))));
    map.insert("playlists.isPlaylistFile", |a| {
        out(playlists::is_playlist_file(&arg::<String>(a, 0)))
    });
    map.insert("playlists.decodePlaylist", |a| {
        out(playlists::decode_playlist(&bytes(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("playlists.newPlaylistPath", |a| {
        out(playlists::new_playlist_path(&arg::<String>(a, 0)))
    });
    map.insert("playlists.renamedPlaylistPath", |a| {
        out(playlists::renamed_playlist_path(
            &arg::<String>(a, 0),
            &arg::<String>(a, 1),
        ))
    });
    map.insert("playlists.pathTaken", |a| {
        out(playlists::path_taken(&arg::<String>(a, 0), &arg::<Vec<String>>(a, 1)))
    });
    map.insert("playlists.moveEntry", |a| {
        out(playlists::move_entry(
            &arg::<Vec<types::PlaylistEntry>>(a, 0),
            arg(a, 1),
            arg(a, 2),
        ))
    });
    map.insert("playlists.withoutEntry", |a| {
        out(playlists::without_entry(
            &arg::<Vec<types::PlaylistEntry>>(a, 0),
            arg(a, 1),
        ))
    });
    map.insert("playlists.withPlaylist", |a| {
        out(playlists::with_playlist(&arg::<Vec<types::Playlist>>(a, 0), &arg(a, 1)))
    });
    map.insert("playlists.isLikedPath", |a| {
        out(playlists::is_liked_path(&arg::<String>(a, 0)))
    });
    map.insert("playlists.likedOf", |a| {
        out(playlists::liked_of(&arg::<Vec<types::Playlist>>(a, 0)))
    });
    map.insert("playlists.isLiked", |a| {
        out(playlists::is_liked(
            &arg::<Vec<types::Playlist>>(a, 0),
            &arg::<String>(a, 1),
        ))
    });
    map.insert("playlists.toggledLike", |a| {
        out(playlists::toggled_like(&arg::<Vec<types::Playlist>>(a, 0), &arg(a, 1)))
    });
    map.insert("tree.buildWizardRows", |a| {
        out(tree::build_wizard_rows(
            &arg::<Vec<types::Track>>(a, 0),
            &arg::<Vec<String>>(a, 1),
            &icu(),
        ))
    });
    map.insert("tree.treeKeyAction", |a| {
        let shift = arg::<Option<bool>>(a, 3).unwrap_or(false);
        out(tree::tree_key_action(
            &arg::<Vec<types::TreeRow>>(a, 0),
            arg::<Option<String>>(a, 1).as_deref(),
            &arg::<String>(a, 2),
            shift,
        ))
    });
    map.insert("albums.groupAlbums", |a| {
        let by_year = arg::<Option<bool>>(a, 3).unwrap_or(false);
        out(albums::group_albums(
            &arg::<Vec<types::Track>>(a, 0),
            &arg::<String>(a, 1),
            &arg::<String>(a, 2),
            by_year,
            &icu(),
        ))
    });
    map.insert("albums.yearOrder", |a| {
        out(albums::year_order(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("search.foldText", |a| out(search::fold_text(&arg::<String>(a, 0))));
    map.insert("search.queryWords", |a| out(search::query_words(&arg::<String>(a, 0))));
    map.insert("search.searchRank", |a| {
        out(search::search_rank::<search::Searchable>(
            &arg(a, 0),
            &arg::<Vec<String>>(a, 1),
        ))
    });
    map.insert("search.searchSongs", |a| {
        let limit = arg::<Option<usize>>(a, 2).unwrap_or(usize::MAX);
        out(search::search_songs(
            &arg::<Vec<search::Searchable>>(a, 0),
            &arg::<String>(a, 1),
            limit,
        ))
    });
    map.insert("search.highlightParts", |a| {
        out(search::highlight_parts(&arg::<String>(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("lists.songsByTitle", |a| {
        let songs: Vec<Song> = arg::<Vec<Value>>(a, 0).into_iter().map(Song).collect();
        let sorted = lists::songs_by_title(&songs, &arg::<String>(a, 1), &icu());
        out(sorted.into_iter().map(|song| song.0).collect::<Vec<_>>())
    });
    map.insert("lists.sortedPlaylists", |a| {
        out(lists::sorted_playlists(
            &arg::<Vec<types::Playlist>>(a, 0),
            &arg::<String>(a, 1),
            &icu(),
        ))
    });
    map.insert("lists.listCards", |a| {
        out(lists::list_cards(
            &arg::<Vec<types::Track>>(a, 0),
            &arg::<Vec<types::Playlist>>(a, 1),
            &arg(a, 2),
            arg::<Option<String>>(a, 3).as_deref(),
            &icu(),
        ))
    });
    map.insert("m3u.serializeM3u", |a| {
        out(m3u::serialize_m3u(
            &arg::<Vec<types::PlaylistEntry>>(a, 0),
            &arg::<String>(a, 1),
        ))
    });
    map.insert("m3u.parseM3u", |a| {
        let files = arg::<Option<Vec<String>>>(a, 2).unwrap_or_default();
        out(m3u::parse_m3u(&arg::<String>(a, 0), &arg::<String>(a, 1), &files))
    });
    map.insert("m3u.playlistName", |a| out(m3u::playlist_name(&arg::<String>(a, 0))));
    map.insert("m3u.folderOf", |a| out(m3u::folder_of(&arg::<String>(a, 0))));
    map.insert("m3u.resolvePath", |a| {
        out(m3u::resolve_path(&arg::<String>(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("m3u.relativePath", |a| {
        out(m3u::relative_path(&arg::<String>(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("format.formatBytes", |a| out(format::format_bytes(arg(a, 0))));
    map.insert("format.formatTrackNumber", |a| {
        out(format::format_track_number(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("format.formatTime", |a| out(format::format_time(arg(a, 0))));
    map.insert("format.dimmedLead", |a| out(format::dimmed_lead(&arg::<String>(a, 0))));
    map.insert("format.clockParts", |a| out(format::clock_parts(arg(a, 0))));
    map.insert("format.trackLead", |a| {
        out(format::track_lead(
            arg::<Option<String>>(a, 0).as_deref(),
            arg(a, 1),
            arg(a, 2),
        ))
    });
    map.insert("format.cleanTrackNumber", |a| {
        out(format::clean_track_number(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("format.formatDuration", |a| out(format::format_duration(arg(a, 0))));
    map.insert("format.audioLine", |a| {
        out(format::audio_line(
            arg::<Option<format::AudioLine>>(a, 0).as_ref(),
            &arg::<String>(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("track-facts.allFacts", |a| out(track_facts::all_facts(&arg(a, 0))));
    map.insert("views.albumFolder", |a| out(views::album_folder(&arg(a, 0))));
    map.insert("views.albumKey", |a| out(views::album_key(&arg(a, 0))));
    map.insert("views.artistKey", |a| out(views::artist_key(&arg(a, 0))));
    map.insert("views.articleLast", |a| out(views::article_last(&arg::<String>(a, 0))));
    map.insert("views.artistName", |a| out(views::artist_name(&arg::<String>(a, 0))));
    map.insert("views.artistOfKey", |a| out(views::artist_of_key(&arg::<String>(a, 0))));
    map.insert("views.albumArtistOf", |a| {
        out(views::album_artist_of(
            &arg::<Vec<types::Track>>(a, 0),
            &arg::<String>(a, 1),
        ))
    });
    map.insert("views.coverOfTracks", |a| {
        out(views::cover_of_tracks(&arg::<Vec<types::Track>>(a, 0)))
    });
    map.insert("views.yearOfTracks", |a| {
        out(views::year_of_tracks(&arg::<Vec<types::Track>>(a, 0)))
    });
    map.insert("views.trackPlace", |a| {
        out(views::track_place(
            &arg::<Vec<types::TreeRow>>(a, 0),
            &arg::<String>(a, 1),
        ))
    });
    map.insert("views.buildViewRows", |a| {
        out(views::build_view_rows(
            arg(a, 0),
            &arg::<Vec<types::Track>>(a, 1),
            &arg(a, 2),
            &arg(a, 3),
            &arg::<Option<Vec<types::Playlist>>>(a, 4).unwrap_or_default(),
            &arg::<Option<std::collections::HashMap<String, String>>>(a, 5).unwrap_or_default(),
            arg::<Option<bool>>(a, 6).unwrap_or_default(),
            &icu(),
        ))
    });
    map.insert("queue.queueOf", |a| {
        out(queue::queue_of(
            &arg::<String>(a, 0),
            &arg::<Vec<String>>(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("queue.sameItem", |a| out(queue::same_item(&arg(a, 0), &arg(a, 1))));
    map.insert("queue.queuedCount", |a| out(queue::queued_count(&arg(a, 0))));
    map.insert("queue.hasQueued", |a| out(queue::has_queued(&arg(a, 0))));
    map.insert("queue.settle", |a| out(queue::settle(&arg(a, 0))));
    map.insert("queue.jumpTo", |a| out(queue::jump_to(&arg(a, 0), arg(a, 1))));
    map.insert("queue.playNextIn", |a| {
        out(queue::play_next_in(
            &arg(a, 0),
            &arg::<Vec<queue::QueueItem>>(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("queue.addTo", |a| {
        out(queue::add_to(
            &arg(a, 0),
            &arg::<Vec<queue::QueueItem>>(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("queue.replaceWith", |a| {
        out(queue::replace_with(
            &arg::<Vec<queue::QueueItem>>(a, 0),
            arg(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("queue.playFrom", |a| {
        out(queue::play_from(
            &arg(a, 0),
            &arg::<Vec<queue::QueueItem>>(a, 1),
            arg(a, 2),
            &arg::<String>(a, 3),
        ))
    });
    map.insert("queue.markQueued", |a| {
        out(queue::mark_queued(&arg(a, 0), arg(a, 1), arg(a, 2)))
    });
    map.insert("queue.removeAt", |a| out(queue::remove_at(&arg(a, 0), arg(a, 1))));
    map.insert("queue.moveTo", |a| {
        out(queue::move_to(&arg(a, 0), arg(a, 1), arg(a, 2), arg(a, 3)))
    });
    map.insert("queue.clearUpcoming", |a| out(queue::clear_upcoming(&arg(a, 0))));
    map.insert("queue.clearPlayed", |a| out(queue::clear_played(&arg(a, 0))));
    map.insert("queue.shuffleUpcoming", |a| {
        out(queue::shuffle_upcoming(&arg(a, 0), || 0.0))
    });
    map.insert("session.knownView", |a| out(session::known_view(&arg(a, 0))));
    map.insert("session.sessionOf", |a| {
        out(session::session_of(
            &arg::<Vec<session::OpenRoot<Value>>>(a, 0),
            arg::<Option<String>>(a, 1).as_deref(),
        ))
    });
    map.insert("session.sameSession", |a| {
        out(session::same_session(
            arg::<Option<session::Session<Value>>>(a, 0).as_ref(),
            &arg(a, 1),
        ))
    });
    map.insert("session.parsePlaybackState", |a| {
        out(session::parse_playback_state(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("session.parseViewState", |a| {
        out(session::parse_view_state(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("session.sessionTabsOf", |a| {
        out(session::session_tabs_of(&arg::<session::Session<Value>>(a, 0)))
    });
    map.insert("session.parseSessionTabs", |a| {
        out(session::parse_session_tabs(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("snapshot.emptySnapshot", |_| out(snapshot::empty_snapshot()));
    map.insert("snapshot.parseMetaSnapshot", |a| {
        out(snapshot::parse_meta_snapshot(&arg::<String>(a, 0)))
    });
    map.insert("snapshot.serializeMetaSnapshot", |a| {
        out(snapshot::serialize_meta_snapshot(&arg(a, 0)))
    });
    map.insert("snapshot.checksumOf", |a| out(snapshot::checksum_of(&arg(a, 0))));
    map.insert("snapshot.applyVerification", |a| {
        let (tracks, meta) = root(a);
        let found = snapshot::apply_verification(
            &tracks,
            &meta,
            &arg::<String>(a, 1),
            &arg::<String>(a, 2),
            &arg(a, 3),
            &arg::<String>(a, 4),
        );
        out(found.map(|recorded| with_root(a, recorded)))
    });
    map.insert("snapshot.applySums", |a| {
        let (tracks, meta) = root(a);
        out(
            match snapshot::apply_sums(&tracks, &meta, &arg::<Vec<snapshot::Sums>>(a, 1), &arg::<String>(a, 2)) {
                Some(summed) => serde_json::json!({ "root": with_root(a, summed.root), "applied": summed.applied }),
                None => serde_json::json!({ "root": a[0], "applied": [] }),
            },
        )
    });
    map.insert("snapshot.applyScanResults", |a| {
        let (tracks, meta) = root(a);
        let found = snapshot::apply_scan_results(
            &tracks,
            &meta,
            &arg::<Vec<snapshot::ScanResult>>(a, 1),
            &Default::default(),
        );
        out(found.map_or_else(|| a[0].clone(), |recorded| with_root(a, recorded)))
    });
    map.insert("snapshot.applyCovers", |a| {
        let (tracks, meta) = root(a);
        let found = snapshot::apply_covers(&tracks, &meta, &arg::<Vec<snapshot::Covered>>(a, 1));
        out(found.map_or_else(|| a[0].clone(), |recorded| with_root(a, recorded)))
    });
    map.insert("snapshot.omitRecords", |a| {
        let given: types::MetaSnapshot = arg(a, 0);
        out(snapshot::omit_records(&given, &arg::<Vec<String>>(a, 1)).unwrap_or(given))
    });
    map.insert("lookup.musicBrainzSearch", |a| out(lookup::music_brainz_search(&a[0])));
    map.insert("lookup.musicBrainzRelease", |a| {
        out(lookup::music_brainz_release(&a[0]))
    });
    map.insert("lookup.discogsSearch", |a| out(lookup::discogs_search(&a[0])));
    map.insert("lookup.discogsRelease", |a| out(lookup::discogs_release(&a[0])));
    map.insert("lookup.parseDiscogsPosition", |a| {
        out(lookup::parse_discogs_position(&arg::<String>(a, 0)))
    });
    map.insert("lookup.parseDuration", |a| {
        out(lookup::parse_duration(&arg::<String>(a, 0)))
    });
    map.insert("lookup.pairTracks", |a| {
        let release: Value = arg(a, 1);
        let tracks: Vec<lookup::ReleaseTrack> = serde_json::from_value(release["tracks"].clone()).expect("its tracks");
        out(lookup::pair_tracks(&files(a), &tracks, &icu()))
    });
    map.insert("lookup.scoreRelease", |a| {
        out(lookup::score_release(&files(a), &arg(a, 1), &icu()))
    });
    map.insert("lookup.lookupPlan", |a| {
        let pairs: Vec<lookup::TrackPair<File>> = arg::<Vec<Value>>(a, 0)
            .into_iter()
            .map(|pair| lookup::TrackPair {
                file: File::from(pair["file"].clone()),
                track: serde_json::from_value(pair["track"].clone()).expect("a track"),
                by: None,
            })
            .collect();
        out(lookup::lookup_plan(&pairs, &arg(a, 1)))
    });
    map.insert("lookup.musicBrainzSearchUrl", |a| {
        let limit = arg::<Option<f64>>(a, 2).unwrap_or(10.0);
        out(lookup::music_brainz_search_url(
            &arg::<String>(a, 0),
            &arg::<String>(a, 1),
            limit,
        ))
    });
    map.insert("lookup.musicBrainzReleaseUrl", |a| {
        out(lookup::music_brainz_release_url(&arg::<String>(a, 0)))
    });
    map.insert("lookup.lookupTerms", |a| {
        out(lookup::lookup_terms(&arg::<Vec<types::Track>>(a, 0)))
    });
    map.insert("lookup.withChanges", |a| {
        out(lookup::with_changes(
            &arg(a, 0),
            &arg::<Vec<lookup::LookupChange>>(a, 1),
            &arg::<Vec<lookup::LookupField>>(a, 2),
        ))
    });
    map.insert("lookup.changedFields", |a| {
        let plans: Vec<Value> = arg(a, 0);
        let plans: Vec<lookup::LookupPlan> = plans
            .into_iter()
            .map(|plan| lookup::LookupPlan {
                track_id: plan["trackId"].as_str().unwrap_or_default().into(),
                track: serde_json::from_value(plan["track"].clone()).unwrap_or(None),
                changes: serde_json::from_value(plan["changes"].clone()).expect("its changes"),
            })
            .collect();
        out(lookup::changed_fields(&plans))
    });
    map.insert("lookup.discogsSearchUrl", |a| {
        let limit = arg::<Option<f64>>(a, 2).unwrap_or(10.0);
        out(lookup::discogs_search_url(
            &arg::<String>(a, 0),
            &arg::<String>(a, 1),
            limit,
        ))
    });
    map.insert("lookup.discogsReleaseUrl", |a| {
        out(lookup::discogs_release_url(&arg::<String>(a, 0)))
    });
    map.insert("lookup.discogsHeaders", |a| {
        out(lookup::discogs_headers(&arg::<String>(a, 0)))
    });
    map.insert("lookup.paceOf", |a| {
        out(lookup::pace_of(
            arg(a, 0),
            &arg::<Option<String>>(a, 1).unwrap_or_default(),
        ))
    });
    map.insert("lookup.mergeCandidates", |a| {
        out(lookup::merge_candidates(&arg::<Vec<Vec<Value>>>(a, 0), |item| {
            item["fit"].as_f64().unwrap_or(0.0)
        }))
    });
    map.insert("lookup.coverArtUrl", |a| {
        out(lookup::cover_art_url(
            &arg::<String>(a, 0),
            arg::<Option<u32>>(a, 1).unwrap_or(1200),
        ))
    });
    map.insert("lookup.coverWanted", |a| {
        out(lookup::cover_wanted(&arg::<Vec<types::Track>>(a, 0)))
    });
    map.insert("lookup.scaledSize", |a| {
        out(lookup::scaled_size(arg(a, 0), arg(a, 1), arg(a, 2)))
    });
    map.insert("bpm.tempoWeight", |a| out(bpm::tempo_weight(arg(a, 0))));
    map.insert("output.parseOutputKind", |a| {
        out(output::parse_output_kind(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("output.settingsFor", |a| {
        out(output::settings_for(arg(a, 0), arg::<Option<String>>(a, 1).as_deref()))
    });
    map.insert("output.devicesFor", |a| {
        out(output::devices_for(arg(a, 0), &arg::<Vec<output::DeviceInfo>>(a, 1)))
    });
    map.insert("output.formatRate", |a| out(output::format_rate(arg(a, 0))));
    map.insert("spectrum.spectrumBands", |a| {
        // The bins as bytes (a `Uint8Array`), or as a plain list.
        let bins = if a[0].get("$bytes").is_some() {
            bytes(a, 0)
        } else {
            arg(a, 0)
        };
        out(spectrum::spectrum_bands(
            &bins,
            arg::<i64>(a, 1).max(0) as usize,
            arg(a, 2),
            arg::<Option<spectrum::Range>>(a, 3).unwrap_or(spectrum::SPECTRUM_RANGE),
            arg::<Option<f64>>(a, 4).unwrap_or(0.0),
            arg::<Option<spectrum::Decibels>>(a, 5).unwrap_or(spectrum::SPECTRUM_DECIBELS),
        ))
    });
    map.insert("spectrum.foldBands", |a| {
        out(spectrum::fold_bands(
            &arg::<Vec<f64>>(a, 0),
            arg::<i64>(a, 1).max(0) as usize,
        ))
    });
    map.insert("spectrum.spectrumLookOf", |a| {
        out(spectrum::spectrum_look_of(&arg(a, 0)))
    });
    map.insert("spectrum.peakFallOf", |a| out(spectrum::peak_fall_of(&arg(a, 0))));
    map.insert("spectrum.peakMotion", |a| {
        out(spectrum::peak_motion(spectrum::peak_fall_of(&arg(a, 0))))
    });
    map.insert("output.describeFormat", |a| {
        out(output::describe_format(&arg::<String>(a, 0), arg(a, 1)))
    });
    map.insert("output.shortFormat", |a| {
        out(output::short_format(&arg::<String>(a, 0), arg(a, 1)))
    });
    map.insert("output.fileUrl", |a| {
        out(output::file_url(&arg::<String>(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("output.fileKind", |a| out(output::file_kind(&arg::<String>(a, 0))));
    map.insert("output.sampleDepth", |a| {
        out(output::sample_depth(&arg::<String>(a, 0)))
    });
    map.insert("machine.formatPercent", |a| {
        out(machine::format_percent(arg(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("machine.formatCelsius", |a| {
        out(machine::format_celsius(arg(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("machine.clampPercent", |a| out(machine::clamp_percent(arg(a, 0))));
    map.insert("machine.machineTone", |a| {
        out(machine::machine_tone(arg(a, 0), arg(a, 1)))
    });
    map.insert("machine.shownSensors", |a| {
        out(machine::shown_sensors(&arg::<Vec<machine::MachineSensor>>(a, 0)))
    });
    map.insert("machine.isMachineReading", |a| {
        out(machine::is_machine_reading(&arg::<Value>(a, 0)))
    });
    map.insert("ipod.folded", |a| out(ipod::folded(&arg::<String>(a, 0))));
    map.insert("ipod.songKey", |a| {
        let song: ipod::SongName = arg(a, 0);
        out(ipod::song_key(&song.title, &song.artist))
    });
    map.insert("ipod.likelyDuplicates", |a| {
        out(ipod::likely_duplicates(
            &arg::<Vec<ipod::SongName>>(a, 0),
            &arg::<Vec<ipod::SongName>>(a, 1),
        ))
    });
    map.insert("ipod.isSendable", |a| {
        let audio: Option<Value> = arg(a, 1);
        let bits = audio.and_then(|audio| audio["bits"].as_f64());
        out(ipod::is_sendable(&arg::<String>(a, 0), bits))
    });
    map.insert("ipod.isRockboxSendable", |a| {
        out(ipod::is_rockbox_sendable(&arg::<String>(a, 0)))
    });
    map.insert("ipod.rockboxFolder", |a| {
        out(ipod::rockbox_folder(&arg::<String>(a, 0)))
    });
    map.insert("ipod.rockboxPlace", |a| {
        let layout = arg::<Option<ipod::RockboxLayout>>(a, 2).unwrap_or_default();
        out(ipod::rockbox_place(&arg::<String>(a, 0), &arg(a, 1), &layout))
    });
    map.insert("ipod.rockboxShown", |a| out(ipod::rockbox_shown(&arg(a, 0))));
    map.insert("ipod.sendableTo", |a| {
        out(ipod::sendable_to(&arg::<Vec<ipod::SendCandidate>>(a, 0), arg(a, 1)))
    });
    map.insert("ipod.ipodCoverName", |a| {
        out(ipod::ipod_cover_name(&arg::<String>(a, 0), arg(a, 1)))
    });
    map.insert("ipod.ipodSongMetadata", |a| {
        out(ipod::ipod_song_metadata(
            &arg(a, 0),
            arg::<Option<String>>(a, 1).as_deref(),
        ))
    });
    map.insert("ipod.inGroups", |a| {
        out(ipod::in_groups(&arg::<Vec<Value>>(a, 0), arg(a, 1)))
    });
    map.insert("ipod.ipodModel", |a| out(ipod::ipod_model(&arg(a, 0))));
    map.insert("ipod.ipodUsage", |a| {
        out(ipod::ipod_usage(arg(a, 0), arg(a, 1), arg(a, 2)))
    });
    map.insert("ipod.usageParts", |a| out(ipod::usage_parts(&arg(a, 0), &arg(a, 1))));
    map.insert("ipod.libraryCounts", |a| {
        let tracks: Vec<Value> = arg(a, 0);
        let read: Vec<(f64, types::TrackMetadata)> = tracks
            .iter()
            .map(|track| {
                let metadata = serde_json::from_value(track["metadata"].clone()).expect("tags");
                (track["size"].as_f64().unwrap_or(0.0), metadata)
            })
            .collect();
        out(ipod::library_counts(
            read.iter().map(|(size, metadata)| (*size, metadata)),
        ))
    });
    map.insert("ipod.formatDriveSize", |a| {
        out(ipod::format_drive_size(arg(a, 0), &arg::<String>(a, 1)))
    });
    map.insert("ipod.rockboxLibraryPaths", |a| {
        out(ipod::rockbox_library_paths(&arg::<Vec<String>>(a, 0)))
    });
    map.insert("duplicates.tagsFilled", |a| out(duplicates::tags_filled(&arg(a, 0))));
    map.insert("duplicates.keptOf", |a| {
        let group: Vec<types::Track> = arg(a, 0);
        let all: Vec<types::Track> = arg(a, 1);
        out(duplicates::kept_of(&group.iter().collect::<Vec<_>>(), &all, &icu()))
    });
    map.insert("duplicates.bestOf", |a| {
        let group: Vec<types::Track> = arg(a, 0);
        out(duplicates::best_of(&group.iter().collect::<Vec<_>>(), &icu()))
    });
    map.insert("duplicates.findDuplicates", |a| {
        out(duplicates::find_duplicates(&arg::<Vec<types::Track>>(a, 0), &icu()))
    });
    map.insert("duplicates.extraCopies", |a| {
        out(duplicates::extra_copies(
            &arg::<Vec<duplicates::DuplicateGroup>>(a, 0),
            &arg::<Vec<types::Track>>(a, 1),
            &icu(),
        ))
    });
    map.insert("drop.patternFor", |a| {
        out(drop::pattern_for(
            &arg(a, 0),
            &arg::<String>(a, 1),
            &arg::<String>(a, 2),
        ))
    });
    map.insert("drop.currentDropPattern", |a| {
        out(drop::current_drop_pattern(arg::<String>(a, 0)))
    });
    map.insert("drop.patternTags", |a| out(drop::pattern_tags(&arg::<String>(a, 0))));
    map.insert("drop.missingTags", |a| {
        out(drop::missing_tags(&arg::<String>(a, 0), &arg(a, 1)))
    });
    map.insert("drop.tidyTags", |a| out(drop::tidy_tags(&arg(a, 0))));
    map.insert("drop.tagsChanged", |a| out(drop::tags_changed(&arg(a, 0), &arg(a, 1))));
    map.insert("drop.recoverTags", |a| {
        out(drop::recover_tags(
            &arg::<String>(a, 0),
            &arg::<String>(a, 1),
            &arg(a, 2),
        ))
    });
    map.insert("drop.dropPath", |a| {
        out(drop::drop_path(&arg::<String>(a, 0), &arg::<String>(a, 1), &arg(a, 2)))
    });
    map.insert("cover.coverToDataUrl", |a| {
        out(cover::cover_to_data_url(&wire_cover(a, 0)))
    });
    map.insert("cover.dataUrlToCover", |a| {
        out(cover::data_url_to_cover(&arg::<String>(a, 0)).map(|cover| cover_json(&cover)))
    });
    map.insert("cover.fromBase64", |a| {
        out(cover::from_base64(&arg::<String>(a, 0)).map(|data| bytes_json(&data)))
    });
    map.insert("cover.coverName", |a| out(cover::cover_name(&wire_cover(a, 0))));
    map.insert("cover.coverMime", |a| out(cover::cover_mime(&arg::<String>(a, 0))));
    map.insert("cover.refName", |a| {
        out(cover::ref_name(arg::<Option<String>>(a, 0).as_deref()))
    });
    map.insert("cover.editFor", |a| {
        let edit = cover::edit_for(&arg(a, 0), &arg(a, 1));
        let fields: Map<String, Value> = edit
            .fields
            .into_iter()
            .map(|(wire, value)| (wire.into(), value.into()))
            .collect();
        let cover = match edit.cover {
            cover::CoverEdit::Keep => serde_json::json!({ "keep": true }),
            cover::CoverEdit::Remove => serde_json::json!({ "remove": true }),
            cover::CoverEdit::Set(cover) => serde_json::json!({ "set": cover_json(&cover) }),
        };
        out(serde_json::json!({ "fields": fields, "cover": cover }))
    });
    map
}

/// A `{ mime, data: { "$bytes" } }` argument, as the tag engine's picture.
fn wire_cover(args: &[Value], at: usize) -> cover::WireCover {
    cover::WireCover {
        mime: args[at]["mime"].as_str().unwrap_or_default().into(),
        data: bytes(&[args[at]["data"].clone()], 0),
    }
}

/// Bytes as the fixtures write them.
fn bytes_json(data: &[u8]) -> Value {
    serde_json::json!({ "$bytes": js::base64_encode(data) })
}

/// A picture as the fixtures write it.
fn cover_json(cover: &cover::WireCover) -> Value {
    serde_json::json!({ "mime": cover.mime, "data": bytes_json(&cover.data) })
}

/// A root's tracks and snapshot, from the first argument.
fn root(args: &[Value]) -> (Vec<types::Track>, types::MetaSnapshot) {
    let given = &args[0];
    (
        serde_json::from_value(given["tracks"].clone()).expect("its tracks"),
        serde_json::from_value(given["metaSnapshot"].clone()).expect("its snapshot"),
    )
}

/// The first argument, a root, with these tracks and snapshot: the rest of it as it was.
fn with_root(args: &[Value], recorded: snapshot::Recorded) -> Value {
    let mut root = args[0].clone();
    root["tracks"] = serde_json::to_value(recorded.tracks).expect("tracks");
    root["metaSnapshot"] = serde_json::to_value(recorded.meta_snapshot).expect("a snapshot");
    root
}

/// A file as the fixture gives it, every field kept.
#[derive(Clone, serde::Serialize)]
#[serde(transparent)]
struct File {
    value: Value,
    #[serde(skip)]
    metadata: types::TrackMetadata,
}

impl From<Value> for File {
    fn from(value: Value) -> Self {
        let metadata = serde_json::from_value(value["metadata"].clone()).expect("its tags");
        File { value, metadata }
    }
}

impl lookup::LookupFile for File {
    fn id(&self) -> &str {
        self.value["id"].as_str().unwrap_or_default()
    }
    fn name(&self) -> &str {
        self.value["name"].as_str().unwrap_or_default()
    }
    fn relative_path(&self) -> &str {
        self.value["relativePath"].as_str().unwrap_or_default()
    }
    fn metadata(&self) -> &types::TrackMetadata {
        &self.metadata
    }
    fn length(&self) -> Option<f64> {
        self.value["audio"]["durationMs"].as_f64()
    }
}

/// The files of the first argument.
fn files(args: &[Value]) -> Vec<File> {
    arg::<Vec<Value>>(args, 0).into_iter().map(File::from).collect()
}

/// A song as the fixture gives it, every field kept.
#[derive(Clone)]
struct Song(Value);

impl lists::Titled for Song {
    fn title(&self) -> &str {
        let title = self.0["metadata"]["title"].as_str().unwrap_or_default();
        if title.is_empty() {
            self.0["name"].as_str().unwrap_or_default()
        } else {
            title
        }
    }

    fn path(&self) -> &str {
        self.0["relativePath"].as_str().unwrap_or_default()
    }
}

/// CLDR's collation, as the native hosts sort.
fn icu() -> jackbird_ui_engine::text::Icu {
    jackbird_ui_engine::text::Icu::new()
}

/// `null` fields dropped, deeply (an object's `null` or missing field is the same), and numbers
/// as JSON has them.
fn normal(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(normal).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .filter(|(_, field)| !field.is_null())
                .map(|(key, field)| (key, normal(field)))
                .collect::<Map<_, _>>(),
        ),
        // JSON has one kind of number: a whole one is the same written 30 or 30.0.
        Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 9e15 => Value::from(float as i64),
            _ => Value::Number(number),
        },
        other => other,
    }
}

/// Equal, a number within a rounding's error of another (a cosine computed twice may differ in its
/// last bit between JavaScript's and Rust's maths).
fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => match (left.as_f64(), right.as_f64()) {
            (Some(left), Some(right)) => (left - right).abs() <= 1e-12 * left.abs().max(right.abs()).max(1.0),
            _ => left == right,
        },
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len() && left.iter().zip(right).all(|(left, right)| same(left, right))
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(key, value)| right.get(key).is_some_and(|other| same(value, other)))
        }
        _ => left == right,
    }
}

#[test]
fn every_fixture_holds() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let functions = functions();
    let mut files: Vec<_> = [here.join("../../fixtures/helpers"), here.join("tests/fixtures")]
        .iter()
        .flat_map(|folder| std::fs::read_dir(folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display())))
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let mut failures = Vec::new();
    let mut calls = 0;
    for file in files {
        let fixture: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("a fixture")).expect("JSON");
        let module = fixture["module"].as_str().expect("its module");
        assert_eq!(
            file.file_stem().and_then(|stem| stem.to_str()),
            Some(module),
            "{}",
            file.display()
        );
        for case in fixture["cases"].as_array().expect("its cases") {
            let name = format!("{module}.{}", case["fn"].as_str().expect("its fn"));
            let Some(function) = functions.get(name.as_str()) else {
                failures.push(format!("{name}: no Rust function for it"));
                continue;
            };
            let throws = case["throws"].as_bool().unwrap_or(false);
            for call in case["calls"].as_array().expect("its calls") {
                let args = call[0].as_array().expect("the arguments");
                calls += 1;
                match (function(args), throws) {
                    (Err(_), true) => {}
                    (Ok(got), true) => failures.push(format!("{name}({}): {got}, expected an error", call[0])),
                    (Err(error), false) => failures.push(format!("{name}({}): the error {error}", call[0])),
                    (Ok(got), false) => {
                        let (got, expected) = (normal(got), normal(call[1].clone()));
                        if !same(&got, &expected) {
                            failures.push(format!(
                                "{name}({}): {got}, expected {expected} ({})",
                                call[0], case["name"]
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {calls} calls:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn normal_drops_null_fields_deeply() {
    let value = serde_json::json!({ "a": null, "b": [null, { "c": null, "d": 1 }] });
    assert_eq!(normal(value), serde_json::json!({ "b": [null, { "d": 1 }] }));
}
