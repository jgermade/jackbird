// "Open" (lib/library/sources.dart) and "Add music" (lib/library/add_music.dart), P7 step 5, over a
// model fed with patches, as the bridge gives them: no engine runs; what they send, reopen and copy
// is heard. Their words are the catalogues', said by the built library: run with its path in
// JACKBIRD_RUST_LIB; skipped without.

import 'dart:async';
import 'dart:io';

import 'package:flutter/widgets.dart' show Size, TextDirection, TextScaler, TextStyle, ValueKey;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/deck/deck.dart' show DeckKey;
import 'package:jackbird/library/add_music.dart';
import 'package:jackbird/library/machine_folder.dart';
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/frb_generated.dart';

import 'library_fixtures.dart';

const closed = [
  ClosedRoot(label: 'Vinyl rips', saved: '/music/Vinyl rips'),
  ClosedRoot(label: "Ana's music", saved: 'jackbird-server:2|https://music.example.org'),
];

/// Someone in on the server, as `role`.
AccountView inAs(Role role) => AccountView(
  active: true,
  signin: true,
  me: Me(id: BigInt.two, name: 'Jo', email: 'jo@example.org', confirmed: true, role: role, enabled: true),
  smtp: true,
  address: 'https://music.example.org',
  needed: false,
  step: SignInStep.email,
  email: '',
  busy: false,
  loading: false,
  sessions: const [],
  passkeys: const [],
  keys: const [],
  newKey: '',
);

/// The server machine's folders: the person's home, its music (nothing in it), and up.
const home = MachineFolder(
  path: '/home/jo',
  parent: '/home',
  folders: [
    ServerFolder(path: '/home/jo/Music', name: 'Music'),
    ServerFolder(path: '/home/jo/Videos', name: 'Videos'),
  ],
);
const machine = {
  null: home,
  '/home/jo': home,
  '/home/jo/Music': MachineFolder(path: '/home/jo/Music', parent: '/home/jo', folders: []),
};

