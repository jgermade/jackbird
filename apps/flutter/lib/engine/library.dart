// The library's view models as Flutter sees them (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md,
// P2 step 8): one notifier that mirrors them, as the web's `src/lib/ui-engine/library.ts` does, and
// `send` for what the person does. Nothing here decides: each patch the engine sends replaces its
// part. The folder is read natively (`rust/src/api/library.rs`); F1 draws these.

import 'dart:async';
import 'dart:io' show File, Platform;

import 'package:flutter/foundation.dart';

import '../src/rust/api/ipod.dart' as ipod;
import '../src/rust/api/phone.dart' as phone;
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/player.dart' as player;
import '../src/rust/api/library_wire.dart';
import '../src/rust/api/texts.dart' as texts show say;
import '../src/rust/api/wire.dart';
import 'phone.dart' show PhoneOutput, phoneOutputInfo;

/// The language the person chose in Preferences ("en", "es"), or "" for the system's: what
/// `language()` (library/frame.dart) reads.
String chosenLanguage = '';

/// The engine's library, as last sent.
class LibraryModel extends ChangeNotifier {
  /// The person's preferences, once restored (`restorePreferences`); none before.
  Preferences? preferences;

  /// A file for the person to keep (a list exported as `.m3u8`): its name and what it holds.
  void Function(String name, String text)? onExport;

  /// The preferences to keep across a restart (their JSON): given back with `restorePreferences`.
  void Function(String saved)? onKeepPreferences;

  /// The roots, in their tabs' order.
  List<RootView> roots = const [];

  /// Each root's tracks, by id, in the order the engine holds them.
  final Map<String, Map<String, Track>> tracks = {};

  /// Each root's playlists.
  final Map<String, List<Playlist>> playlists = {};

  /// Each root's artists' pictures (a cover's reference), by artist's name as kept ([artistKey]).
  final Map<String, Map<String, String>> artistPictures = {};

  /// What the library says.
  Notice notice = const Notice();

  /// What the search finds in the active root.
  SearchView found = SearchView(
    query: '',
    artists: const [],
    albums: const [],
    results: const [],
    total: 0,
    suggestions: const [],
    canSave: false,
  );

  /// A query the search's field takes (a suggestion chosen under it): set, then emptied by it.
  final searchTaken = ValueNotifier<String?>(null);

  /// The language the engine was last told its words in.
  String _labelsLanguage = '';

  /// The words the engine lays the shelf out with ("All songs", the automatic lists' names...), told
  /// again when the language changes, as the web's `lib/workspace.ts` does.
  void _tellLabels() {
    final language = switch (chosenLanguage) {
      'en' || 'es' => chosenLanguage,
      _ => PlatformDispatcher.instance.locale.languageCode == 'es' ? 'es' : 'en',
    };
    if (language == _labelsLanguage) return;
    _labelsLanguage = language;
    String said(String key) => texts.say(
      text: Text(key: key, params: const {}, texts: const {}),
      language: language,
    );
    unawaited(
      send(
        engine.LibraryIntent.settings(
          Settings(
            labels: ViewLabels(
              unknownArtist: said('album.unknownArtist'),
              unknownAlbum: said('album.untitled'),
              variousArtists: said('views.variousArtists'),
              missing: said('playlist.missing'),
              liked: said('likes.list'),
              allSongs: said('lists.allSongs'),
              locale: language,
              byTempo: said('lists.byTempo'),
              byKey: said('lists.byKey'),
              unclassified: said('lists.unclassified'),
            ),
            untitled: said('album.untitled'),
          ),
        ),
      ),
    );
  }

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

  /// A root's duplicates, while their dialog asks for them (`askDuplicates`).
  DuplicatesView? duplicates;

  /// The tabs closed lately, newest first, as the bridge keeps them (`recent.json`): "Open"
  /// offers them again.
  List<engine.ClosedRoot> recent = const [];

  /// The email given with a server's address in "Open": the server's dialog starts its sign-in
  /// with it (its code asked at once where the server sends codes), then forgets it.
  String? signInEmail;

  /// A server connected to from "Open": once someone is in, their music opens as a tab.
  bool openWhenIn = false;

  /// Which file is being written (a save's); `total` 0 when none is.
  Writing writing = const Writing(at: 0, total: 0, name: '');

