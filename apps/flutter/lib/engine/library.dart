// The library's view models as Flutter sees them (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// P2 step 8): one notifier that mirrors them, as the web's `src/lib/ui-engine/library.ts` does, and
// `send` for what the person does. Nothing here decides: each patch the engine sends replaces its
// part. The folder is read natively (`rust/src/api/library.rs`); F1 draws these.

import 'package:flutter/foundation.dart';

import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart';
import '../src/rust/api/wire.dart';

/// The engine's library, as last sent.
class LibraryModel extends ChangeNotifier {
  /// The roots, in their tabs' order.
  List<RootView> roots = const [];

  /// Each root's tracks, by id, in the order the engine holds them.
  final Map<String, Map<String, Track>> tracks = {};

  /// Each root's playlists.
  final Map<String, List<Playlist>> playlists = {};

  /// What the library says.
  Notice notice = const Notice();

  /// What the search finds in the active root.
  SearchView found = SearchView(query: '', artists: const [], albums: const [], results: const [], total: 0);

  /// The root the shelf is of.
  String? shelfRoot;
  List<TreeRow> rows = const [];
  Levels levels = const Levels(open: [], rows: []);
  ScopeView scope = const ScopeView(label: '', trackIds: [], ordered: false, whole: true);
  List<Crumb> crumbs = const [];
  List<AlbumView> albums = const [];
  List<ListCard> lists = const [];

  /// The selection's dialog, as the engine keeps it (F2 draws it), and its form.
  engine.LibraryPatch_Dialog? dialog;
  TrackMetadata? dialogForm;

  /// The dialog's Rename tab, while it shows (F2 draws it).
  engine.LibraryPatch_Rename? rename;

  /// The playlist dialog, as the engine keeps it (F2 draws it).
  PlaylistDialogView? playlistDialog;

  /// The drop's placeholder and dialog, and "Copy to…" (F2 draws them).
  DropView? drop;
  CopyView? copy;

  /// The album lookup, as the engine keeps it (F2 draws it).
  LookupView? lookup;

  /// Which file is being written (a save's); `total` 0 when none is.
  Writing writing = const Writing(at: 0, total: 0, name: '');

  /// The items of the menu open, as the engine made them (`openMenu`; F2 draws the menus).
  List<MenuItem> menu = const [];

  /// The queue, as the engine keeps it (its current track, what follows, the keys); null before any.
  QueueView? queue;

  /// The current track's key (`root:track`), as the player loads it; null with nothing queued.
  String? get currentKey {
    final items = queue?.queue?.items;
    final at = queue?.index ?? 0;
    if (items == null || at >= items.length) return null;
    return '${items[at].rootId}:${items[at].trackId}';
  }

  /// A queue row's part, as the queue's dialog shows it: played, playing, queued on purpose, or suggested.
  QueuePart partOf(int at) {
    final index = queue?.index ?? 0;
    if (at < index) return QueuePart.played;
    if (at == index) return QueuePart.current;
    return queue?.queue?.items[at].queued == true ? QueuePart.queued : QueuePart.suggested;
  }

  /// What the engine asks of the app's player (play, pause or resume, again from the start).
  void Function(PlayerAct act)? onPlayerAct;

  /// A play the engine counted (F3): the app counts it where its root counts plays.
  void Function(String root, String path)? onPlayed;

  /// The music to keep across a restart (a JSON text, "" for none): given back with `restorePlayback`.
  void Function(String saved)? onKeepPlayback;

  /// A short word to show for a while (tracks queued): the app shows it as a toast.
  void Function(Text text)? onToast;

  /// What a menu's item asks of the interface (a pane in view, the iPod's or the picture's dialog).
  void Function(MenuAct act)? onMenuAct;

  /// The root in front.
  RootView? get active {
    for (final root in roots) {
      if (root.active) return root;
    }
    return null;
  }

