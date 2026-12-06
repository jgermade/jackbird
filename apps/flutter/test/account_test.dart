// The server's dialog (lib/library/account.dart; P6 step 5) over a model fed with patches, as the
// bridge gives them: no engine runs, and what it sends is heard. Its words are the catalogues',
// said by the built library: run with its path in JACKBIRD_RUST_LIB; skipped without (the
// address's reading is checked either way).

import 'dart:io';

import 'package:flutter/widgets.dart' show Size, ValueKey;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/deck/deck.dart' show DeckKey;
import 'package:jackbird/engine/library.dart' show serverAddress;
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

AccountView account({bool needed = true, SignInStep step = SignInStep.email, Me? me, List<Profile>? profiles}) =>
    AccountView(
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
      sessions: const [],
      passkeys: const [],
      keys: const [],
      newKey: '',
    );

final owner = Me(
  id: BigInt.one,
  name: 'Jo',
  email: 'jo@example.org',
  confirmed: true,
  role: Role.owner,
  enabled: true,
);

ServerView parts({bool everyone = false}) => ServerView(
  sharing: SharingView(
    loaded: true,
    everyone: everyone,
    people: Uint64List(0),
    candidates: [ShareCandidate(id: BigInt.two, name: 'Ana')],
    busy: false,
  ),
  usage: UsageView(loaded: true, songs: BigInt.from(120), bytes: 1.5e9, quota: 1e10),
  update: const UpdateView(loaded: false, version: '', latest: '', newer: false, busy: false, done: ''),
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

    // Someone in: their music opens as a tab, and the dialog closes.
    await give(tester, model, [LibraryPatch.account(account(needed: false, me: owner))]);
    await tester.pumpAndSettle();
    expect(model.opened, [(null, 'My music')]);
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

  testWidgets("someone in: their parts read, their music and what is shared with them opened, sharing, people", (
    tester,
  ) async {
    final model = await draw(tester);
    model.home = 'https://music.example.org';
    model.openServer();
    await give(tester, model, [LibraryPatch.account(account(needed: false, me: owner))]);
    // Their parts are asked for once someone is in.
    expect(model.sent.whereType<LibraryIntent_Server>().map((intent) => intent.act.runtimeType), [
      ServerAct_LoadSharing,
      ServerAct_LoadUsage,
    ]);
    expect(last<LibraryIntent_Mine>(model).act, isA<MineAct_Start>());
    expect(last<LibraryIntent_People>(model).act, isA<PeopleIntent_Show>());
    expect(find.byKey(const ValueKey('server-me')), findsOneWidget);
    expect(find.text('Jo, Owner'), findsOneWidget);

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
    expect(find.text('1.5 GB of 10 GB'), findsOneWidget);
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

    // Someone added; someone else removed (not oneself).
    expect(find.byKey(const ValueKey('person-remove:1')), findsNothing);
    await tester.tap(find.byKey(const ValueKey('person-remove:2')));
    await tester.pump();
    expect((last<LibraryIntent_People>(model).act as PeopleIntent_RemovePerson).id, BigInt.two);
    await tester.enterText(find.byKey(const ValueKey('field:person-name')), 'Lu');
    await tester.enterText(find.byKey(const ValueKey('field:person-email')), 'lu@example.org');
    await tester.ensureVisible(find.byKey(const ValueKey('person-role:editor')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('person-role:editor')));
    await tester.pump();
    await tester.ensureVisible(find.byKey(const ValueKey('person-add')));
    await tester.tap(find.byKey(const ValueKey('person-add')));
    await tester.pump();
    final added = last<LibraryIntent_People>(model).act as PeopleIntent_AddPerson;
    expect((added.name, added.email, added.role), ('Lu', 'lu@example.org', Role.editor));

    // Someone's music shared with one, then one's own: each opens as a tab, and the dialog closes.
    await tester.ensureVisible(find.byKey(const ValueKey('server-shelf:7')));
    await tester.tap(find.byKey(const ValueKey('server-shelf:7')));
    await tester.pumpAndSettle();
    expect(model.opened.single, (BigInt.from(7), "Ana's music"));
    expect(find.byKey(const ValueKey('server-dialog')), findsNothing);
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
}
