// The library as Flutter draws it (P6 step 2), at a computer's size and a phone's, in both tones:
// test/goldens/ holds what it drew, to put beside the web's and to catch a change. The words are
// the catalogues', said by the built library: run with its path in JACKBIRD_RUST_LIB; skipped
// without. `flutter test --update-goldens` redraws them.

import 'dart:convert' show base64Encode;
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/engine/player.dart';
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/ipod.dart' show IpodFound, IpodPart, IpodSendPlan, IpodShown, IpodSong, IpodSpace;
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/player.dart';
import 'package:jackbird/src/rust/api/wire.dart' as wire;
import 'package:jackbird/src/rust/frb_generated.dart';

import 'faces.dart';
import 'library_fixtures.dart';

/// A root read: its tree with an album open, Details on that album, its two songs.
List<LibraryPatch> library({SearchView? found}) => [
  LibraryPatch.roots(roots: [root('a', active: true, selected: const ['a/2.mp3']), root('b', loading: true)]),
  LibraryPatch.tracks(
    root: 'a',
    reset: true,
    put: [song('a/1.mp3', 'First song', 1), song('a/2.mp3', 'Second song', 1)],
    removed: const [],
  ),
  LibraryPatch.shelf(
    ShelfPatch(
      root: 'a',
      rows: [
        ...rows,
        const TreeRow(
          key: 'a/2.mp3',
          kind: TreeRowKind.track,
          album: 'a',
          label: 'Second song',
          depth: 1,
          trackId: 'a/2.mp3',
          trackNumber: '2',
          artist: 'Someone',
          format: 'FLAC',
        ),
        const TreeRow(key: 'b', kind: TreeRowKind.album, album: 'b', label: 'Album B', depth: 0, expanded: false),
      ],
      levels: Levels(open: [rows[0]], rows: [rows[1]]),
      scope: const ScopeView(label: 'Album A', trackIds: ['a/1.mp3', 'a/2.mp3'], ordered: false, whole: false),
      crumbs: const [Crumb(label: 'Files'), Crumb(key: 'a', label: 'Album A')],
      albums: const [
        AlbumView(
          key: 'someone|album a',
          title: 'Album A',
          artist: 'Someone',
          year: '2001',
          genre: 'Rock',
          discs: [
            DiscView(number: 1, trackIds: ['a/1.mp3', 'a/2.mp3']),
          ],
        ),
      ],
    ),
  ),
  if (found != null) LibraryPatch.search(found),
];

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    await loadFaces();
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });

  Future<void> shot(
    WidgetTester tester,
    String name,
    Size size,
    Brightness tone,
    List<LibraryPatch> patches, {
    PlayerModel? player,
    bool queue = false,
    String? press,
    List<LibraryPatch> then = const [],
    void Function(Heard model)? setup,
    List<String> thenPress = const [],
    MenuAct? act,
  }) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    tester.platformDispatcher.platformBrightnessTestValue = tone;
    addTearDown(tester.view.reset);
    addTearDown(tester.platformDispatcher.clearPlatformBrightnessTestValue);
    final model = Heard()..apply(patches);
    setup?.call(model);
    await tester.pumpWidget(JackbirdApp(model: model, player: player, onOpen: () {}));
    if (queue) {
      await tester.tap(find.byKey(const ValueKey('queue-key')));
      await tester.pumpAndSettle();
    }
    // A key pressed (a dialog opened), then what the engine says.
    if (press != null) {
      await tester.tap(find.byKey(ValueKey(press)));
      await tester.pumpAndSettle();
      model.apply(then);
      await tester.pumpAndSettle();
    }
    // A menu's item chosen that the interface does (a dialog opened).
    if (act != null) {
      model.onMenuAct!(act);
      await tester.pumpAndSettle();
    }
    // Then other keys, in what opened.
    for (final key in thenPress) {
      await tester.tap(find.byKey(ValueKey(key)));
      await tester.pumpAndSettle();
    }
    // The marks' pictures load from the bundle.
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 100)));
    // A spectrum playing draws on every frame, as the page's: it never settles. Its frames for a
    // second, then.
    if (player != null && player.spectral && player.playing) {
      for (var frame = 0; frame < 60; frame++) {
        await tester.pump(const Duration(milliseconds: 16));
      }
    } else {
      await tester.pumpAndSettle();
    }
    await expectLater(find.byType(JackbirdApp), matchesGoldenFile('goldens/$name.png'));
  }

  const sizes = {'1280x800': Size(1280, 800), '400x800': Size(400, 800)};
  const tones = {'silver': Brightness.light, 'graphite': Brightness.dark};
  for (final MapEntry(key: size, value: at) in sizes.entries) {
    for (final MapEntry(key: name, value: tone) in tones.entries) {
      testWidgets('the library at $size, $name', (tester) async {
        await shot(tester, 'library-$size-$name', at, tone, library());
      }, skip: lib == null);
    }
  }

  // The second song playing, the queue named after its album.
  final queued = [
    ...library(),
    LibraryPatch.queue(
      QueueView(
        queue: const PlaybackQueue(
          items: [
            QueueItem(rootId: 'a', trackId: 'a/1.mp3'),
            QueueItem(rootId: 'a', trackId: 'a/2.mp3'),
          ],
          sourceLabel: '',
        ),
        label: const wire.Text(key: '{text}', params: {'text': 'Album A'}, texts: {}),
        index: 1,
        repeat: Repeat.all,
        upcoming: Uint32List.fromList([0]),
        hasNext: true,
        hasPrevious: true,
        asking: false,
        sound: const Sound(transition: Transition.gapless, crossfadeSeconds: 6),
      ),
    ),
  ];
  PlayerModel sounding() => PlayerModel(
    read: () => const PlayerStatus(
      key: 'a:a/2.mp3',
      playing: true,
      position: 65,
      duration: 205,
      codec: 'FLAC',
      rate: 96000,
      bits: 24,
    ),
    toggle: () async {},
    seek: (_) async {},
  )..refresh();
  for (final MapEntry(key: size, value: at) in sizes.entries) {
    for (final MapEntry(key: name, value: tone) in tones.entries) {
      testWidgets('playing, the queue open, at $size, $name', (tester) async {
        await shot(tester, 'playing-$size-$name', at, tone, queued, player: sounding(), queue: true);
      }, skip: lib == null);
    }
  }
  // The display's spectrum (P7 step 8c), a song starting on it: in segments, the peaks falling
  // fast, at 1280×800 in Silver; in fine lines, the peaks falling very slowly, on a phone in
  // Graphite, the music a little lower than it was a moment ago (the peaks still held over it).
  PlayerModel spectral({required bool dropped}) {
    var reads = 0;
    return PlayerModel(
      read: () => const PlayerStatus(
        key: 'a:a/2.mp3',
        playing: true,
        position: 65,
        duration: 205,
        codec: 'FLAC',
        rate: 96000,
        bits: 24,
      ),
      toggle: () async {},
      seek: (_) async {},
      spectrum: (bands) {
        reads++;
        // Music's shape: the bass and the low mids up, the treble lower, a little uneven.
        final lower = dropped && reads > 1 ? .25 : 0.0;
        return [
          for (var band = 0; band < bands; band++)
            (.9 - .45 * band / bands + .08 * (band.isEven ? 1 : -1) - lower).clamp(0.0, 1.0),
        ];
      },
    )..refresh();
  }

  testWidgets('playing, the spectrum in segments', (tester) async {
    await shot(
      tester,
      'playing-spectrum-1280x800-silver',
      const Size(1280, 800),
      Brightness.light,
      queued,
      player: spectral(dropped: false),
    );
  }, skip: lib == null);
  testWidgets('playing on a phone, the spectrum in fine lines, its peaks held', (tester) async {
    await shot(tester, 'playing-spectrum-lines-400x800-graphite', const Size(400, 800), Brightness.dark, [
      ...queued,
      LibraryPatch.preferences(
        preferences: preferences(spectrumLook: SpectrumLook.lines, peakFall: PeakFall.verySlow),
        saved: '{}',
      ),
    ], player: spectral(dropped: true));
  }, skip: lib == null);

  // Preferences (P7 step 8): General with the rows and the display's spectrum; Sound with the
  // output (shared, a USB DAC chosen, and what sounds now), on a computer.
  testWidgets('Preferences, General', (tester) async {
    await shot(tester, 'preferences-general-1280x800-silver', const Size(1280, 800), Brightness.light, [
      ...library(),
      LibraryPatch.preferences(preferences: preferences(), saved: '{}'),
    ], press: 'open-preferences');
  }, skip: lib == null);
  testWidgets('Preferences, Sound', (tester) async {
    await shot(
      tester,
      'preferences-sound-1280x800-graphite',
      const Size(1280, 800),
      Brightness.dark,
      [
        ...library(),
        LibraryPatch.preferences(
          preferences: preferences(outputDevice: 'usb'),
          saved: '{}',
        ),
      ],
      press: 'open-preferences',
      thenPress: ['preferences-section:sound'],
      setup: (model) => model
        ..devices = const {
          OutputKind.shared: [
            OutputDevice(id: 'speakers', name: 'Built-in Speakers', default_: true),
            OutputDevice(id: 'usb', name: 'USB DAC', default_: false),
          ],
        }
        ..sounding = const OutputNow(
          format: 'FLAC 24 bit · 96 kHz',
          device: 'USB DAC',
          rate: '96 kHz',
          fidelity: 'mixer',
          dac: false,
        ),
    );
  }, skip: lib == null);

  // The rows' density (P7 step 8b): the tree's and the queue's rows as tall as Preferences say.
  for (final (density, name, tone) in [
    (Density.compact, 'silver', Brightness.light),
    (Density.spacious, 'graphite', Brightness.dark),
  ]) {
    testWidgets('playing, the rows ${density.name}', (tester) async {
      await shot(
        tester,
        'playing-${density.name}-1280x800-$name',
        const Size(1280, 800),
        tone,
        [
          ...queued,
          LibraryPatch.preferences(
            preferences: preferences(density: density),
            saved: '{}',
          ),
        ],
        player: sounding(),
        queue: true,
      );
    }, skip: lib == null);
  }

  // Albums by artist (P7 step 3): an artist with a picture (round), one without (its frame, their
  // glyph), and under the first, opened, an album with a cover and one without (square).
  testWidgets("the albums by artist, their pictures, at 1280x800, silver", (tester) async {
    final png = await tester.runAsync(() async {
      final recorder = ui.PictureRecorder();
      final canvas = Canvas(recorder);
      canvas.drawRect(const Rect.fromLTWH(0, 0, 64, 64), Paint()..color = const Color(0xFF2E6B8F));
      canvas.drawCircle(const Offset(32, 26), 12, Paint()..color = const Color(0xFFF2C14E));
      canvas.drawRect(const Rect.fromLTWH(12, 44, 40, 20), Paint()..color = const Color(0xFFF2C14E));
      final image = await recorder.endRecording().toImage(64, 64);
      final data = await image.toByteData(format: ui.ImageByteFormat.png);
      image.dispose();
      return 'data:image/png;base64,${base64Encode(data!.buffer.asUint8List())}';
    });
    final artists = [
      LibraryPatch.roots(roots: [root('a', active: true, view: LibraryView.albumsByArtist)]),
      LibraryPatch.tracks(
        root: 'a',
        reset: true,
        put: [song('a/1.mp3', 'First song', 1), song('a/2.mp3', 'Second song', 1)],
        removed: const [],
      ),
      LibraryPatch.shelf(
        ShelfPatch(
          root: 'a',
          rows: [
            TreeRow(
              key: '@artist:someone',
              kind: TreeRowKind.album,
              album: '@artist:someone',
              label: 'Someone',
              depth: 0,
              expanded: true,
              meta: '2',
              cover: png,
              framed: true,
              round: true,
              inView: LibraryView.albumsByArtist,
            ),
            TreeRow(
              key: '@album:someone|album a',
              kind: TreeRowKind.album,
              album: '@album:someone|album a',
              label: 'Album A',
              depth: 1,
              expanded: false,
              sub: '2001',
              cover: png,
              framed: true,
              inView: LibraryView.albumsByArtist,
            ),
            const TreeRow(
              key: '@album:someone|album b',
              kind: TreeRowKind.album,
              album: '@album:someone|album b',
              label: 'Album B',
              depth: 1,
              expanded: false,
              sub: '2004',
              framed: true,
              inView: LibraryView.albumsByArtist,
            ),
            const TreeRow(
              key: '@artist:another',
              kind: TreeRowKind.album,
              album: '@artist:another',
              label: 'Another',
              depth: 0,
              expanded: false,
              meta: '5',
              framed: true,
              round: true,
              inView: LibraryView.albumsByArtist,
            ),
          ],
          crumbs: const [Crumb(label: 'Albums by artist'), Crumb(key: '@artist:someone', label: 'Someone')],
        ),
      ),
      LibraryPatch.artists(root: 'a', artists: {'someone': png!}),
    ];
    await shot(tester, 'library-albums-by-artist-1280x800-silver', const Size(1280, 800), Brightness.light, artists);
  }, skip: lib == null);

  // The duplicates (P7 step 4): exact copies, the one kept; songs that may be the same, the best.
  const duplicates = LibraryPatch.duplicates(
    DuplicatesView(
      root: 'a',
      exact: [
        DuplicateSet(
          key: 'audio:same',
          title: 'First song',
          artist: 'Someone',
          copies: [
            DuplicateCopy(
              id: 'a/1.mp3',
              path: 'Someone/2001 - Album A/01 First song.mp3',
              facts: 'MP3 · 320 kbps · 44.1 kHz · 3:17 · 7.52 MB',
              cover: true,
            ),
            DuplicateCopy(
              id: 'a/2.mp3',
              path: 'Downloads/First song (1).mp3',
              facts: 'MP3 · 320 kbps · 44.1 kHz · 3:17 · 7.52 MB',
              cover: false,
            ),
          ],
          chosen: 'a/1.mp3',
        ),
      ],
      probable: [
        DuplicateSet(
          key: 'song:someone|other',
          title: 'Other',
          artist: 'Someone',
          copies: [
            DuplicateCopy(
              id: 'a/3.flac',
              path: 'Someone/Live/Other.flac',
              facts: 'FLAC · 900 kbps · 44.1 kHz · 16 bits · 3:17 · 25.10 MB',
              cover: false,
            ),
            DuplicateCopy(
              id: 'a/4.mp3',
              path: 'Someone/Other.mp3',
              facts: 'MP3 · 128 kbps · 44.1 kHz · 3:15 · 4.02 MB',
              cover: false,
            ),
          ],
          chosen: 'a/3.flac',
        ),
      ],
      unchecked: 2,
    ),
  );
  for (final MapEntry(key: size, value: at) in sizes.entries) {
    testWidgets('the duplicates at $size, silver', (tester) async {
      await shot(
        tester,
        'duplicates-$size-silver',
        at,
        Brightness.light,
        library(),
        press: 'duplicates-find',
        then: [duplicates],
      );
    }, skip: lib == null);
  }

  // Sources (P7 step 5): the welcome while nothing is open, "Open" over a tab, "Add music".
  const closed = LibraryPatch.recent(
    closed: [
      ClosedRoot(label: 'Vinyl rips', saved: '/music/Vinyl rips'),
      ClosedRoot(label: "Ana's music", saved: 'jackbird-server:2|https://music.example.org'),
    ],
  );
  for (final MapEntry(key: size, value: at) in sizes.entries) {
    for (final MapEntry(key: name, value: tone) in tones.entries) {
      testWidgets('the welcome at $size, $name', (tester) async {
        await shot(tester, 'welcome-$size-$name', at, tone, [closed]);
      }, skip: lib == null);
    }
    testWidgets('"Open" at $size, silver', (tester) async {
      await shot(tester, 'open-$size-silver', at, Brightness.light, [closed, ...library()], press: 'open-sources');
    }, skip: lib == null);
    testWidgets('"Add music" at $size, silver', (tester) async {
      await shot(tester, 'add-music-$size-silver', at, Brightness.light, library(), press: 'add-music');
    }, skip: lib == null);
  }

  // The iPod (P7 step 7): "Open"'s iPod tab on a computer, two plugged in, one only read.
  for (final (size, at, name, tone) in [
    ('1280x800', const Size(1280, 800), 'silver', Brightness.light),
    ('1280x800', const Size(1280, 800), 'graphite', Brightness.dark),
    ('400x800', const Size(400, 800), 'silver', Brightness.light),
  ]) {
    testWidgets('"Open"\'s iPod tab at $size, $name', (tester) async {
      await shot(
        tester,
        'open-ipod-$size-$name',
        at,
        tone,
        [closed, ...library()],
        setup: (model) => model
          ..reachesIpods = true
          ..mounts = ['/media/jo/NANO', '/media/jo/IPOD']
          ..plugged = const [
            IpodFound(
              path: '/media/jo/NANO',
              name: "Jo's nano",
              writable: true,
              needsSysinfo: false,
              rockbox: false,
              sendsTo: 'apple',
            ),
            IpodFound(
              path: '/media/jo/IPOD',
              name: 'Old iPod',
              writable: false,
              needsSysinfo: false,
              rockbox: false,
              sendsTo: '',
            ),
          ],
        press: 'open-sources',
        thenPress: ['sources-tab:ipod'],
      );
    }, skip: lib == null);
  }

  // An iPod's tab (P7 step 7): its foot under its songs; on a computer its sheet in Details.
  final ipodShown = IpodShown(
    drive: '/media/jo/NANO',
    model: 'nano7',
    songs: 1234,
    albums: 98,
    artists: 45,
    music: 5.2e9,
    space: const IpodSpace(
      total: 15.8e9,
      used: 6.1e9,
      free: 9.7e9,
      parts: [
        IpodPart(kind: 'music', bytes: 5.2e9),
        IpodPart(kind: 'covers', bytes: 3e8),
        IpodPart(kind: 'other', bytes: 6e8),
      ],
    ),
    firmware: '1.1.2',
    serial: 'CCQK1234ABCD',
    modelNumber: 'MD480',
    writing: 'ipod.sheet.writable',
  );
  for (final (size, at, name, tone, row) in [
    ('1280x800', const Size(1280, 800), 'silver', Brightness.light, '@ipod'),
    ('1280x800', const Size(1280, 800), 'graphite', Brightness.dark, '@ipod'),
    ('400x800', const Size(400, 800), 'silver', Brightness.light, null),
  ]) {
    testWidgets("an iPod's tab at $size, $name", (tester) async {
      await shot(
        tester,
        'ipod-$size-$name',
        at,
        tone,
        [
          LibraryPatch.roots(
            roots: [root('a', active: true, ipod: true, row: row, label: "Jo's nano")],
          ),
          ...library().skip(1),
        ],
        setup: (model) => model
          ..reachesIpods = true
          ..shownIpod = ipodShown,
      );
    }, skip: lib == null);
  }

  // Its Rockbox library shown (P7 step 7c): the foot's switch, under its key with the eject key.
  testWidgets("an iPod's Rockbox library at 1280x800, silver", (tester) async {
    await shot(
      tester,
      'ipod-rockbox-1280x800-silver',
      const Size(1280, 800),
      Brightness.light,
      [
        LibraryPatch.roots(roots: [root('a', active: true, ipod: true, rockbox: true, label: "Jo's nano")]),
        ...library().skip(1),
      ],
      setup: (model) => model
        ..reachesIpods = true
        ..shownIpod = IpodShown(
          drive: ipodShown.drive,
          model: 'hash58',
          songs: 2,
          albums: 1,
          artists: 1,
          music: 1.8e7,
          space: ipodShown.space,
          rockbox: '3.15',
          writing: 'sources.ipodReadOnly',
        ),
    );
  }, skip: lib == null);

  // The iPod dialog (P7 step 7d): songs of a folder sent to Apple's library of one of two iPods,
  // the one it seems to have already listed; to Rockbox's library, where each goes; one taken off.
  IpodSong toSend(String track, String title, {bool duplicate = false, String place = ''}) => IpodSong(
    track: track,
    path: track,
    title: title,
    duplicate: duplicate,
    compilation: false,
    place: place,
    refused: false,
  );
  const twoIpods = [
    IpodFound(
      path: '/media/jo/NANO',
      name: "Jo's nano",
      writable: true,
      needsSysinfo: false,
      rockbox: false,
      sendsTo: 'apple',
    ),
    IpodFound(
      path: '/media/jo/IPOD',
      name: 'Old iPod',
      writable: false,
      needsSysinfo: false,
      rockbox: true,
      sendsTo: 'rockbox',
    ),
  ];
  void sendsTo(Heard model) => model
    ..reachesIpods = true
    ..plugged = twoIpods
    ..planned = ((target, layout) => target == '/media/jo/IPOD'
        ? IpodSendPlan(
            rockbox: true,
            songs: [
              toSend('a/1.mp3', 'First song', place: 'Music/mp3/Someone - Album A/01 - First song.mp3'),
              toSend('a/2.mp3', 'Second song', place: 'Music/flac/Someone - Album A/02 - Second song.flac'),
            ],
            skipped: 0,
          )
        : IpodSendPlan(
            rockbox: false,
            songs: [toSend('a/1.mp3', 'First song'), toSend('a/2.mp3', 'Second song', duplicate: true)],
            skipped: 1,
          ));
  const sendAct = MenuAct.sendToIpod(root: 'a', tracks: ['a/1.mp3', 'a/2.mp3']);
  testWidgets('the iPod dialog sending to Apple at 1280x800, silver', (tester) async {
    await shot(
      tester,
      'ipod-send-1280x800-silver',
      const Size(1280, 800),
      Brightness.light,
      library(),
      setup: sendsTo,
      act: sendAct,
    );
  }, skip: lib == null);
  testWidgets("the iPod dialog sending to Rockbox's library at 1280x800, graphite", (tester) async {
    await shot(
      tester,
      'ipod-send-rockbox-1280x800-graphite',
      const Size(1280, 800),
      Brightness.dark,
      library(),
      setup: sendsTo,
      act: sendAct,
      thenPress: ['ipod-target:/media/jo/IPOD'],
    );
  }, skip: lib == null);
  testWidgets('the iPod dialog taking a song off at 1280x800, silver', (tester) async {
    await shot(
      tester,
      'ipod-remove-1280x800-silver',
      const Size(1280, 800),
      Brightness.light,
      [
        LibraryPatch.roots(roots: [root('a', active: true, ipod: true, label: "Jo's nano")]),
        ...library().skip(1),
      ],
      setup: (model) => model
        ..reachesIpods = true
        ..shownIpod = ipodShown,
      act: const MenuAct.removeFromIpod(root: 'a', tracks: ['a/1.mp3']),
    );
  }, skip: lib == null);

  // The server's dialog (P7 step 6): an owner in, the Account section and the Server one.
  final owner = Me(
    id: BigInt.one,
    name: 'Jo',
    email: 'jo@example.org',
    confirmed: true,
    role: Role.owner,
    enabled: true,
  );
  final signedIn = LibraryPatch.account(
    AccountView(
      active: true,
      signin: true,
      me: owner,
      smtp: true,
      address: 'https://music.example.org',
      needed: false,
      step: SignInStep.email,
      email: '',
      busy: false,
      loading: false,
      sessions: [
        SessionInfo(
          id: BigInt.from(9),
          agent: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/120.0',
          created: 1.7e9,
          seen: 1.7e9,
        ),
      ],
      passkeys: [KeyInfo(id: BigInt.from(3), name: 'Laptop', created: 1.7e9)],
      keys: [KeyInfo(id: BigInt.from(4), name: 'Symfonium', created: 1.7e9)],
      newKey: '',
      newEmail: '',
    ),
  );
  final serverParts = LibraryPatch.server(
    ServerView(
      sharing: SharingView(loaded: true, everyone: true, people: Uint64List(0), candidates: const [], busy: false),
      usage: UsageView(
        loaded: true,
        songs: BigInt.from(1240),
        bytes: 6.2e9,
        quota: 2e10,
        disk: const Disk(total: 2e12, free: 1.2e12),
      ),
      update: const UpdateView(
        loaded: true,
        version: '1.4.0',
        latest: '1.5.0',
        newer: true,
        can: UpdateWay.yes,
        busy: false,
        done: '',
      ),
    ),
  );
  // "Add music" on one's own music on a server (P7 step 6d), its owner in: uploads, and a folder of
  // its machine imported.
  for (final MapEntry(key: size, value: at) in sizes.entries) {
    testWidgets('"Add music" on a server at $size, silver', (tester) async {
      await shot(tester, 'add-music-server-$size-silver', at, Brightness.light, [
        ...library(),
        LibraryPatch.roots(roots: [root('a', active: true, family: true)]),
        signedIn,
      ], press: 'add-music');
    }, skip: lib == null);
  }

  final at = DateTime(2026, 12, 6, 15, 4).millisecondsSinceEpoch.toDouble();
  final people = LibraryPatch.people(
    PeopleView(
      open: true,
      list: [
        owner,
        Me(id: BigInt.two, name: 'Ana', email: 'ana@example.org', confirmed: true, role: Role.editor, enabled: true),
        Me(
          id: BigInt.from(3),
          name: 'Lu',
          email: 'lu@example.org',
          confirmed: false,
          role: Role.listener,
          enabled: true,
        ),
        Me(id: BigInt.from(4), name: 'Kid', confirmed: true, role: Role.listener, enabled: false),
      ],
      log: const [],
      smtp: const SmtpShown(
        host: 'smtp.example.org',
        port: 587,
        security: 'starttls',
        username: 'jo',
        from: 'music@example.org',
        password: true,
      ),
      settings: const InstanceSettings(signin: true, address: 'https://music.example.org', network: false, proxies: []),
      busy: false,
      notice: const wire.Text(key: 'smtp.saved', params: {}, texts: {}),
      trash: [
        TrashedSong(id: BigInt.from(8), path: 'Pop/Ana Torroja/Duende.mp3', by: 'Ana', at: at),
        TrashedSong(id: BigInt.from(9), path: 'Jazz/Bill Evans/Peace Piece.flac', by: 'Jo', at: at),
      ],
      backups: Backups(
        folder: '/srv/jackbird',
        snapshots: const ['2026-12-04', '2026-12-05'],
        scrub: JobState(
          running: false,
          done: BigInt.zero,
          total: BigInt.zero,
          at: at,
          problems: BigInt.zero,
          written: BigInt.zero,
        ),
        export_: JobState(
          running: false,
          done: BigInt.zero,
          total: BigInt.zero,
          problems: BigInt.zero,
          written: BigInt.zero,
        ),
      ),
      setupEmail: '',
      setupAsked: false,
    ),
  );
  void onServer(Heard model) {
    model.home = 'https://music.example.org';
    model.shared = [SharedShelf(shelf: BigInt.from(7), name: 'Ana')];
    model.reading = const MachineShown(
      cpuPercent: 23,
      cpuText: '23%',
      cpuCores: 8,
      cpuName: 'AMD Ryzen 7 5700G',
      cpuHot: false,
      gpus: [GpuShown(name: 'Radeon Vega 8', percent: 92, percentText: '92%', celsiusText: '71 °C', hot: true)],
      sensors: [
        SensorShown(label: 'CPU', celsiusText: '61 °C', hot: false),
        SensorShown(label: 'NVMe', celsiusText: '44 °C', hot: false),
        SensorShown(label: 'Board', celsiusText: '38 °C', hot: false),
      ],
    );
  }

  for (final MapEntry(key: size, value: at) in sizes.entries) {
    testWidgets("the server's dialog, Account, at $size, silver", (tester) async {
      await shot(
        tester,
        'server-account-$size-silver',
        at,
        Brightness.light,
        library(),
        setup: onServer,
        press: 'open-server',
        then: [signedIn],
      );
    }, skip: lib == null);
    testWidgets("the server's dialog, Server, at $size, silver", (tester) async {
      await shot(
        tester,
        'server-details-$size-silver',
        at,
        Brightness.light,
        library(),
        setup: onServer,
        press: 'open-server',
        then: [signedIn, serverParts],
        thenPress: ['server-section:server'],
      );
    }, skip: lib == null);
    testWidgets("the server's dialog, its people, at $size, silver", (tester) async {
      await shot(
        tester,
        'server-people-$size-silver',
        at,
        Brightness.light,
        library(),
        setup: onServer,
        press: 'open-server',
        then: [signedIn, serverParts, people],
        thenPress: ['server-section:server', 'server-tab:people'],
      );
    }, skip: lib == null);
  }
  // A folder of the server's machine, chosen from "Open" by its owner.
  for (final MapEntry(key: size, value: at) in sizes.entries) {
    testWidgets('a folder of the server\'s machine, at $size, silver', (tester) async {
      await shot(
        tester,
        'machine-folder-$size-silver',
        at,
        Brightness.light,
        library(),
        setup: (model) {
          onServer(model);
          model.machineFolders = {
            null: const MachineFolder(
              path: '/srv/media/music/collections/Vinyl rips',
              parent: '/srv/media/music/collections',
              folders: [
                ServerFolder(path: '/srv/media/music/collections/Vinyl rips/1970s', name: '1970s'),
                ServerFolder(path: '/srv/media/music/collections/Vinyl rips/1980s', name: '1980s'),
                ServerFolder(path: '/srv/media/music/collections/Vinyl rips/Jazz', name: 'Jazz'),
                ServerFolder(path: '/srv/media/music/collections/Vinyl rips/Singles', name: 'Singles'),
              ],
            ),
          };
        },
        press: 'open-sources',
        then: [signedIn],
        thenPress: ['open-server-folder'],
      );
    }, skip: lib == null);
  }
  // Sign-in, the trash and the backups (an owner's panels over the details).
  for (final (name, size, keys) in [
    ('server-signin-1280x800', const Size(1280, 800), ['server-section:server', 'server-tab:signin']),
    ('server-trash-1280x800', const Size(1280, 800), ['server-section:server', 'server-panel:trash']),
    ('server-backups-400x800', const Size(400, 800), ['server-section:server', 'server-panel:backups']),
  ]) {
    testWidgets("the server's dialog, $name, silver", (tester) async {
      await shot(
        tester,
        '$name-silver',
        size,
        Brightness.light,
        library(),
        setup: onServer,
        press: 'open-server',
        then: [signedIn, serverParts, people],
        thenPress: keys,
      );
    }, skip: lib == null);
  }

  // What the search finds: in its dialog on a computer, over the panes on a phone.
  const found = SearchView(
    query: 'so',
    artists: [
      SearchGroup(key: 'someone', kind: GroupKind.artist, title: 'Someone', sub: '', trackId: 'a/1.mp3', count: 2),
    ],
    albums: [
      SearchGroup(
        key: 'album a',
        kind: GroupKind.album,
        title: 'Album A',
        sub: 'Someone',
        trackId: 'a/1.mp3',
        count: 2,
      ),
    ],
    results: [
      SearchResult(
        id: 'a/1.mp3',
        title: 'First song',
        artist: 'Someone',
        album: 'Album A',
        duration: '3:25',
        codec: 'MP3',
      ),
      SearchResult(
        id: 'a/2.mp3',
        title: 'Second song',
        artist: 'Someone',
        album: 'Album A',
        duration: '3:25',
        codec: 'FLAC',
      ),
    ],
    total: 2,
    suggestions: [],
    canSave: false,
  );
  testWidgets('what the search finds, at 1280x800, silver', (tester) async {
    await shot(
      tester,
      'library-search-1280x800-silver',
      const Size(1280, 800),
      Brightness.light,
      library(found: found),
      press: 'search-key',
    );
  }, skip: lib == null);
  testWidgets('what the search finds, at 400x800, graphite', (tester) async {
    await shot(
      tester,
      'library-search-400x800-graphite',
      const Size(400, 800),
      Brightness.dark,
      library(found: found),
      press: 'search-key',
    );
  }, skip: lib == null);
}