  /// The BPM being worked out (the edit dialog's "Calculate", P7 step 3): which file, of how many;
  /// `total` 0 when none is.
  Writing bpmJob = const Writing(at: 0, total: 0, name: '');
  bool _bpmStopped = false;

  /// A song's tempo, measured natively (`measure_bpm`): a whole number as text, "" when no beat
  /// could be told; fails when the file cannot be read.
  Future<String> measureBpm(String root, String path) => engine.measureBpm(root: root, path: path);

  /// Works out the BPM of `tracks` of `root` in turn, as `src/lib/editor.ts`'s `calculateBpm`: one
  /// track's goes into the form, several tracks' are kept, each its own, for the save (the
  /// engine's). How many could not be told; it stops after the file it is on when asked (`stopBpm`).
  Future<int> calculateBpm(String root, List<Track> tracks) async {
    if (tracks.isEmpty || bpmJob.total > 0) return 0;
    _bpmStopped = false;
    if (tracks.length > 1) await send(const engine.LibraryIntent.clearBpms());
    var failed = 0;
    try {
      for (final (index, track) in tracks.indexed) {
        if (_bpmStopped) break;
        bpmJob = Writing(at: index + 1, total: tracks.length, name: track.name);
        notifyListeners();
        try {
          final bpm = await measureBpm(root, track.relativePath);
          if (bpm.isEmpty) failed++;
          if (!_bpmStopped && bpm.isNotEmpty) {
            await send(engine.LibraryIntent.bpmFound(track: track.id, bpm: bpm));
          }
        } catch (_) {
          failed++;
        }
      }
    } finally {
      bpmJob = const Writing(at: 0, total: 0, name: '');
      notifyListeners();
    }
    return failed;
  }

  /// Stops the BPM being worked out, after the file it is on.
  void stopBpm() => _bpmStopped = true;

  /// Pixels the app's crop drew (RGBA) written as a JPEG, by the bridge (`jpeg_of`).
  Future<Uint8List> jpegOf(Uint8List rgba, int width, int height) =>
      engine.jpegOf(rgba: rgba, width: width, height: height);

  /// An artist's picture in `root`, a cover's reference; none without one.
  String? artistPicture(String? root, String artist) => artistPictures[root]?[artistKey(artist)];

  /// A JPEG kept as a cover is, in `root`'s `.meta/covers/` (else the app's covers): its reference.
  Future<String> keepPicture(String root, Uint8List jpeg) => engine.keepPicture(root: root, jpeg: jpeg);

  /// Gives `artist` in `root` a picture (a JPEG: the crop's), or takes it away (none); then the
  /// folder's `.meta/` is written, unless the root is only read. As `src/lib/artists.ts`'s
  /// `setArtistPicture`: the engine keeps it and sends the root's pictures back (`Artists`).
  Future<void> setArtistPicture(String root, String artist, Uint8List? jpeg) async {
    final picture = jpeg == null ? null : await keepPicture(root, jpeg);
    await send(engine.LibraryIntent.artistPicture(root: root, artist: artistKey(artist), picture: picture));
    final caps = roots.where((one) => one.id == root).firstOrNull?.caps;
    if (caps == null || caps.readOnly) return;
    await send(engine.LibraryIntent.flushMeta(root: root));
  }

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

  /// How many times a track was shown in the library (the page's `ui.revealed`). While
  /// `revealAsked`, the list drawn brings `revealedTrack`'s row (none: the current row) into view
  /// once it lists it, and lets the ask go.
  int revealed = 0;
  bool revealAsked = false;
  String? revealedTrack;

  /// The list drawn is to bring `track`'s row (none: the current row) into view.
  void reveal([String? track]) {
    revealed++;
    revealAsked = true;
    revealedTrack = track;
    notifyListeners();
  }

