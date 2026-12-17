// The people panels (lib/library/people.dart; P7 step 6) in the server's details, over a model fed
// with patches, as the bridge gives them: no engine runs, and what they send is heard. Their words
// are the catalogues', said by the built library: run with its path in JACKBIRD_RUST_LIB; skipped
// without (the roles one may give are checked either way).

import 'dart:io';

import 'package:flutter/widgets.dart' show EditableText, Size, ValueKey;
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jackbird/deck/deck.dart' show DeckKey;
import 'package:jackbird/library/people.dart';
import 'package:jackbird/main.dart';
import 'package:jackbird/src/rust/api/library.dart';
import 'package:jackbird/src/rust/api/library_wire.dart';
import 'package:jackbird/src/rust/api/wire.dart' as wire;
import 'package:jackbird/src/rust/frb_generated.dart';

import 'account_test.dart' show ServerHeard, account, owner, parts;

final ana = Me(id: BigInt.two, name: 'Ana', confirmed: true, role: Role.listener, enabled: true, quota: 5e9);
final lu = Me(
  id: BigInt.from(3),
  name: 'Lu',
  email: 'lu@example.org',
  confirmed: false,
  role: Role.admin,
  enabled: true,
);

const smtp = SmtpShown(
  host: 'smtp.example.org',
  port: 587,
  security: 'starttls',
  username: 'jo',
  from: 'music@example.org',
  password: true,
);

JobState job({bool running = false, int done = 0, int total = 0, double? at, int problems = 0, int written = 0}) =>
    JobState(
      running: running,
      done: BigInt.from(done),
      total: BigInt.from(total),
      at: at,
      problems: BigInt.from(problems),
      written: BigInt.from(written),
    );

PeopleView peopleView({
  SmtpShown? smtp,
  bool network = false,
  List<Change> log = const [],
  List<TrashedSong> trash = const [],
  Backups? backups,
  bool setupAsked = false,
  wire.Text? error,
}) => PeopleView(
  open: true,
  list: [owner, ana, lu],
  log: log,
  smtp: smtp,
  settings: InstanceSettings(signin: true, address: 'https://music.example.org', network: network, proxies: const []),
  busy: false,
  error: error,
  trash: trash,
  backups: backups,
  setupEmail: setupAsked ? 'jo@example.org' : '',
  setupAsked: setupAsked,
);

