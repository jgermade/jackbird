// The library's view models as Flutter sees them (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// P2 step 8): one notifier that mirrors them, as the web's `src/lib/ui-engine/library.ts` does, and
// `send` for what the person does. Nothing here decides: each patch the engine sends replaces its
// part. The folder is read natively (`rust/src/api/library.rs`); F1 draws these.

import 'dart:async';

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

  /// A play the engine counted (F3), and already told the root's server if it is on one.
  void Function(String root, String path)? onPlayed;

  /// The music to keep across a restart (a JSON text, "" for none): given back with `restorePlayback`.
  void Function(String saved)? onKeepPlayback;

  /// A short word to show for a while (tracks queued): the app shows it as a toast.
  void Function(Text text)? onToast;

  /// What a menu's item asks of the interface (a pane in view, the iPod's or the picture's dialog).
  void Function(MenuAct act)? onMenuAct;

  /// Who is using the server the app speaks to (P5 step 5): signing in, who is in. Null until
  /// the account starts (`startAccount`).
  AccountView? account;

  /// The sessions' tokens, by server: kept by the app (`onSessionToken`) and given back at start.
  final Map<String, String> sessions = {};

  /// A session's token a server gave (or, null, ended): the app keeps it across a restart.
  void Function(String server, String? token)? onSessionToken;

  /// Someone signed in (true), or signing in was given up (false).
  void Function(bool done)? onSignedIn;

  /// The app starts again (signed out, or the session ended while someone was in).
  void Function()? onReload;

  /// The rename tab's pattern and way, as last chosen (the engine is told them: `setRenamePattern`).
  String renamePattern = '%track% - %title%';
  Direction renameDirection = Direction.toName;

  void setRenamePattern(String pattern) {
    renamePattern = pattern;
    send(engine.LibraryIntent.renamePattern(pattern: pattern));
    notifyListeners();
  }

  void setRenameDirection(Direction direction) {
    renameDirection = direction;
    send(engine.LibraryIntent.renameDirection(direction: direction));
    notifyListeners();
  }

  /// Where the songs dropped land, by patterns (src/helpers/drop.ts's), and what their names give.
  String dropPattern = '%artist%/%year% - %album%/%track% %title%';
  String dropReadPattern = '%artist% - %album%/%track% %title%';
  String dropCompilationPattern = '_compilations/%album%/%track% %title%';

  void setDropPatterns({String? pattern, String? readPattern, String? compilationPattern}) {
    dropPattern = pattern ?? dropPattern;
    dropReadPattern = readPattern ?? dropReadPattern;
    dropCompilationPattern = compilationPattern ?? dropCompilationPattern;
    send(
      engine.LibraryIntent.dropPatterns(
        pattern: dropPattern,
        readPattern: dropReadPattern,
        compilationPattern: dropCompilationPattern,
      ),
    );
  }

  /// The engine works with the patterns and the way chosen.
  Future<void> tellChoices() async {
    await send(engine.LibraryIntent.renamePattern(pattern: renamePattern));
    await send(engine.LibraryIntent.renameDirection(direction: renameDirection));
    setDropPatterns();
  }

  /// The jobs started here (`job`), by number, until their `JobDone` patch.
  final Map<int, Completer<JobEnd>> _jobs = {};
  int _nextJob = 0;

  /// Something the person did that the engine runs as a job (a save, a rename, a drop landing):
  /// ended once its `JobDone` patch comes.
  Future<JobEnd> job(engine.LibraryIntent Function(BigInt id) intent) {
    final id = ++_nextJob;
    final ended = Completer<JobEnd>();
    _jobs[id] = ended;
    send(intent(BigInt.from(id))).catchError((Object _) {
      if (_jobs.remove(id) case final waiting?) waiting.complete(const JobEnd(ok: false, stale: false));
    });
    return ended.future;
  }

  /// Opens a menu for `target`: its items, once the engine made them (none if it made none in time).
  Future<List<MenuItem>> openMenu(MenuFor target) async {
    menu = const [];
    final made = Completer<List<MenuItem>>();
    void heard() {
      if (menu.isNotEmpty && !made.isCompleted) made.complete(menu);
    }

    addListener(heard);
    try {
      await send(engine.LibraryIntent.openMenu(target: target, facts: const MenuFacts(sendToIpod: false)));
      return await made.future.timeout(const Duration(seconds: 2), onTimeout: () => const []);
    } finally {
      removeListener(heard);
    }
  }

  /// Files or folders dropped from the system on the tab in front: the drop's dialog opens.
  Future<void> dropFiles(List<String> paths) => engine.libraryDrop(paths: paths);

  /// The root in front.
  RootView? get active {
    for (final root in roots) {
      if (root.active) return root;
    }
    return null;
  }

  /// Starts the library: every change to its view models comes through here.
  void start() {
    engine.startLibrary().listen(apply);
    tellChoices();
  }

  /// Opens a folder of this device as a tab in front; its root's id.
  Future<String> open(String path) => engine.openLibraryFolder(path: path);

  /// The session is kept in `file` from now on (a JSON file in the app's data folder); the folders
  /// it holds are opened again first, the one kept in front put back there. The roots reopened.
  Future<List<String>> restore(String file) => engine.restoreLibrary(file: file);

  /// Something the person did.
  Future<void> send(engine.LibraryIntent intent) => engine.libraryIntent(intent: intent);

  /// The account speaks to the server at `home` (`https://music.example.org`), with the sessions
  /// the app kept: who is in there, or what signing in asks.
  Future<void> startAccount(String home, {Map<String, String> kept = const {}}) async {
    for (final MapEntry(:key, :value) in kept.entries) {
      sessions[key] = value;
      await engine.libraryToken(server: key, token: value);
    }
    await send(engine.LibraryIntent.account(act: AccountAct.start(home: home)));
  }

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
        case engine.LibraryPatch_JobDone(:final job, :final ok, :final stale):
          _jobs.remove(job.toInt())?.complete(JobEnd(ok: ok, stale: stale));
        // The queue and the playlists follow a rename or a deletion in the engine.
        // No artist's picture is drawn here yet (F1).
        case engine.LibraryPatch_Artists():
        case engine.LibraryPatch_Renamed():
        case engine.LibraryPatch_Removed():
          break;
        case engine.LibraryPatch_Account(:final field0):
          account = field0;
        case engine.LibraryPatch_SignedIn(:final done):
          onSignedIn?.call(done);
        case engine.LibraryPatch_Reload():
          onReload?.call();
        case engine.LibraryPatch_SessionToken(:final server, :final token):
          if (token == null) {
            sessions.remove(server);
          } else {
            sessions[server] = token;
          }
          onSessionToken?.call(server, token);
        // The app opens no server's music yet: its people, its parts and one's own there wait for it.
        case engine.LibraryPatch_People():
        case engine.LibraryPatch_Server():
        case engine.LibraryPatch_Mine():
          break;
      }
    }
    notifyListeners();
  }
}

/// How a job ended: everything done; a song someone else saved meanwhile read again.
class JobEnd {
  const JobEnd({required this.ok, required this.stale});
  final bool ok;
  final bool stale;
}

/// A queue row's part (`LibraryModel.partOf`).
enum QueuePart { played, current, queued, suggested }