  /// Shows the song playing in the library (the faceplate's locate key, the page's `locatePlaying`):
  /// one of an iPod's other library first has that library shown, and is waited for as it is read.
  Future<void> locatePlaying() async {
    final items = queue?.queue?.items;
    final at = queue?.index ?? 0;
    if (items == null || at >= items.length) return;
    final (rootId, track) = (items[at].rootId, items[at].trackId);
    final root = roots.where((one) => one.id == rootId).firstOrNull;
    if (root != null && root.caps.ipod && !(tracks[rootId]?.containsKey(track) ?? false)) {
      await showIpodLibrary(rootId, rockbox: root.caps.ipodApple);
      // Read for the first time, its tracks come in as it is read: the song waited for.
      bool read() {
        final shown = roots.where((one) => one.id == rootId).firstOrNull;
        if (shown == null || (tracks[rootId]?.containsKey(track) ?? false)) return true;
        return shown.caps.ipodApple != root.caps.ipodApple && !shown.loading;
      }

      if (!read()) {
        final done = Completer<void>();
        void heard() {
          if (read() && !done.isCompleted) done.complete();
        }

        addListener(heard);
        try {
          await done.future.timeout(const Duration(seconds: 30), onTimeout: () {});
        } finally {
          removeListener(heard);
        }
      }
    }
    await send(engine.LibraryIntent.showTrack(root: rootId, track: track, details: false));
    reveal(track);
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

  /// The server the account speaks to (`https://music.example.org`), once the person connected
  /// to one (`connect`); its music opens as tabs (`openServerMusic`).
  String? home;

  /// A server connected to (or forgotten, null): the app keeps it across a restart.
  void Function(String? home)? onHome;

  /// The people of that server (owners and admins), its parts (sharing, usage, its update) and
  /// one's own there, as the engine keeps them.
  PeopleView? people;
  ServerView? server;
  MineView? mine;

  /// The server's dialog shows: the person opened it, or signing in is asked for.
  bool serverOpen = false;

  void openServer() {
    serverOpen = true;
    notifyListeners();
  }

  /// The server's dialog closed; a sign-in under way is given up.
  void closeServer() {
    serverOpen = false;
    final view = account;
    if (view != null && view.needed && view.me == null) {
      send(const engine.LibraryIntent.account(act: AccountAct.cancelSignIn()));
    }
    notifyListeners();
  }

  /// Connects to the server at `address` (`music.example.org`, `192.168.1.20:4646`): the account
  /// speaks to it from now on, with the session kept for it if there is one.
  Future<void> connect(String address) async {
    final server = serverAddress(address);
    if (server == null) return;
    home = server;
    onHome?.call(server);
    await startAccount(server, kept: {server: ?sessions[server]});
  }

  /// Leaves the server: the account speaks to none.
  void forgetServer() {
    home = null;
    account = null;
    people = null;
    server = null;
    mine = null;
    onHome?.call(null);
    notifyListeners();
  }

  /// The music on the server as a tab in front: one's own (`shelf` null) or someone's shared with
  /// one. Its root's id.
  Future<String?> openServerMusic({BigInt? shelf, required String label}) async {
    final at = home;
    if (at == null) return null;
    return engine.openServerLibrary(server: at, shelf: shelf, label: label);
  }

  /// Once someone is in from "Open": their music as a tab in front, then the folders the server
  /// has open (its owners opened them for everyone) behind it, as the page's `addServer`.
  Future<void> openServerTabs(String label) async {
    await openServerMusic(label: label);
    final List<engine.ServerFolder> open;
    try {
      open = await serverFolders();
    } catch (_) {
      return;
    }
    for (final folder in open) {
      await showServerFolder(folder);
    }
  }

  /// A folder of the server's machine opened there (its owners') and as a tab in front: its
  /// root's id.
  Future<String?> openServerFolder(String path) async {
    final at = home;
    if (at == null) return null;
    return engine.openServerFolder(server: at, path: path);
  }

  /// A folder the server has open, as a tab (behind the one in front unless `activate`).
  Future<String?> showServerFolder(engine.ServerFolder folder, {bool activate = false}) async {
    final at = home;
    if (at == null) return null;
    return engine.showServerFolder(server: at, path: folder.path, label: folder.name, activate: activate);
  }

  /// The folders the server has open.
  Future<List<engine.ServerFolder>> serverFolders() async {
    final at = home;
    if (at == null) return const [];
    return engine.serverFolders(server: at);
  }

  /// The folders in a folder of the server's machine (its owners'); its home there with none.
  Future<engine.MachineFolder> machineFolder(String? path) async {
    final at = home;
    if (at == null) throw StateError('no server');
    return engine.machineFolder(server: at, path: path);
  }

  /// Whether this device reaches an iPod: a computer (`src/lib/ipod.ts`'s `ipodsHere`).
  bool get ipodsHere => ipod.ipodsHere();

  /// The iPods plugged in, as last looked for (P7 step 7).
  List<ipod.IpodFound> ipods = const [];

  /// Looks for the iPods plugged in; the tabs of those unplugged close.
  Future<void> lookForIpods() async {
    if (!ipodsHere) return;
    try {
      ipods = await ipod.ipods();
    } catch (_) {
      ipods = const [];
    }
    notifyListeners();
  }

  /// The mount points that hold an iPod: cheap, for watching what is plugged in.
  Future<List<String>> ipodMounts() => ipod.ipodMounts();

  /// Opens a plugged-in iPod as a tab (shows its tab if it is open), its songs as its database
  /// lists them; its SysInfoExtended read over USB first when that is all it lacks. Said once open;
  /// why not, thrown.
  Future<void> openIpod(ipod.IpodFound found) async {
    await ipod.openIpod(path: found.path);
    if (found.needsSysinfo) await lookForIpods();
    onToast?.call(const Text(key: 'ipod.opened', params: {}, texts: {}));
  }

  /// What each iPod's tab shows of it at its foot and in its sheet, as last asked (`watchIpod`);
  /// none until it answers.
  final Map<String, ipod.IpodShown> ipodsShown = {};
  final Map<String, String> _ipodAsked = {};

  /// Whether an iPod is being ejected (its keys wait).
  bool ejecting = false;

  /// What the iPod of the tab `root` shows: what it said of itself, asked once (`again`: its drive
  /// read again, after songs were sent to it or taken off), and its songs as the tab holds them.
  Future<ipod.IpodShown> ipodShown(String root, {bool again = false}) => ipod.ipodShown(root: root, again: again);

  /// Asks what the iPod of `root` shows when its songs changed since last asked (as they are read,
  /// once read), or `again`; its foot and its sheet draw the answer.
  void watchIpod(String root, {bool again = false}) {
    final view = roots.where((one) => one.id == root).firstOrNull;
    if (view == null) return;
    final asked = '${view.loading}:${view.loaded}:${tracks[root]?.length}';
    if (!again && _ipodAsked[root] == asked) return;
    _ipodAsked[root] = asked;
    unawaited(_askIpod(root, again));
  }

  Future<void> _askIpod(String root, bool again) async {
    try {
      final shown = await ipodShown(root, again: again);
      if (!roots.any((one) => one.id == root)) return;
      ipodsShown[root] = shown;
    } catch (_) {
      return;
    }
    notifyListeners();
  }

  /// Shows the Rockbox library of the iPod of the tab `root` (`rockbox`), or its Apple one, read
  /// again in the same tab; the library shown kept for the next time it opens.
  Future<void> showIpodLibrary(String root, {required bool rockbox}) =>
      ipod.showIpodLibrary(root: root, rockbox: rockbox);

  /// Asks the bridge to eject the iPod of the tab `root`: its tabs closed, then its drive let go.
  Future<void> ejectDrive(String root) => ipod.ejectIpod(root: root);

  /// Whether songs of the tab `root` can be sent to an iPod from: a folder of this computer.
  bool ipodCanSendFrom(String root) => ipodsHere && ipod.ipodCanSendFrom(root: root);

  /// The iPods songs can be sent to, as last looked for: those with a library jackbird writes.
  List<ipod.IpodFound> get ipodTargets => [
    for (final one in ipods)
      if (one.sendsTo.isNotEmpty) one,
  ];

  /// The iPods the songs of the tab in front can be copied to: none but from a folder of this computer.
  List<ipod.IpodFound> get sendTargets {
    final from = active?.id;
    return from != null && ipodTargets.isNotEmpty && ipodCanSendFrom(from) ? ipodTargets : const [];
  }

  /// The iPod "Copy to…" was last answered with, until its dialog takes it.
  String? _chosenIpod;

  /// The drive of the iPod chosen in "Copy to…", taken once.
  String? takeChosenIpod() {
    final chosen = _chosenIpod;
    _chosenIpod = null;
    return chosen;
  }

  /// "Copy to…" answered: a tab, or an iPod (`ipod:` and its drive), whose songs the engine hands back.
  Future<void> copyTo(String place) {
    if (place.startsWith('ipod:')) _chosenIpod = place.substring('ipod:'.length);
    return send(engine.LibraryIntent.copyTo(root: place));
  }

  /// Where songs sent to Rockbox's library go, as kept from last time.
  Future<ipod.IpodLayout> rockboxLayout() => ipod.rockboxLayout();

  /// The devices an output can use (Preferences' Sound, P7 step 8d): those that take its mode.
  Future<List<player.OutputDevice>> outputDevices(OutputKind kind) => player.outputDevices(kind: kind);

  /// How the song sounding reaches its device; null before it sounds there.
  player.OutputNow? outputNow() => player.playerSounding();

  /// Whether the songs play in the phone's player (Android): Preferences' output is then the
  /// phone's (bit-perfect to a USB DAC, P7 step 9c).
  bool get onPhone => Platform.isAndroid;

  /// What the phone's player can do: bit-perfect (Android 14 and later), and the DAC connected.
  Future<PhoneOutput> phoneOutput() => phoneOutputInfo();

  /// The formats the USB DAC takes bit-perfect, as the phone's player said last ('': none said).
  String phoneOffered() => phone.phoneOffered();

  /// A send of `tracks` of the tab `root` to the iPod at `target`, as its dialog shows it.
  Future<ipod.IpodSendPlan> ipodSendPlan(String root, List<String> tracks, String target, ipod.IpodLayout layout) =>
      ipod.ipodSendPlan(root: root, tracks: tracks, target: target, layout: layout);

  /// Sends `tracks` of the tab `root` to the iPod at `target` (Rockbox's layout kept when it goes
  /// there).
  Future<ipod.IpodSent> sendToIpod(String root, List<String> tracks, String target, ipod.IpodLayout layout) =>
      ipod.sendToIpod(root: root, tracks: tracks, target: target, layout: layout);

  /// Takes `tracks` of an iPod's tab off it: how many.
  Future<int> removeFromIpod(String root, List<String> tracks) => ipod.removeFromIpod(root: root, tracks: tracks);

  /// Songs were sent to the iPod at `drive`: said, and what its open tabs show of it asked again.
  void ipodSent(String drive, ipod.IpodSent sent) {
    onToast?.call(
      sent.rockbox
          ? Text(key: 'ipod.sentRockbox', n: sent.count, params: {'count': '${sent.count}'}, texts: const {})
          : Text(
              key: 'ipod.sent',
              n: sent.count,
              params: {'count': '${sent.count}', 'covers': '${sent.covers}'},
              texts: const {},
            ),
    );
    for (final MapEntry(key: root, value: shown) in [...ipodsShown.entries]) {
      if (shown.drive == drive) watchIpod(root, again: true);
    }
  }

  /// Songs of the tab `root` were taken off its iPod: said, and what it shows of it asked again.
  void ipodRemoved(String root, int count) {
    onToast?.call(Text(key: 'ipod.removed', n: count, params: {'count': '$count'}, texts: const {}));
    watchIpod(root, again: true);
  }

  /// Ejects the iPod of the tab `root`, named `name` (the page's W6): its tabs closed, then the
  /// system asked to let its drive go; said either way.
  Future<void> ejectIpod(String root, String name) async {
    if (ejecting) return;
    ejecting = true;
    notifyListeners();
    try {
      await ejectDrive(root);
      onToast?.call(Text(key: 'ipod.ejected', params: {'name': name}, texts: const {}));
    } catch (error) {
      onToast?.call(Text(key: 'ipod.ejectFailed', params: {'name': name, 'reason': '$error'}, texts: const {}));
    } finally {
      ejecting = false;
      ipodsShown.remove(root);
      _ipodAsked.remove(root);
      await lookForIpods();
      notifyListeners();
    }
  }

  /// Whose music is shared with one on the server.
  Future<List<engine.SharedShelf>> shelves() async {
    final at = home;
    if (at == null) return const [];
    return engine.libraryShelves(server: at);
  }

  /// The server machine's load and temperatures, written in `language` (its owners; none when
  /// it does not tell them).
  Future<engine.MachineShown?> machine(String language) async {
    final at = home;
    if (at == null) return null;
    return engine.serverMachine(server: at, language: language);
  }

  /// The account's act, the people's, the server's parts' or one's own, waited for.
  Future<JobEnd> accountAct(AccountAct act) => job((id) => engine.LibraryIntent.account(act: act, job: id));
  Future<JobEnd> peopleAct(engine.PeopleIntent act) => job((id) => engine.LibraryIntent.people(act: act, job: id));
  Future<void> serverAct(ServerAct act) => send(engine.LibraryIntent.server(act: act));
  Future<JobEnd> mineAct(MineAct act) => job((id) => engine.LibraryIntent.mine(act: act, job: id));

  /// The rename tab's pattern and way, as last chosen (the engine keeps them with the preferences:
  /// set here at once, as typed, and from the preferences it sends).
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

  /// Where the songs dropped land, by patterns (src/helpers/drop.ts's), and what their names give
  /// (kept with the preferences, as the rename tab's).
  String dropPattern = '%album_artist%/%year% - %album%/%track% %title%';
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

  /// Some preferences changed (the fields given): the engine keeps them and sends them back.
  Future<void> prefer(PreferencesChange change) => send(engine.LibraryIntent.prefer(change));

  /// The preferences kept (the text of `file`, a JSON file in the app's data folder), handed to the
  /// engine; kept there from now on, whenever they change.
  Future<void> restorePreferences(File file) async {
    var saved = '';
    try {
      saved = await file.readAsString();
    } catch (_) {
      // None kept yet, or unreadable: the defaults.
    }
    onKeepPreferences = (saved) {
      file.parent.createSync(recursive: true);
      file.writeAsStringSync(saved);
    };
    await send(engine.LibraryIntent.restorePreferences(saved: saved));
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
      // "Copy to…" with no other tab too, where an iPod plugged in takes the songs (as last looked for).
      final sendToIpod = sendTargets.isNotEmpty;
      await send(
        engine.LibraryIntent.openMenu(
          target: target,
          // The shared queue is the web page's alone yet: never offered here.
          facts: MenuFacts(sendToIpod: sendToIpod, removeFromIpod: false, sharedQueue: false),
        ),
      );
      return await made.future.timeout(const Duration(seconds: 2), onTimeout: () => const []);
    } finally {
      removeListener(heard);
    }
  }