void main() {
  final lib = Platform.environment['JACKBIRD_RUST_LIB'];
  setUpAll(() async {
    if (lib != null) await RustLib.init(externalLibrary: ExternalLibrary.open(lib));
  });

  test('the roles one may give: admins up to editor, owners any', () {
    expect(assignable(Role.owner), [Role.listener, Role.editor, Role.admin, Role.owner]);
    expect(assignable(Role.admin), [Role.listener, Role.editor]);
    expect(assignable(Role.editor), isEmpty);
    expect(canManage(Role.admin, Role.admin), isFalse);
    expect(canManage(Role.owner, Role.owner), isTrue);
    final admin = Me(id: BigInt.from(4), name: 'Al', confirmed: true, role: Role.admin, enabled: true);
    expect(panelsFor(owner), PeoplePanel.values);
    expect(panelsFor(admin), [PeoplePanel.log, PeoplePanel.trash]);
    expect(panelsFor(ana), isEmpty);
  });

  /// The server's details open, someone in as `me` (signed in when `signin`), their people given.
  Future<ServerHeard> draw(WidgetTester tester, {Me? me, bool signin = true, PeopleView? people}) async {
    final model = ServerHeard()..home = 'https://music.example.org';
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(JackbirdApp(model: model, onOpen: () {}));
    await tester.pump();
    model.openServer();
    final someone = account(needed: false, me: me ?? owner);
    model.apply([
      LibraryPatch.account(
        AccountView(
          active: someone.active,
          signin: signin,
          me: someone.me,
          smtp: someone.smtp,
          address: someone.address,
          needed: false,
          step: someone.step,
          email: '',
          busy: false,
          loading: false,
          sessions: const [],
          passkeys: const [],
          keys: const [],
          newKey: '',
          newEmail: '',
        ),
      ),
      LibraryPatch.server(parts()),
      LibraryPatch.people(people ?? peopleView(smtp: smtp)),
    ]);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('server-section:server')));
    await tester.pumpAndSettle();
    return model;
  }

  Future<void> press(WidgetTester tester, String key) async {
    await tester.ensureVisible(find.byKey(ValueKey(key)).last);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(ValueKey(key)).last);
    await tester.pumpAndSettle();
  }

  Future<void> type(WidgetTester tester, String field, String text) async {
    await tester.ensureVisible(find.byKey(ValueKey('field:$field')));
    await tester.enterText(find.byKey(ValueKey('field:$field')), text);
    await tester.pump();
  }

  PeopleIntent lastAct(ServerHeard model) => model.sent.whereType<LibraryIntent_People>().last.act;

  /// The last people's job ended, as the engine ends it.
  Future<void> ended(WidgetTester tester, ServerHeard model, {bool ok = true}) async {
    model.apply([
      LibraryPatch.jobDone(job: model.sent.whereType<LibraryIntent_People>().last.job!, ok: ok, stale: false),
    ]);
    await tester.pumpAndSettle();
  }

  bool enabled(WidgetTester tester, String key) => tester.widget<DeckKey>(find.byKey(ValueKey(key))).onPressed != null;

  String typed(WidgetTester tester, String field) => tester
      .widget<EditableText>(
        find.descendant(of: find.byKey(ValueKey('field:$field')), matching: find.byType(EditableText)),
      )
      .controller
      .text;

  testWidgets('People: who is there, someone changed in a form of their own, someone added, someone removed', (
    tester,
  ) async {
    final model = await draw(tester);
    expect(find.byKey(const ValueKey('server-tab:summary')), findsOneWidget);
    await press(tester, 'server-tab:people');
    expect(find.byKey(const ValueKey('people')), findsOneWidget);
    expect(find.textContaining('Sign-in is on: people are invited by email'), findsOneWidget);
    expect(find.text('Jo · you'), findsOneWidget);
    expect(find.text('Invited, not confirmed yet'), findsOneWidget);
    expect(find.text('jo@example.org'), findsOneWidget);

    // Ana: her role and her quota changed; only what changed is sent; the form closes once saved.
    await press(tester, 'person:2');
    expect(find.byKey(const ValueKey('person-form')), findsOneWidget);
    expect(typed(tester, 'person-quota'), '5');
    expect(find.byKey(const ValueKey('person-role:owner')), findsOneWidget, reason: 'an owner gives any role');
    await press(tester, 'person-role:editor');
    await type(tester, 'person-quota', 'many');
    expect(enabled(tester, 'person-save'), isFalse, reason: 'a quota that is not a number');
    await type(tester, 'person-quota', '2,5');
    await press(tester, 'person-save');
    final changed = lastAct(model) as PeopleIntent_UpdatePerson;
    expect((changed.id, changed.name, changed.email, changed.role), (BigInt.two, 'Ana', null, Role.editor));
    expect((changed.setQuota, changed.quota), (true, 2.5e9));
    expect(find.byKey(const ValueKey('person-form')), findsOneWidget, reason: 'open until it is saved');
    await ended(tester, model);
    expect(find.byKey(const ValueKey('person-form')), findsNothing);

    // Her quota taken away; a refusal keeps the form open, and says why there.
    await press(tester, 'person:2');
    await type(tester, 'person-quota', '');
    await press(tester, 'person-save');
    final unlimited = lastAct(model) as PeopleIntent_UpdatePerson;
    expect((unlimited.role, unlimited.setQuota, unlimited.quota), (null, true, null));
    model.apply([
      LibraryPatch.people(
        peopleView(
          smtp: smtp,
          error: const wire.Text(key: 'people.tabLog', params: {}, texts: {}),
        ),
      ),
    ]);
    await ended(tester, model, ok: false);
    expect(find.byKey(const ValueKey('person-form')), findsOneWidget);
    expect(find.byKey(const ValueKey('person-problem')), findsOneWidget);
    await press(tester, 'person-cancel');
    expect(find.byKey(const ValueKey('person-form')), findsNothing);
    model.apply([LibraryPatch.people(peopleView(smtp: smtp))]);
    await tester.pumpAndSettle();

    // Someone new: no quota yet; sent with the role chosen.
    await press(tester, 'person-new');
    expect(find.byKey(const ValueKey('field:person-quota')), findsNothing);
    expect(find.byKey(const ValueKey('person-remove')), findsNothing);
    expect(enabled(tester, 'person-save'), isFalse, reason: 'a name first');
    await type(tester, 'person-name', ' Mo ');
    await type(tester, 'person-email', 'mo@example.org');
    await press(tester, 'person-role:admin');
    await press(tester, 'person-save');
    final added = lastAct(model) as PeopleIntent_AddPerson;
    expect((added.name, added.email, added.role), ('Mo', 'mo@example.org', Role.admin));
    await ended(tester, model);

    // Lu removed from her form.
    await press(tester, 'person:3');
    await press(tester, 'person-remove');
    expect((lastAct(model) as PeopleIntent_RemovePerson).id, BigInt.from(3));
    await ended(tester, model);
    expect(find.byKey(const ValueKey('person-form')), findsNothing);
  }, skip: lib == null);

  testWidgets("an admin: the roles they may give; an admin's form only read; no backups", (tester) async {
    final admin = Me(id: BigInt.from(4), name: 'Al', confirmed: true, role: Role.admin, enabled: true);
    final model = await draw(tester, me: admin);
    expect(find.byKey(const ValueKey('server-panel:log')), findsOneWidget);
    expect(find.byKey(const ValueKey('server-panel:trash')), findsOneWidget);
    expect(find.byKey(const ValueKey('server-panel:backups')), findsNothing);
    await press(tester, 'server-tab:people');
    await press(tester, 'person:2');
    expect(find.byKey(const ValueKey('person-role:admin')), findsNothing);
    expect(find.byKey(const ValueKey('person-role:editor')), findsOneWidget);
    await press(tester, 'person-cancel');
    // Lu, an admin as well: shown, not changed.
    await press(tester, 'person:3');
    expect(find.byKey(const ValueKey('person-role:admin')), findsOneWidget, reason: 'their role, shown');
    expect(enabled(tester, 'person-save'), isFalse);
    expect(enabled(tester, 'person-remove'), isFalse);
    await press(tester, 'person-cancel');

    // Sign-in: email set up, the rest the owner's.
    await press(tester, 'server-tab:signin');
    expect(find.text('Only an owner can turn sign-in on or off, and set the address.'), findsOneWidget);
    expect(find.byKey(const ValueKey('field:instance-address')), findsNothing);
    expect(
      model.sent.whereType<LibraryIntent_People>().map((sent) => sent.act),
      isNot(contains(isA<PeopleIntent_SigninOff>())),
    );
  }, skip: lib == null);

  testWidgets('Sign-in: email set up and tested; the address and the home network; sign-in turned off', (tester) async {
    final model = await draw(tester);
    await press(tester, 'server-tab:signin');
    expect(find.byKey(const ValueKey('signin-panel')), findsOneWidget);
    expect(find.textContaining('Sign-in is on: people sign in with a code'), findsOneWidget);
    expect(typed(tester, 'smtp-host'), 'smtp.example.org');
    expect(typed(tester, 'smtp-password'), '');
    expect(find.text('Leave it empty to keep the one saved.'), findsOneWidget);
    expect(typed(tester, 'instance-address'), 'https://music.example.org');

    await press(tester, 'smtp-security:tls');
    await type(tester, 'smtp-port', '465');
    await type(tester, 'smtp-password', 'secret');
    await press(tester, 'smtp-save');
    final saved = lastAct(model) as PeopleIntent_SaveSmtp;
    expect(
      (saved.host, saved.port, saved.security, saved.username, saved.password, saved.from),
      ('smtp.example.org', 465, 'tls', 'jo', 'secret', 'music@example.org'),
    );
    expect(enabled(tester, 'smtp-test-send'), isFalse, reason: 'an address first');
    await type(tester, 'smtp-test', ' me@example.org ');
    await press(tester, 'smtp-test-send');
    expect((lastAct(model) as PeopleIntent_TestSmtp).to, 'me@example.org');

    await type(tester, 'instance-address', 'https://jackbird.example.org');
    await press(tester, 'instance-save');
    final address = lastAct(model) as PeopleIntent_SaveSettings;
    expect((address.address, address.network), ('https://jackbird.example.org', null));
    await press(tester, 'instance-network:true');
    final network = lastAct(model) as PeopleIntent_SaveSettings;
    expect((network.address, network.network), (null, true));

    expect(find.byKey(const ValueKey('setup-send')), findsNothing, reason: 'it is on');
    await press(tester, 'signin-off');
    expect(lastAct(model), isA<PeopleIntent_SigninOff>());
  }, skip: lib == null);

  testWidgets('Sign-in turned on by a code sent to one\'s own address; given up; first email', (tester) async {
    final model = await draw(tester, signin: false, people: peopleView());
    await press(tester, 'server-tab:signin');
    expect(find.textContaining('Sign-in is off'), findsWidgets);
    expect(find.byKey(const ValueKey('instance-network:true')), findsNothing, reason: 'with sign-in on only');
    expect(find.byKey(const ValueKey('setup-send')), findsNothing, reason: 'email first');
    expect(find.byKey(const ValueKey('smtp-test-send')), findsNothing);

    model.apply([LibraryPatch.people(peopleView(smtp: smtp))]);
    await tester.pumpAndSettle();
    await type(tester, 'setup-email', ' jo@example.org ');
    await press(tester, 'setup-send');
    expect((lastAct(model) as PeopleIntent_SendSetupCode).email, 'jo@example.org');

    model.apply([LibraryPatch.people(peopleView(smtp: smtp, setupAsked: true))]);
    await tester.pumpAndSettle();
    expect(find.text('A code was sent to jo@example.org.'), findsOneWidget);
    expect(find.byKey(const ValueKey('setup-send')), findsNothing);
    await type(tester, 'setup-code', '12345');
    expect(enabled(tester, 'setup-confirm'), isFalse, reason: 'six digits');
    await type(tester, 'setup-code', '123456');
    await press(tester, 'setup-confirm');
    expect((lastAct(model) as PeopleIntent_ConfirmSetupCode).code, '123456');
    await press(tester, 'setup-cancel');
    expect(lastAct(model), isA<PeopleIntent_CancelSetup>());
  }, skip: lib == null);

  testWidgets('the panels: the log, the trash (a song put back, all emptied), the backups (a snapshot, a check)', (
    tester,
  ) async {
    final at = DateTime(2026, 12, 6, 15, 4).millisecondsSinceEpoch.toDouble();
    final model = await draw(
      tester,
      people: peopleView(
        smtp: smtp,
        log: [const Change(at: 1.7e9, person: 'Ana', action: 'save', root: 'Music', path: 'Pop/one.mp3')],
        trash: [TrashedSong(id: BigInt.from(8), path: 'Pop/two.mp3', by: 'Lu', at: at)],
        backups: Backups(
          folder: '/srv/jackbird',
          snapshots: const ['2026-12-04', '2026-12-05'],
          scrub: job(at: at, problems: 2),
          export_: job(),
        ),
      ),
    );

    await press(tester, 'server-panel:log');
    expect(lastAct(model), isA<PeopleIntent_LoadLog>());
    expect(find.byKey(const ValueKey('panel:log')), findsOneWidget);
    expect(find.text('Changes'), findsWidgets);
    expect(find.textContaining('Ana edited the tags of'), findsOneWidget);
    expect(find.textContaining('Pop/one.mp3'), findsOneWidget);
    await press(tester, 'dialog-close');
    expect(find.byKey(const ValueKey('panel:log')), findsNothing);

    await press(tester, 'server-panel:trash');
    expect(lastAct(model), isA<PeopleIntent_LoadTrash>());
    expect(find.text('Pop/two.mp3'), findsOneWidget);
    expect(find.textContaining('· Lu'), findsOneWidget);
    await press(tester, 'trash-restore:8');
    expect((lastAct(model) as PeopleIntent_RestoreSong).id, BigInt.from(8));
    await press(tester, 'trash-empty');
    expect(lastAct(model), isA<PeopleIntent_EmptyTrash>());
    await press(tester, 'dialog-close');

    await press(tester, 'server-panel:backups');
    expect(lastAct(model), isA<PeopleIntent_LoadBackups>());
    expect(find.textContaining('/srv/jackbird'), findsOneWidget);
    expect(find.text('2026-12-05 · 2026-12-04'), findsOneWidget, reason: 'the latest first');
    expect(find.textContaining('2 files had changed on 12/6/2026, 3:04 PM'), findsOneWidget);
    await press(tester, 'backups-snapshot');
    expect(lastAct(model), isA<PeopleIntent_TakeSnapshot>());
    await press(tester, 'backups-scrub-now');
    expect(lastAct(model), isA<PeopleIntent_StartScrub>());

    // The library exported to a folder of the server's machine, chosen in its dialog.
    expect(find.textContaining('Writes the whole library to a folder of this machine'), findsOneWidget);
    model.machineFolders = {
      null: const MachineFolder(path: '/srv/export', parent: '/srv', folders: []),
    };
    await press(tester, 'backups-export');
    expect(find.byKey(const ValueKey('machine-folder-dialog')), findsOneWidget);
    await press(tester, 'machine-folder-open');
    expect((lastAct(model) as PeopleIntent_ExportLibrary).path, '/srv/export');
    expect(find.byKey(const ValueKey('machine-folder-dialog')), findsOneWidget, reason: 'until the job ends');
    await ended(tester, model);
    expect(find.byKey(const ValueKey('machine-folder-dialog')), findsNothing);

    // A check going: how far, and not started again.
    model.apply([
      LibraryPatch.people(
        peopleView(
          smtp: smtp,
          backups: Backups(
            folder: '/srv/jackbird',
            snapshots: const [],
            scrub: job(running: true, done: 3, total: 9),
            export_: job(),
          ),
        ),
      ),
    ]);
    await tester.pumpAndSettle();
    expect(find.text('Checking 3 of 9…'), findsOneWidget);
    expect(find.text('None yet: one is taken every night.'), findsOneWidget);
    expect(enabled(tester, 'backups-scrub-now'), isFalse);

    // An export going, then done.
    model.apply([
      LibraryPatch.people(
        peopleView(
          smtp: smtp,
          backups: Backups(
            folder: '/srv/jackbird',
            snapshots: const [],
            scrub: job(),
            export_: job(running: true, done: 40, total: 120),
          ),
        ),
      ),
    ]);
    await tester.pumpAndSettle();
    expect(find.text('Exporting 40 of 120…'), findsOneWidget);
    expect(enabled(tester, 'backups-export'), isFalse);
    expect(exportText(job(at: at, written: 118, problems: 2)), '118 songs exported, 2 failed.');
    expect(exportText(job()), '');
  }, skip: lib == null);
}
