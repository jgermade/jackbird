// The server's dialog (lib/library/account.dart; P6 step 5) over a model fed with patches, as the
// bridge gives them: no engine runs, and what it sends is heard. Its words are the catalogues',
// said by the built library: run with its path in JACKBIRD_RUST_LIB; skipped without (the
// address's reading is checked either way).

import 'dart:io';

import 'package:flutter/widgets.dart' show EditableText, Size, Text, ValueKey;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/deck/deck.dart' show DeckKey;
import 'package:jackbird/engine/library.dart' show serverAddress;
import 'package:jackbird/library/account.dart' show describeAgent, whenText;
import 'package:jackbird/library/server_details.dart' show driveSize;
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/frb_generated.dart';

import 'library_fixtures.dart';

/// The model heard, its server's music opened nowhere but heard too.
class ServerHeard extends Heard {
  final opened = <(BigInt?, String)>[];

  @override
  Future<String?> openServerMusic({BigInt? shelf, required String label}) async {
    opened.add((shelf, label));
    return 'server-root';
  }

  @override
  Future<List<SharedShelf>> shelves() async => [SharedShelf(shelf: BigInt.from(7), name: 'Ana')];
}

AccountView account({
  bool needed = true,
  SignInStep step = SignInStep.email,
  Me? me,
  List<Profile>? profiles,
  List<SessionInfo> sessions = const [],
  List<KeyInfo> passkeys = const [],
  List<KeyInfo> keys = const [],
  String newKey = '',
}) => AccountView(
  active: true,
  signin: true,
  me: me,
  profiles: profiles,
  smtp: true,
  address: 'https://music.example.org',
  needed: needed,
  step: step,
  email: step == SignInStep.code ? 'me@example.org' : '',
  busy: false,
  loading: false,
  sessions: sessions,
  passkeys: passkeys,
  keys: keys,
  newKey: newKey,
  newEmail: '',
);

final owner = Me(
  id: BigInt.one,
  name: 'Jo',
  email: 'jo@example.org',
  confirmed: true,
  role: Role.owner,
  enabled: true,
);

ServerView parts({bool everyone = false, UpdateView? update}) => ServerView(
  sharing: SharingView(
    loaded: true,
    everyone: everyone,
    people: Uint64List(0),
    candidates: [ShareCandidate(id: BigInt.two, name: 'Ana')],
    busy: false,
  ),
  usage: UsageView(loaded: true, songs: BigInt.from(120), bytes: 1.5e9, quota: 1e10),
  update: update ?? const UpdateView(loaded: false, version: '', latest: '', newer: false, busy: false, done: ''),
);