  /// Files or folders dropped from the system on the tab in front: the drop's dialog opens. On an
  /// iPod's tab, the iPods looked for first: whether it can be written is told then.
  Future<void> dropFiles(List<String> paths) async {
    if (active?.caps.ipod ?? false) await lookForIpods();
    await engine.libraryDrop(paths: paths);
  }

  /// The root in front.
  RootView? get active {
    for (final root in roots) {
      if (root.active) return root;
    }
    return null;
  }

  final Completer<void> _started = Completer();

  /// Done when the library answers: its first batch (empty) has come (`start_library`).
  Future<void> get started => _started.future;

  /// Starts the library: every change to its view models comes through here.
  void start() {
    engine.startLibrary().listen((patches) {
      if (!_started.isCompleted) _started.complete();
      apply(patches);
    });
  }

  /// Opens a folder of this device as a tab in front; its root's id.
  Future<String> open(String path) => engine.openLibraryFolder(path: path);

  /// The session is kept in `file` from now on (a JSON file in the app's data folder); the folders
  /// it holds are opened again first, the one kept in front put back there. The roots reopened.
  Future<List<String>> restore(String file) => engine.restoreLibrary(file: file);

  /// Something the person did.
  Future<void> send(engine.LibraryIntent intent) => engine.libraryIntent(intent: intent);