  /// Starts the library: every change to its view models comes through here.
  void start() => engine.startLibrary().listen(apply);

  /// Opens a folder of this device as a tab in front; its root's id.
  Future<String> open(String path) => engine.openLibraryFolder(path: path);

  /// Something the person did.
  Future<void> send(engine.LibraryIntent intent) => engine.libraryIntent(intent: intent);

  /// Puts what the engine sent in the model.
  void apply(List<engine.LibraryPatch> patches) {
    for (final patch in patches) {
      switch (patch) {
        case engine.LibraryPatch_Roots(:final roots):
          this.roots = roots;
          final open = roots.map((root) => root.id).toSet();
          tracks.removeWhere((id, _) => !open.contains(id));
          playlists.removeWhere((id, _) => !open.contains(id));
        case engine.LibraryPatch_Tracks(:final root, :final reset, :final put, :final removed):
          final held = reset ? <String, Track>{} : (tracks[root] ?? <String, Track>{});
          for (final id in removed) {
            held.remove(id);
          }
          for (final track in put) {
            held[track.id] = track;
          }
          tracks[root] = held;
        case engine.LibraryPatch_Playlists(:final root, :final playlists):
          this.playlists[root] = playlists;
        case engine.LibraryPatch_Notice(:final field0):
          notice = field0;
        case engine.LibraryPatch_Search(:final field0):
          found = field0;
        case engine.LibraryPatch_Shelf(:final field0):
          shelfRoot = field0.root;
          if (field0.rows case final sent?) rows = sent;
          if (field0.levels case final sent?) levels = sent;
          if (field0.scope case final sent?) scope = sent;
          if (field0.crumbs case final sent?) crumbs = sent;
          if (field0.albums case final sent?) albums = sent;
          if (field0.lists case final sent?) lists = sent;
        case engine.LibraryPatch_Queue(:final field0):
          queue = field0;
        case engine.LibraryPatch_Player(:final act):
          onPlayerAct?.call(act);
        case engine.LibraryPatch_Played(:final root, :final path):
          onPlayed?.call(root, path);
        case engine.LibraryPatch_KeepPlayback(:final saved):
          onKeepPlayback?.call(saved);
        case engine.LibraryPatch_Writing(:final field0):
          writing = field0;
        case engine.LibraryPatch_Dialog():
          dialog = patch;
        case engine.LibraryPatch_DialogForm(:final field0):
          dialogForm = field0;
        case engine.LibraryPatch_Rename():
          rename = patch;
        case engine.LibraryPatch_PlaylistDialog(:final field0):
          playlistDialog = field0;
        case engine.LibraryPatch_Drop(:final field0):
          drop = field0;
        case engine.LibraryPatch_Copy(:final field0):
          copy = field0;
        case engine.LibraryPatch_Lookup(:final field0):
          lookup = field0;
        case engine.LibraryPatch_Menu(:final items):
          menu = items;
        case engine.LibraryPatch_Toast(:final field0):
          onToast?.call(field0);
        case engine.LibraryPatch_MenuAct(:final field0):
          onMenuAct?.call(field0);
        // The queue and the playlists follow a rename or a deletion in the engine, and no job is
        // started from here yet (F2's dialogs).
        // No artist's picture is drawn here yet (F1).
        case engine.LibraryPatch_Artists():
        case engine.LibraryPatch_Renamed():
        case engine.LibraryPatch_Removed():
        case engine.LibraryPatch_JobDone():
        // The app speaks to no server yet (P5's end): no one signs in.
        case engine.LibraryPatch_Account():
        case engine.LibraryPatch_People():
        case engine.LibraryPatch_Server():
        case engine.LibraryPatch_Mine():
        case engine.LibraryPatch_SignedIn():
        case engine.LibraryPatch_Reload():
          break;
      }
    }
    notifyListeners();
  }
}

/// A queue row's part (`LibraryModel.partOf`).
enum QueuePart { played, current, queued, suggested }
