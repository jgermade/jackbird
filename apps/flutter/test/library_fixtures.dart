// What the library's drawing tests feed the model with: a model that hears its intents, roots,
// songs and rows as the engine sends them.

import 'dart:typed_data';

import 'package:jackbird/engine/library.dart';
import 'package:jackbird/engine/phone.dart' show PhoneOutput;
import 'package:jackbird/src/rust/api/ipod.dart' show IpodFound, IpodLayout, IpodSendPlan, IpodSent, IpodShown;
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/player.dart' show OutputDevice, OutputNow;

/// A model whose intents are heard instead of sent.
class Heard extends LibraryModel {
  final sent = <LibraryIntent>[];

  /// What a song's tempo is measured as (`measureBpm`), in place of the bridge's.
  Future<String> Function(String root, String path)? measure;

  @override
  Future<void> send(LibraryIntent intent) async => sent.add(intent);

  @override
  Future<String> measureBpm(String root, String path) =>
      measure == null ? super.measureBpm(root, path) : measure!(root, path);

  /// How pixels are written as a JPEG (`jpegOf`), in place of the bridge's.
  Future<Uint8List> Function(Uint8List rgba, int width, int height)? jpeg;

  @override
  Future<Uint8List> jpegOf(Uint8List rgba, int width, int height) =>
      jpeg == null ? super.jpegOf(rgba, width, height) : jpeg!(rgba, width, height);

  /// How a picture is kept (`keepPicture`), in place of the bridge's: its reference.
  Future<String> Function(String root, Uint8List jpeg)? keep;

  @override
  Future<String> keepPicture(String root, Uint8List jpeg) =>
      keep == null ? super.keepPicture(root, jpeg) : keep!(root, jpeg);

  /// The tabs closed lately opened again (`reopenRecent`), heard in place of the bridge's.
  final reopened = <ClosedRoot>[];

  @override
  Future<void> reopenRecent(ClosedRoot closed) async => reopened.add(closed);

  /// Whose music is shared with one (`shelves`), in place of the server's.
  List<SharedShelf>? shared;

  @override
  Future<List<SharedShelf>> shelves() => shared == null ? super.shelves() : Future.value(shared);

  /// The server machine's reading (`machine`), in place of the server's; how often it was asked.
  MachineShown? reading;
  var readings = 0;

  @override
  Future<MachineShown?> machine(String language) async {
    readings++;
    return reading;
  }

  /// How "Add music" copies (`addMusic`), in place of the bridge's: what it says as it goes.
  Stream<AddProgress> Function(String root, List<String> paths)? adding;

  @override
  Stream<AddProgress> addMusic(String root, List<String> paths) =>
      adding == null ? super.addMusic(root, paths) : adding!(root, paths);

  /// How a folder of the server's machine is imported (`importServerFolder`), in place of the
  /// bridge's: what it says as it goes.
  Stream<AddProgress> Function(String root, String path)? importing;

  @override
  Stream<AddProgress> importServerFolder(String root, String path) =>
      importing == null ? super.importServerFolder(root, path) : importing!(root, path);

  /// The folders the server has open (`serverFolders`), in place of the server's; those shown as
  /// tabs, and those opened there, heard.
  List<ServerFolder> folders = const [];
  final shownFolders = <ServerFolder>[];
  final openedFolders = <String>[];

  /// Why opening a folder there fails, if it does.
  String? openRefused;

  @override
  Future<List<ServerFolder>> serverFolders() async => folders;

  @override
  Future<String?> showServerFolder(ServerFolder folder, {bool activate = false}) async {
    shownFolders.add(folder);
    return 'folder-root';
  }

  @override
  Future<String?> openServerFolder(String path) async {
    if (openRefused case final why?) throw why;
    openedFolders.add(path);
    return 'folder-root';
  }

  /// The server machine's folders by path (none: its home), in place of its `folders`.
  Map<String?, MachineFolder> machineFolders = const {};

  @override
  Future<MachineFolder> machineFolder(String? path) async => machineFolders[path] ?? (throw 'no such folder: $path');

  /// Whether this device reaches an iPod: none, as a phone, unless a test says so.
  bool reachesIpods = false;

  @override
  bool get ipodsHere => reachesIpods;