/// The machine as the bridge writes it: busy, a GPU, two sensors.
final reading = MachineShown(
  cpuPercent: 93,
  cpuText: '93%',
  cpuCores: 8,
  cpuName: 'Ryzen',
  cpuHot: true,
  gpus: const [GpuShown(name: 'Radeon', percent: 12, percentText: '12%', celsiusText: '55 °C', hot: false)],
  sensors: const [
    SensorShown(label: 'CPU', celsiusText: '61 °C', hot: false),
    SensorShown(label: 'NVMe', celsiusText: '40 °C', hot: false),
  ],
);

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });

  test("an address as typed is asked as the app asks it: https, or http at home", () {
    expect(serverAddress('music.example.org/'), 'https://music.example.org');
    expect(serverAddress('192.168.1.20:4646'), 'http://192.168.1.20:4646');
    expect(serverAddress('localhost:4646'), 'http://localhost:4646');
    expect(serverAddress('http://music.example.org'), 'http://music.example.org');
    expect(serverAddress('not an address'), isNull);
    expect(serverAddress(''), isNull);
  });

  test("sizes, agents and moments as the page writes them", () {
    expect(driveSize(6.2e9, 'en'), '6.2 GB');
    expect(driveSize(2e12, 'en'), '2,000 GB');
    expect(driveSize(2e12, 'es'), '2000 GB');
    expect(driveSize(12345e9, 'es'), '12.345 GB');
    expect(driveSize(1.25e6, 'es'), '1,3 MB');
    expect(driveSize(512e3, 'en'), '512 KB');
    expect(
      describeAgent('Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120.0 Safari/537.36', 'on'),
      'Chrome on Linux',
    );
    expect(
      describeAgent('Mozilla/5.0 (iPhone; CPU iPhone OS 17_0) Version/17.0 Mobile Safari/604.1', 'en'),
      'Safari en iOS',
    );
    expect(describeAgent('jackbird/1.0', 'on'), 'jackbird/1.0');
    final at = DateTime(2026, 12, 6, 15, 4).millisecondsSinceEpoch / 1000;
    expect(whenText(at, 'en'), '12/6/2026, 3:04 PM');
    expect(whenText(at, 'es'), '6/12/2026, 15:04');
  });

  Future<ServerHeard> draw(WidgetTester tester) async {
    final model = ServerHeard();
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pump();
    return model;
  }

  Future<void> give(WidgetTester tester, ServerHeard model, List<LibraryPatch> patches) async {
    model.apply(patches);
    await tester.pumpAndSettle();
  }

  T last<T>(Heard model) => model.sent.whereType<T>().last;

  AccountAct lastAccount(Heard model) => last<LibraryIntent_Account>(model).act;

  testWidgets('a server connected to from the welcome: its code asked for the email given, then its music opened', (
    tester,
  ) async {
    final model = await draw(tester);
    await tester.tap(find.text('Server'));
    await tester.pump();
    await tester.enterText(find.byKey(const ValueKey('field:server-address')), '192.168.1.20:4646');
    await tester.pump();
    // An address and an email, both, before it connects.
    expect(tester.widget<DeckKey>(find.byKey(const ValueKey('server-connect'))).onPressed, isNull);
    await tester.enterText(find.byKey(const ValueKey('field:server-email')), ' me@example.org ');
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('server-connect')));
    await tester.pumpAndSettle();
    expect(model.home, 'http://192.168.1.20:4646');
    expect((lastAccount(model) as AccountAct_Start).home, 'http://192.168.1.20:4646');
    expect(find.byKey(const ValueKey('server-dialog')), findsOneWidget);

    // The server sends codes: one is asked for the email given, at once.
    await give(tester, model, [LibraryPatch.account(account())]);
    expect((lastAccount(model) as AccountAct_AskCode).email, 'me@example.org');

    await give(tester, model, [LibraryPatch.account(account(step: SignInStep.code))]);
    expect(
      find.descendant(
        of: find.byKey(const ValueKey('server-dialog')),
        matching: find.textContaining('me@example.org'),
      ),
      findsOneWidget,
    );
    await tester.enterText(find.byKey(const ValueKey('field:signin-code')), '123456');
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('signin-check')));
    await tester.pump();
    expect((lastAccount(model) as AccountAct_CheckCode).code, '123456');

    // Someone in: their music opens as a tab, the folders the server has open behind it, and the
    // dialog closes.
    model.folders = const [ServerFolder(path: '/srv/music', name: 'music')];
    await give(tester, model, [LibraryPatch.account(account(needed: false, me: owner))]);
    await tester.pumpAndSettle();
    expect(model.opened, [(null, 'My music')]);
    expect(model.shownFolders.map((folder) => folder.path), ['/srv/music']);
    expect(find.byKey(const ValueKey('server-dialog')), findsNothing);
  }, skip: lib == null);

  testWidgets('signing in by a code sent to an email typed in the dialog; given up when closed', (tester) async {
    final model = await draw(tester);
    await model.connect('192.168.1.20:4646');
    model.openServer();
    await give(tester, model, [LibraryPatch.account(account())]);
    expect(find.text('Sign in'), findsWidgets);
    // No email given in "Open": nothing asked until one is typed.
    expect(
      model.sent.whereType<LibraryIntent_Account>().map((sent) => sent.act),
      isNot(contains(isA<AccountAct_AskCode>())),
    );
    await tester.enterText(find.byKey(const ValueKey('field:signin-email')), ' me@example.org ');
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('signin-send')));
    await tester.pump();
    final asked = lastAccount(model) as AccountAct_AskCode;
    expect(asked.email, 'me@example.org');

    await give(tester, model, [LibraryPatch.account(account(step: SignInStep.code))]);
    await tester.tap(find.byKey(const ValueKey('signin-other')));
    await tester.pump();
    expect(lastAccount(model), isA<AccountAct_OtherAddress>());

    // Closed while no one is in: signing in is given up, and nothing opens.
    await tester.tap(find.byKey(const ValueKey('dialog-close')));
    await tester.pumpAndSettle();
    expect(lastAccount(model), isA<AccountAct_CancelSignIn>());
    expect(find.byKey(const ValueKey('server-dialog')), findsNothing);
    expect(model.opened, isEmpty);
  }, skip: lib == null);

  testWidgets("on a phone, the sign-in's field above the keyboard", (tester) async {
    final model = await draw(tester);
    tester.view.physicalSize = const Size(400, 800);
    await model.connect('192.168.1.20:4646');
    model.openServer();
    await give(tester, model, [LibraryPatch.account(account(step: SignInStep.code))]);
    final field = find.byKey(const ValueKey('field:signin-code'));
    await tester.tap(find.descendant(of: field, matching: find.byType(EditableText)));
    await tester.pumpAndSettle();
    tester.view.viewInsets = const FakeViewPadding(bottom: 400);
    addTearDown(tester.view.resetViewInsets);
    await tester.pumpAndSettle();
    expect(tester.getRect(field).bottom, lessThanOrEqualTo(400));
    expect(tester.getRect(field).top, greaterThanOrEqualTo(0));
  }, skip: lib == null);

  testWidgets("signing in asked for shows the dialog by itself; a profile is picked", (tester) async {
    final model = await draw(tester);
    model.home = 'https://music.example.org';
    final profile = Profile(id: BigInt.from(3), name: 'Kid', role: Role.listener);
    await give(tester, model, [
      LibraryPatch.account(account(profiles: [profile])),
    ]);
    expect(find.byKey(const ValueKey('server-dialog')), findsOneWidget);
    expect(find.text("Who's listening?"), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('profile:3')));
    await tester.pump();
    expect((lastAccount(model) as AccountAct_PickProfile).id, BigInt.from(3));
  }, skip: lib == null);

  testWidgets("someone in: their parts read, their music and what is shared with them opened, the account's sections", (
    tester,
  ) async {
    final model = await draw(tester);
    model.home = 'https://music.example.org';
    model.reading = reading;
    model.openServer();
    await give(tester, model, [LibraryPatch.account(account(needed: false, me: owner))]);
    // Their parts are asked for once someone is in.
    expect(model.sent.whereType<LibraryIntent_Server>().map((intent) => intent.act.runtimeType), [
      ServerAct_LoadSharing,
      ServerAct_LoadUsage,
    ]);
    expect(last<LibraryIntent_Mine>(model).act, isA<MineAct_Start>());
    expect(last<LibraryIntent_People>(model).act, isA<PeopleIntent_Show>());
    expect(
      model.sent.whereType<LibraryIntent_Account>().map((intent) => intent.act),
      contains(isA<AccountAct_LoadMine>()),
    );

    // Account: who, their name, their passkeys, their keys for other apps, the sessions open.
    final sessions = [
      SessionInfo(
        id: BigInt.from(9),
        agent: 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120.0 Safari/537.36',
        created: 1.7e9,
        seen: 1.7e9,
      ),
    ];
    final passkeys = [KeyInfo(id: BigInt.from(3), name: 'Laptop', created: 1.7e9)];
    final keys = [KeyInfo(id: BigInt.from(4), name: 'Symfonium', created: 1.7e9, used: 1.7e9)];
    await give(tester, model, [
      LibraryPatch.account(
        account(needed: false, me: owner, sessions: sessions, passkeys: passkeys, keys: keys, newKey: 'k-123'),
      ),
    ]);
    expect(find.text('Account'), findsWidgets);
    expect(
      tester.widget<Text>(find.byKey(const ValueKey('server-me'))).textSpan!.toPlainText(),
      'Jo, Owner · jo@example.org',
    );
    expect(find.text('Laptop'), findsOneWidget);
    expect(find.text('The key, shown only now: k-123'), findsOneWidget);
    await tester.enterText(find.byKey(const ValueKey('field:account-name')), 'Joanna');
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('account-save-name')));
    await tester.pump();
    expect((lastAccount(model) as AccountAct_RenameMe).name, 'Joanna');
    await tester.tap(find.byKey(const ValueKey('passkey-remove:3')));
    await tester.pump();
    expect((lastAccount(model) as AccountAct_RemovePasskey).id, BigInt.from(3));
    await tester.ensureVisible(find.byKey(const ValueKey('key-remove:4')));
    await tester.tap(find.byKey(const ValueKey('key-remove:4')));
    await tester.pump();
    expect((lastAccount(model) as AccountAct_RemoveKey).id, BigInt.from(4));
    await tester.enterText(find.byKey(const ValueKey('field:key-name')), 'Feishin');
    await tester.pump();
    await tester.ensureVisible(find.byKey(const ValueKey('key-add')));
    await tester.tap(find.byKey(const ValueKey('key-add')));
    await tester.pump();
    expect((lastAccount(model) as AccountAct_AddKey).name, 'Feishin');
    await tester.ensureVisible(find.byKey(const ValueKey('sessions-open')));
    await tester.tap(find.byKey(const ValueKey('sessions-open')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('sessions-dialog')), findsOneWidget);
    expect(find.textContaining('Chrome on Linux'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('session-end:9')));
    await tester.pump();
    expect((lastAccount(model) as AccountAct_EndSession).id, BigInt.from(9));
    await tester.tap(find.byKey(const ValueKey('dialog-close')).last);
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('sessions-dialog')), findsNothing);

    // Sharing: whom one's music is shared with, one's own version, what one played forgotten.
    await give(tester, model, [
      LibraryPatch.server(parts()),
      const LibraryPatch.mine(MineView(ownVersion: true, layersPath: '')),
      LibraryPatch.people(
        PeopleView(
          open: true,
          list: [owner, Me(id: BigInt.two, name: 'Ana', confirmed: true, role: Role.listener, enabled: true)],
          log: const [],
          busy: false,
          trash: const [],
          setupEmail: '',
          setupAsked: false,
        ),
      ),
    ]);
    await tester.tap(find.byKey(const ValueKey('server-section:sharing')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('share-everyone')));
    await tester.pump();
    expect((last<LibraryIntent_Server>(model).act as ServerAct_ShareWithEveryone).on_, isTrue);
    await tester.tap(find.byKey(const ValueKey('share-with:2')));
    await tester.pump();
    final shared = last<LibraryIntent_Server>(model).act as ServerAct_ShareWith;
    expect((shared.person, shared.on_), (BigInt.two, true));
    await tester.tap(find.byKey(const ValueKey('own-version:false')));
    await tester.pump();
    expect((last<LibraryIntent_Mine>(model).act as MineAct_ShowOwnVersion).on_, isFalse);
    await tester.tap(find.byKey(const ValueKey('clear-history')));
    await tester.pump();
    expect(last<LibraryIntent_Mine>(model).act, isA<MineAct_ClearHistory>());

    // Server: the space, the machine watched, the version and its update.
    final asked = model.sent.length;
    await tester.tap(find.byKey(const ValueKey('server-section:server')));
    await tester.pumpAndSettle();
    expect(model.sent.sublist(asked).whereType<LibraryIntent_Server>().map((intent) => intent.act.runtimeType), [
      ServerAct_LoadUsage,
      ServerAct_LoadUpdate,
    ]);
    expect(find.text('music.example.org'), findsOneWidget);
    expect(find.text('1.5 GB of 10 GB · 120 tracks'), findsOneWidget);
    expect(find.textContaining('93% · 8 cores · Ryzen'), findsOneWidget);
    expect(find.text('61 °C'), findsOneWidget);
    expect(find.text('Asking for its version…'), findsOneWidget);
    final readings = model.readings;
    await tester.pump(const Duration(seconds: 3));
    expect(model.readings, readings + 1, reason: 'asked again every 3 s while shown');
    await give(tester, model, [
      LibraryPatch.server(
        parts(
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
      ),
    ]);
    expect(find.text('It runs 1.4.0; 1.5.0 is out.'), findsOneWidget);
    await tester.ensureVisible(find.byKey(const ValueKey('server-update')));
    await tester.tap(find.byKey(const ValueKey('server-update')));
    await tester.pump();
    expect(last<LibraryIntent_Server>(model).act, isA<ServerAct_Update>());
    await give(tester, model, [
      LibraryPatch.server(
        parts(
          update: const UpdateView(
            loaded: true,
            version: '1.4.0',
            latest: '1.5.0',
            newer: true,
            can: UpdateWay.container,
            busy: false,
            done: '',
          ),
        ),
      ),
    ]);
    expect(find.byKey(const ValueKey('server-update')), findsNothing);
    expect(find.textContaining('It runs in a container'), findsOneWidget);

    // The people and sign-in, as tabs of their own (`people_test.dart`).
    expect(find.byKey(const ValueKey('server-tab:people')), findsOneWidget);
    expect(find.byKey(const ValueKey('server-panel:backups')), findsOneWidget);

    // Someone's music shared with one, then one's own: each opens as a tab, and the dialog closes.
    await tester.ensureVisible(find.byKey(const ValueKey('server-shelf:7')));
    await tester.tap(find.byKey(const ValueKey('server-shelf:7')));
    await tester.pumpAndSettle();
    expect(model.opened.single, (BigInt.from(7), "Ana's music"));
    expect(find.byKey(const ValueKey('server-dialog')), findsNothing);
    final watched = model.readings;
    await tester.pump(const Duration(seconds: 6));
    expect(model.readings, watched, reason: 'the machine no longer asked once closed');
    model.openServer();
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('server-my-music')));
    await tester.pumpAndSettle();
    expect(model.opened.last, (null, 'My music'));

    model.openServer();
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.byKey(const ValueKey('server-sign-out')));
    await tester.tap(find.byKey(const ValueKey('server-sign-out')));
    await tester.pump();
    expect(lastAccount(model), isA<AccountAct_SignOut>());
  }, skip: lib == null);

  testWidgets('a listener: no machine, no version, no people; the profile switched with sign-in off', (tester) async {
    final model = await draw(tester);
    model.home = 'https://music.example.org';
    model.reading = reading;
    model.openServer();
    final kid = Me(id: BigInt.from(5), name: 'Kid', confirmed: true, role: Role.listener, enabled: true);
    final open = AccountView(
      active: true,
      signin: false,
      me: kid,
      profiles: [
        Profile(id: BigInt.one, name: 'Jo', role: Role.owner),
        Profile(id: BigInt.from(5), name: 'Kid', role: Role.listener),
      ],
      smtp: false,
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
      newEmail: '',
    );
    await give(tester, model, [LibraryPatch.account(open), LibraryPatch.server(parts())]);
    expect(find.byKey(const ValueKey('sessions-open')), findsNothing, reason: 'no sessions with sign-in off');
    expect(find.text('Passkeys'), findsNothing);
    expect(find.text('Switch profile'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('server-section:server')));
    await tester.pumpAndSettle();
    expect(find.text('1.5 GB of 10 GB · 120 tracks'), findsOneWidget);
    expect(find.byKey(const ValueKey('machine-cpu')), findsNothing);
    expect(find.byKey(const ValueKey('server-version')), findsNothing);
    expect(find.byKey(const ValueKey('server-tab:people')), findsNothing);
    expect(find.byKey(const ValueKey('server-panel:log')), findsNothing);
    expect(model.readings, 0, reason: 'the machine is for owners');
    expect(
      model.sent.whereType<LibraryIntent_Server>().map((intent) => intent.act),
      isNot(contains(isA<ServerAct_LoadUpdate>())),
    );
  }, skip: lib == null);
}