  /// A tab closed lately opened again, as a restart would; one that cannot be (moved, its
  /// permission gone) is said and no longer offered.
  Future<void> reopenRecent(engine.ClosedRoot closed) async {
    try {
      await engine.reopenRecent(saved: closed.saved, label: closed.label);
    } catch (_) {
      onToast?.call(Text(key: 'sources.recentGone', params: {'name': closed.label}, texts: const {}));
    }
  }

  /// "Add music" to the tab `root`: the songs among the files and folders picked (`paths`) copied
  /// into its folder, or uploaded to one's music on a server, where they were in what was picked;
  /// how far it is, then what became of them.
  Stream<engine.AddProgress> addMusic(String root, List<String> paths) => engine.addMusic(root: root, paths: paths);

  /// A folder of the server's machine (`path` there) imported into one's music there, the tab
  /// `root` (its owners): how far it is as it goes, its report or why it stopped last.
  Stream<engine.AddProgress> importServerFolder(String root, String path) =>
      engine.importServerFolder(root: root, path: path);

  /// A server connected to from "Open", with the email to sign in with: the server's dialog
  /// shows its sign-in, and once someone is in their music opens as a tab (`openWhenIn`).
  Future<void> connectFrom(String address, String email) async {
    signInEmail = email.trim().isEmpty ? null : email.trim();
    openWhenIn = true;
    await connect(address);
    openServer();
  }