  /// The iPods plugged in (`ipods`), in place of the bridge's: those found when looked for, how
  /// often they were, and the mount points seen.
  List<IpodFound> plugged = const [];
  var lookedFor = 0;
  List<String> mounts = const [];

  @override
  Future<void> lookForIpods() async {
    lookedFor++;
    ipods = plugged;
    notifyListeners();
  }

  @override
  Future<List<String>> ipodMounts() async => mounts;

  /// The iPods opened, heard; why one is refused, if it is.
  final openedIpods = <String>[];
  String? ipodRefused;

  @override
  Future<void> openIpod(IpodFound found) async {
    if (ipodRefused case final why?) throw why;
    openedIpods.add(found.path);
  }

  /// What an iPod's tab shows (`ipodShown`), in place of the bridge's (none: not read yet); how
  /// often it was asked, and how often again.
  IpodShown? shownIpod;
  var askedIpod = 0;
  var askedIpodAgain = 0;

  @override
  Future<IpodShown> ipodShown(String root, {bool again = false}) async {
    askedIpod++;
    if (again) askedIpodAgain++;
    return shownIpod ?? (throw 'not read yet');
  }

  /// The libraries an iPod's tab was asked to show, heard: its root, and whether Rockbox's.
  final librariesShown = <(String, bool)>[];

  @override
  Future<void> showIpodLibrary(String root, {required bool rockbox}) async => librariesShown.add((root, rockbox));

  /// The iPods' tabs ejected, heard; why the system would not, if it would not.
  final ejected = <String>[];
  String? ejectRefused;

  @override
  Future<void> ejectDrive(String root) async {
    if (ejectRefused case final why?) throw why;
    ejected.add(root);
  }

  /// Whether songs of a tab can be sent to an iPod from (`ipodCanSendFrom`): a folder's, unless a
  /// test says not.
  bool sendsFrom = true;

  @override
  bool ipodCanSendFrom(String root) => ipodsHere && sendsFrom;

  /// Rockbox's layout as kept (`rockboxLayout`), in place of the bridge's.
  IpodLayout layoutKept = const IpodLayout(
    root: 'Music/%format%',
    pattern: '%artist% - %album%/%track% - %title%',
    compilationRoot: 'Music/%format%',
    compilationPattern: '%album%/%track% - %artist% - %title%',
  );

  @override
  Future<IpodLayout> rockboxLayout() async => layoutKept;

  /// The devices each output can use (`outputDevices`), in place of the system's; the kinds asked,
  /// heard.
  Map<OutputKind, List<OutputDevice>> devices = const {};
  final devicesAsked = <OutputKind>[];

  @override
  Future<List<OutputDevice>> outputDevices(OutputKind kind) async {
    devicesAsked.add(kind);
    return devices[kind] ?? const [];
  }

  /// How the song sounding reaches its device (`outputNow`), as a test says.
  OutputNow? sounding;

  @override
  OutputNow? outputNow() => sounding;

  /// Whether the songs play in the phone's player, as a test says (not by the platform's).
  bool phone = false;

  @override
  bool get onPhone => phone;

  /// What the phone's player can do (`phoneOutput`), in place of the plugin's; how often asked.
  PhoneOutput phoneCan = (possible: false, usb: null);
  var phoneAsked = 0;

  @override
  Future<PhoneOutput> phoneOutput() async {
    phoneAsked++;
    return phoneCan;
  }

  /// The formats the USB DAC takes (`phoneOffered`), as a test says.
  String offered = '';

  @override
  String phoneOffered() => offered;

  /// What a send takes (`ipodSendPlan`), in place of the bridge's: by its target and layout; the
  /// targets and layouts asked, heard.
  IpodSendPlan Function(String target, IpodLayout layout)? planned;
  final plansAsked = <(String, IpodLayout)>[];

  @override
  Future<IpodSendPlan> ipodSendPlan(String root, List<String> tracks, String target, IpodLayout layout) async {
    plansAsked.add((target, layout));
    return planned?.call(target, layout) ?? (throw 'no plan');
  }

  /// The sends asked (`sendToIpod`), heard: their tracks and target; what each did, or why not.
  final sentToIpod = <(List<String>, String)>[];
  IpodSent ipodSentAs = const IpodSent(count: 0, covers: 0, rockbox: false);
  String? sendRefused;