AddProgress going({required int done, String current = '', AddReport? report}) => AddProgress(
  done: done,
  total: 2,
  bytesDone: BigInt.from(done * 50),
  bytesTotal: BigInt.from(100),
  current: current,
  report: report,
);

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });

  /// The frame over the folder tab `a` (or as `tab` says), the tabs closed lately known.
  Future<Heard> draw(WidgetTester tester, {RootView? tab, void Function()? onOpen}) async {
    final model = Heard()
      ..apply([
        const LibraryPatch.recent(closed: closed),
        LibraryPatch.roots(roots: [tab ?? root('a', active: true)]),
        const LibraryPatch.shelf(ShelfPatch(root: 'a', rows: rows)),
      ]);
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: onOpen ?? () {}));
    await tester.pump();
    return model;
  }

  Future<void> press(WidgetTester tester, String key) async {
    await tester.tap(find.byKey(ValueKey(key)));
    await tester.pumpAndSettle();
  }

  bool enabled(WidgetTester tester, String key) => tester.widget<DeckKey>(find.byKey(ValueKey(key))).onPressed != null;

  testWidgets(
    '"Open": a tab closed lately opened again, this device\'s folder chosen, a server checked and connected to',
    (tester) async {
      var chosen = 0;
      final model = await draw(tester, onOpen: () => chosen++);
      await press(tester, 'open-sources');
      expect(find.byKey(const ValueKey('sources-dialog')), findsOneWidget);
      expect(find.text('CLOSED LATELY'), findsOneWidget);
      expect(find.text('Vinyl rips'), findsOneWidget);
      await press(tester, 'recent:/music/Vinyl rips');
      expect(model.reopened, [closed.first]);
      expect(find.byKey(const ValueKey('sources-dialog')), findsNothing, reason: 'closed once chosen');

      await press(tester, 'open-sources');
      await press(tester, 'open-folder');
      expect(chosen, 1);
      expect(find.byKey(const ValueKey('sources-dialog')), findsNothing);

      // The Server tab: an address and an email, the address read before it connects.
      await press(tester, 'open-sources');
      await press(tester, 'sources-tab:server');
      expect(find.byKey(const ValueKey('open-folder')), findsNothing);
      expect(enabled(tester, 'server-connect'), isFalse);
      await tester.enterText(find.byKey(const ValueKey('field:server-address')), 'not an address');
      await tester.enterText(find.byKey(const ValueKey('field:server-email')), 'me@example.org');
      await tester.pump();
      await press(tester, 'server-connect');
      expect(find.text('That is not an address.'), findsOneWidget);
      expect(model.home, isNull);
      await tester.enterText(find.byKey(const ValueKey('field:server-address')), 'music.example.org');
      await tester.pump();
      expect(find.byKey(const ValueKey('server-problem')), findsNothing, reason: 'said until the address changes');
      await press(tester, 'server-connect');
      expect(find.byKey(const ValueKey('sources-dialog')), findsNothing);
      expect(model.home, 'https://music.example.org');
      expect(model.signInEmail, 'me@example.org');
      expect(model.openWhenIn, isTrue);
      expect(find.byKey(const ValueKey('server-dialog')), findsOneWidget, reason: 'its sign-in next');
    },
    skip: lib == null,
  );

  testWidgets('"Add music": the songs picked copied into the folder in front, how far, then what became of them', (
    tester,
  ) async {
    final model = await draw(tester);
    final copying = StreamController<AddProgress>();
    final asked = <(String, List<String>)>[];
    model.adding = (root, paths) {
      asked.add((root, paths));
      return copying.stream;
    };
    await press(tester, 'add-music');
    expect(find.byKey(const ValueKey('add-music-dialog')), findsOneWidget);
    expect(
      find.text(
        'The songs you pick are copied into A, in their folders; a file of the same name already there is left as it is.',
      ),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey('add-folder')), findsOneWidget, reason: 'a folder too, on a computer');
    await press(tester, 'dialog-close');

    // Opened with the pickers' answers in place of the system's.
    unawaited(
      showAddMusic(
        tester.element(find.byKey(const ValueKey('add-music'))),
        model,
        model.active!,
        pickFiles: () async => ['/picked/one.mp3', '/picked/two.mp3'],
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('add-files')));
    await tester.pump();
    expect(asked.single.$1, 'a');
    expect(asked.single.$2, ['/picked/one.mp3', '/picked/two.mp3']);
    copying.add(going(done: 1, current: 'two.mp3'));
    // Heard, then drawn.
    await tester.pump();
    await tester.pump();
    expect(find.text('1 of 2 (50%)'), findsOneWidget);
    expect(find.text('two.mp3'), findsOneWidget);
    expect(find.byKey(const ValueKey('add-bar')), findsOneWidget);
    expect(enabled(tester, 'add-files'), isFalse, reason: 'one copy at a time');
    expect(find.byKey(const ValueKey('dialog-close')), findsNothing, reason: 'not closed while it copies');

    copying.add(
      going(
        done: 2,
        report: const AddReport(
          added: 1,
          existing: 0,
          leftOut: [AddLeftOut(name: 'two.mp3', why: 'Permission denied')],
        ),
      ),
    );
    await copying.close();
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('add-progress')), findsNothing);
    expect(find.text('1 added, 0 already there, 0 already there with other tags, 1 left out.'), findsOneWidget);
    expect(find.textContaining('Permission denied'), findsOneWidget);
    expect(enabled(tester, 'add-files'), isTrue);

    // A copy that could not start is said.
    model.adding = (root, paths) => Stream.error('The folder cannot be written.');
    await press(tester, 'add-files');
    expect(find.byKey(const ValueKey('add-failure')), findsOneWidget);
    expect(find.textContaining('The folder cannot be written.'), findsOneWidget);
    await press(tester, 'dialog-close');
    expect(find.byKey(const ValueKey('add-music-dialog')), findsNothing);
  }, skip: lib == null);

  testWidgets('"Add music" only where there is a folder to add to: not the family library, not for a listener', (
    tester,
  ) async {
    final model = await draw(tester, tab: root('a', active: true, family: true));
    expect(find.byKey(const ValueKey('add-music')), findsNothing);
    expect(addTarget(model), isNull);

    model.apply([
      LibraryPatch.roots(roots: [root('a', active: true)]),
    ]);
    await tester.pump();
    expect(find.byKey(const ValueKey('add-music')), findsOneWidget);
    expect(mayEdit(model), isTrue, reason: 'no one in: a folder of this device');

    // In on a server as a listener: nothing is added.
    final listener = Me(
      id: BigInt.two,
      name: 'Kid',
      email: 'kid@example.org',
      confirmed: true,
      role: Role.listener,
      enabled: true,
    );
    model.apply([
      LibraryPatch.account(
        AccountView(
          active: true,
          signin: true,
          me: listener,
          smtp: true,
          address: 'https://music.example.org',
          needed: false,
          step: SignInStep.email,
          email: '',
          busy: false,
          loading: false,
          sessions: const [],
          passkeys: const [],
          keys: const [],
          newKey: '',
        ),
      ),
    ]);
    await tester.pump();
    expect(find.byKey(const ValueKey('add-music')), findsNothing);
  }, skip: lib == null);

  testWidgets('"Open", for the owners of the server one is in: a folder of its machine gone into and opened there', (
    tester,
  ) async {
    final model = await draw(tester);
    model
      ..home = 'https://music.example.org'
      ..machineFolders = machine
      ..apply([LibraryPatch.account(inAs(Role.owner))]);
    await press(tester, 'open-sources');
    expect(find.text('Choose a folder of music.example.org…'), findsOneWidget);
    await press(tester, 'open-server-folder');
    expect(find.byKey(const ValueKey('machine-folder-dialog')), findsOneWidget);
    expect(find.text('/home/jo'), findsOneWidget);
    expect(find.text('Videos'), findsOneWidget);
    await press(tester, 'machine-folder:/home/jo/Music');
    expect(find.text('/home/jo/Music'), findsOneWidget);
    expect(find.text('No folders here.'), findsOneWidget);
    await press(tester, 'machine-folder-up');
    expect(find.text('/home/jo'), findsOneWidget);
    // Up from the home: no such folder here; said, and it stays where it was.
    await press(tester, 'machine-folder-up');
    expect(find.byKey(const ValueKey('machine-folder-problem')), findsOneWidget);
    expect(find.text('/home/jo'), findsOneWidget);
    await press(tester, 'machine-folder:/home/jo/Music');

    // Refused there: said in the dialog, which stays.
    model.openRefused = 'Permission denied';
    await press(tester, 'machine-folder-open');
    expect(find.text('Permission denied'), findsOneWidget);
    expect(find.byKey(const ValueKey('machine-folder-dialog')), findsOneWidget);
    model.openRefused = null;
    await press(tester, 'machine-folder-open');
    expect(model.openedFolders, ['/home/jo/Music']);
    expect(find.byKey(const ValueKey('machine-folder-dialog')), findsNothing);
    expect(find.byKey(const ValueKey('sources-dialog')), findsNothing, reason: 'closed once it is open');

    // Cancelled: nothing opened, "Open" still there.
    await press(tester, 'open-sources');
    await press(tester, 'open-server-folder');
    await press(tester, 'machine-folder-cancel');
    expect(find.byKey(const ValueKey('sources-dialog')), findsOneWidget);
    expect(model.openedFolders, hasLength(1));
    await press(tester, 'dialog-close');

    // Not for an editor.
    model.apply([LibraryPatch.account(inAs(Role.editor))]);
    await press(tester, 'open-sources');
    expect(find.byKey(const ValueKey('open-server-folder')), findsNothing);
  }, skip: lib == null);

  test("a path's end shown where it does not fit", () {
    const style = TextStyle(fontSize: 10);
    String tail(String text, double width) =>
        TailText.tail(text, style, width, TextDirection.ltr, TextScaler.noScaling);
    expect(tail('/home/jo', 200), '/home/jo');
    expect(tail('abcdefghij', 50), '…ghij');
    expect(tail('abcdefghij', 5), '…');
  });
}