  /// A root's duplicates asked for (their dialog open), worked out again as its tracks change; or no
  /// longer (none: the dialog closed). Those last said are dropped either way.
  Future<void> askDuplicates(String? root) {
    if (duplicates != null) {
      duplicates = null;
      notifyListeners();
    }
    return send(engine.LibraryIntent.duplicates(root: root));
  }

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
          artistPictures.removeWhere((id, _) => !open.contains(id));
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
        case engine.LibraryPatch_Recent(:final closed):
          recent = closed;
        case engine.LibraryPatch_Export(:final name, :final text):
          onExport?.call(name, text);
        case engine.LibraryPatch_Preferences(:final preferences, :final saved):
          this.preferences = preferences;
          chosenLanguage = preferences.language;
          _tellLabels();
          renamePattern = preferences.renamePattern;
          renameDirection = preferences.renameDirection;
          dropPattern = preferences.dropPattern;
          dropReadPattern = preferences.dropReadPattern;
          dropCompilationPattern = preferences.dropCompilationPattern;
          onKeepPreferences?.call(saved);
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
        case engine.LibraryPatch_Duplicates(:final field0):
          duplicates = field0;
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
        case engine.LibraryPatch_Artists(:final root, :final artists):
          artistPictures[root] = {...?artists};
        // The queue and the playlists follow a rename or a deletion in the engine.
        case engine.LibraryPatch_Renamed():
        case engine.LibraryPatch_Removed():
          break;
        case engine.LibraryPatch_Account(:final field0):
          account = field0;
          // Signing in is asked for (a session gone): the server's dialog shows.
          if (field0.needed && field0.me == null) serverOpen = true;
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
        case engine.LibraryPatch_People(:final field0):
          people = field0;
        case engine.LibraryPatch_Server(:final field0):
          server = field0;
        case engine.LibraryPatch_Mine(:final field0):
          mine = field0;
      }
    }
    // Only what the host does with them (where the music is, kept every second while it plays; a
    // play counted; a file to save): nothing drawn changed, so nothing is drawn again for them.
    if (patches.isNotEmpty &&
        patches.every(
          (patch) =>
              patch is engine.LibraryPatch_KeepPlayback ||
              patch is engine.LibraryPatch_Played ||
              patch is engine.LibraryPatch_Export,
        )) {
      return;
    }
    notifyListeners();
  }
}