  @override
  Future<IpodSent> sendToIpod(String root, List<String> tracks, String target, IpodLayout layout) async {
    if (sendRefused case final why?) throw why;
    sentToIpod.add((tracks, target));
    return ipodSentAs;
  }

  /// The songs taken off an iPod (`removeFromIpod`), heard; why not, if refused.
  final removedFromIpod = <(String, List<String>)>[];
  String? removeRefused;

  @override
  Future<int> removeFromIpod(String root, List<String> tracks) async {
    if (removeRefused case final why?) throw why;
    removedFromIpod.add((root, tracks));
    return tracks.length;
  }
}

RootView root(
  String id, {
  bool active = false,
  bool loading = false,
  List<String> selected = const [],
  LibraryView view = LibraryView.files,
  bool family = false,
  bool shared = false,
  bool ipod = false,
  bool rockbox = false,
  String? row = 'a/1.mp3',
  String? label,
}) => RootView(
  id: id,
  label: label ?? id.toUpperCase(),
  active: active,
  caps: Caps(
    bulk: !family,
    listed: family,
    readOnly: ipod,
    sums: !family && !ipod,
    ipod: ipod,
    ipodApple: ipod && !rockbox,
    allTracks: ipod && !rockbox,
    family: family,
    shared: shared,
    served: false,
  ),
  loading: loading,
  loaded: 3,
  total: 9,
  view: view,
  expandedAlbums: const [],
  activeRowKey: row,
  selected: selected,
);

Track song(String id, String title, int disc) => Track(
  id: id,
  name: id.split('/').last,
  relativePath: id,
  size: 1,
  checksum: '',
  metadata: TrackMetadata(
    title: title,
    artist: 'Someone',
    album: 'Album A',
    year: '2001',
    genre: 'Rock',
    trackNumber: '1',
    discNumber: '$disc',
    albumArtist: '',
    compilation: '',
    composer: '',
    comment: '',
    lyrics: '',
    bpm: '',
  ),
  audio: const AudioProps(durationMs: 205000, bitrate: 320, sampleRate: 44100, channels: 2, bits: 16, vbr: false),
);

const rows = [
  TreeRow(key: 'a', kind: TreeRowKind.album, album: 'a', label: 'Album A', depth: 0, expanded: true),
  TreeRow(
    key: 'a/1.mp3',
    kind: TreeRowKind.track,
    album: 'a',
    label: 'First song',
    depth: 1,
    trackId: 'a/1.mp3',
    trackNumber: '1',
    artist: 'Someone',
    format: 'MP3',
  ),
];

/// The preferences as the engine sends them by default, with `tone`, `language`, the rows' density,
/// the spectrum's look and peaks, the songs in Files and the output as given.
Preferences preferences({
  Tone tone = Tone.auto,
  String language = '',
  Density density = Density.comfortable,
  SpectrumLook spectrumLook = SpectrumLook.segments,
  PeakFall peakFall = PeakFall.fast,
  bool songsInFolders = false,
  OutputKind output = OutputKind.shared,
  String outputDevice = '',
  bool bitPerfect = false,
  bool ownPlayer = false,
}) => Preferences(
  look: Look.deck,
  tone: tone,
  language: language,
  density: density,
  shownViews: const [LibraryView.files, LibraryView.albums],
  songsInFolders: songsInFolders,
  songsInViews: false,
  articlesLast: true,
  classifyOnlyCharging: true,
  suggestShared: true,
  spectrumLook: spectrumLook,
  peakFall: peakFall,
  autoMini: true,
  transition: Transition.gapless,
  crossfadeSeconds: 6,
  output: output,
  outputDevice: outputDevice,
  bitPerfect: bitPerfect,
  ownPlayer: ownPlayer,
  renamePattern: '%track% - %title%',
  renameDirection: Direction.toName,
  dropPattern: '%album_artist%/%year% - %album%/%track% %title%',
  dropReadPattern: '%artist% - %album%/%track% %title%',
  dropCompilationPattern: '_compilations/%album%/%track% %title%',
  lookupSources: const [LookupSource.musicbrainz, LookupSource.discogs],
  smartLists: const [],
);