/// A server's address as typed (`music.example.org`, `192.168.1.20:4646`, with or without its
/// scheme), as the app asks it: `https://` unless at home (a private or local address: `http://`);
/// null if it is not one.
String? serverAddress(String typed) {
  var text = typed.trim();
  while (text.endsWith('/')) {
    text = text.substring(0, text.length - 1);
  }
  if (text.isEmpty || text.contains(' ')) return null;
  if (!text.startsWith('http://') && !text.startsWith('https://')) {
    final host = text.split(':').first.split('/').first;
    final home =
        host == 'localhost' ||
        host.endsWith('.local') ||
        RegExp(r'^(127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)').hasMatch(host);
    text = '${home ? 'http' : 'https'}://$text';
  }
  final uri = Uri.tryParse(text);
  if (uri == null || uri.host.isEmpty) return null;
  return text;
}

/// How a job ended: everything done; a song someone else saved meanwhile read again.
class JobEnd {
  const JobEnd({required this.ok, required this.stale});
  final bool ok;
  final bool stale;
}

/// A queue row's part (`LibraryModel.partOf`).
enum QueuePart { played, current, queued, suggested }

/// An artist's name as their picture is kept by: without case or spaces round it (the engine's
/// `domain::views::artist_name`, the web's `artistName`).
String artistKey(String name) => name.trim().toLowerCase();

/// The artist an artist's group key names (`@artist:…`); none for another key.
String? artistOfKey(String key) => key.startsWith('@artist:') ? key.substring('@artist:'.length) : null;
