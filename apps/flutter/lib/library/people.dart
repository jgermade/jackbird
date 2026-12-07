// The people panels (P7 step 6), for owners and admins, as the page draws them
// (`src/views/people-panels.html`) in the server's details: People (the list; someone added, or
// changed in a form of their own: name, email, the role one may give, quota; removed), Sign-in
// (email, set up and tested; for owners the instance's address, the home network, sign-in turned
// on by a code sent to one's own address, or off), and the panels opened from the details' head:
// the log of changes, the trash (songs put back, emptied) and the backups (a snapshot, the files
// checked, the library exported to a folder of the server's machine, `machine_folder.dart`).
// Everything shown is the engine's (`PeopleView`); the service decides.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide TextField;
import 'account.dart' show roleName, whenText;
import 'form.dart';
import 'frame.dart' show language, say, words;
import 'machine_folder.dart';

/// The roles in order, each including the ones before it (`helpers/roles.ts`).
const roles = [Role.listener, Role.editor, Role.admin, Role.owner];

/// Whether `actor` may add, change or remove someone with `role`: admins up to editor, owners
/// anyone.
bool canManage(Role? actor, Role role) =>
    actor == Role.owner || (actor == Role.admin && roles.indexOf(role) <= roles.indexOf(Role.editor));

/// The roles `actor` may give.
List<Role> assignable(Role? actor) => [
  for (final role in roles)
    if (canManage(actor, role)) role,
];

/// The panels over the server's details, opened from keys of glyphs alone in its head.
enum PeoplePanel { log, trash, backups }

/// A panel's name.
String panelLabel(PeoplePanel panel) => words(switch (panel) {
  PeoplePanel.log => 'people.tabLog',
  PeoplePanel.trash => 'people.tabTrash',
  PeoplePanel.backups => 'people.tabBackups',
});

/// The page's glyphs for the panels (`server-details.html`).
abstract final class PeopleGlyphs {
  static const log =
      '<path d="M2.75 8a5.25 5.25 0 1 0 1.5-3.7M2.5 2.75v2.5H5M8 5.25V8l2 1.5" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>';
  static const trash =
      '<path d="M2.75 4.25h10.5M6 4.25V2.75h4v1.5M4.25 4.25l.6 9h6.3l.6-9M6.75 6.75v4M9.25 6.75v4" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>';
  static const backups =
      '<path d="M2 3h12v3H2zM3 6v7h10V6M6.5 8.5h3" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>';

  static String of(PeoplePanel panel) => switch (panel) {
    PeoplePanel.log => log,
    PeoplePanel.trash => trash,
    PeoplePanel.backups => backups,
  };
}

/// The panels `me` may open: the log for admins; the trash too; the backups for owners.
List<PeoplePanel> panelsFor(Me me) => [
  if (me.role == Role.admin || me.role == Role.owner) ...[PeoplePanel.log, PeoplePanel.trash],
  if (me.role == Role.owner) PeoplePanel.backups,
];

/// What failed and what was done, as the page says them over the panels.
List<Widget> said(BuildContext context, PeopleView people) => [
  if (people.error case final error?) failure(context, say(error), id: 'people-problem'),
  if (people.notice case final done?) noticeBox(context, say(done), id: 'people-notice'),
];

/// A failure, as the page's `.failure`: a bad tint, a bar at its left.
Widget failure(BuildContext context, String text, {String? id}) {
  final tone = context.tone;
  return Container(
    key: id == null ? null : ValueKey(id),
    padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2), horizontal: context.rem(DeckRem.space3)),
    decoration: BoxDecoration(
      color: tone.badSoft,
      borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
      border: Border(left: BorderSide(color: tone.badLed, width: 3)),
    ),
    child: Text(text, style: DeckText.sans(context, color: tone.bad)),
  );
}

/// What was done, as the page's `.notice`: sunken, the accent's bar at its left.
Widget noticeBox(BuildContext context, String text, {String? id}) {
  final tone = context.tone;
  return Container(
    key: id == null ? null : ValueKey(id),
    padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2), horizontal: context.rem(DeckRem.space3)),
    decoration: BoxDecoration(
      color: tone.sunken,
      borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
      border: Border(left: BorderSide(color: tone.accent, width: 3)),
    ),
    child: Text(text, style: DeckText.sans(context)),
  );
}

/// A framed list, as the page's `.list` and `.log`: its rows ruled between.
Widget framedList(BuildContext context, List<Widget> rows, {Key? key}) {
  final tone = context.tone;
  return DecoratedBox(
    key: key,
    decoration: BoxDecoration(
      border: Border.all(color: tone.border),
      borderRadius: BorderRadius.circular(context.rem(DeckRem.radiusKey)),
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (at, row) in rows.indexed)
          at == 0
              ? row
              : DecoratedBox(
                  decoration: BoxDecoration(
                    border: Border(top: BorderSide(color: tone.border)),
                  ),
                  child: row,
                ),
      ],
    ),
  );
}

/// People: who is there, each opened in a form to change them; someone added.
class PeopleList extends StatelessWidget {
  const PeopleList({super.key, required this.model, required this.me, required this.people});
  final LibraryModel model;
  final Me me;
  final PeopleView people;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final signin = model.account?.signin ?? false;
    String status(Me person) => !person.enabled
        ? words('people.disabled')
        : person.email != null && !person.confirmed
        ? words('people.unconfirmed')
        : person.email ?? '';
    return Column(
      key: const ValueKey('people'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: context.rem(DeckRem.space3),
      children: [
        ...said(context, people),
        note(context, signin ? words('people.emailHint') : words('people.profilesHint')),
        framedList(context, [
          for (final person in people.list)
            Semantics(
              button: true,
              child: GestureDetector(
                key: ValueKey('person:${person.id}'),
                behavior: HitTestBehavior.opaque,
                onTap: () => showPersonForm(context, model, me, person),
                child: Padding(
                  padding: EdgeInsets.symmetric(
                    vertical: context.rem(DeckRem.space2),
                    horizontal: context.rem(DeckRem.space3),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Row(
                        children: [
                          Expanded(
                            child: Text.rich(
                              TextSpan(
                                text: person.name,
                                children: [
                                  if (person.id == me.id)
                                    TextSpan(
                                      text: ' · ${words('people.you')}',
                                      style: TextStyle(fontWeight: DeckType.weightRegular, color: tone.fgSubtle),
                                    ),
                                ],
                              ),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: DeckText.sans(context, weight: DeckType.weightBold),
                            ),
                          ),
                          Text(roleName(person.role), style: DeckText.sans(context, color: tone.fgSubtle)),
                        ],
                      ),
                      if (status(person) case final line when line.isNotEmpty)
                        Text(
                          line,
                          style: DeckText.sans(
                            context,
                            size: DeckRem.textXs,
                            color: person.enabled ? tone.fgMuted : tone.bad,
                          ),
                        ),
                    ],
                  ),
                ),
              ),
            ),
        ]),
        Align(
          alignment: Alignment.centerLeft,
          child: wordKey(
            context,
            'person-new',
            words('people.addTitle'),
            onPressed: () => showPersonForm(context, model, me, null),
          ),
        ),
      ],
    );
  }
}

/// Someone added (`person` none) or changed, in a form over the details.
Future<void> showPersonForm(BuildContext context, LibraryModel model, Me me, Me? person) {
  final deck = Deck.of(context);
  return showDialog<void>(
    context: context,
    barrierDismissible: false,
    builder: (context) => Dialog(
      backgroundColor: Colors.transparent,
      insetPadding: EdgeInsets.all(deck.root),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: deck.root * 30, maxHeight: MediaQuery.sizeOf(context).height * .9),
        child: Deck(
          tone: deck.tone,
          root: deck.root,
          rows: deck.rows,
          child: ListenableBuilder(
            listenable: model,
            builder: (context, _) => PersonForm(model: model, me: me, person: person),
          ),
        ),
      ),
    ),
  );
}

class PersonForm extends StatefulWidget {
  const PersonForm({super.key, required this.model, required this.me, this.person});
  final LibraryModel model;
  final Me me;

  /// Who is changed; none, someone new.
  final Me? person;

  @override
  State<PersonForm> createState() => _PersonFormState();
}

class _PersonFormState extends State<PersonForm> {
  static const gb = 1e9;
  late String name = widget.person?.name ?? '';
  late String email = widget.person?.email ?? '';
  late Role role = widget.person?.role ?? Role.listener;

  /// The quota in GB as typed (empty: none).
  late String quotaGb = switch (widget.person?.quota) {
    final bytes? when bytes > 0 => _gbText(bytes / gb),
    _ => '',
  };

  static String _gbText(double value) {
    final rounded = (value * 100).round() / 100;
    return rounded == rounded.roundToDouble() ? rounded.toStringAsFixed(0) : '$rounded';
  }

  bool get adding => widget.person == null;

  /// Whether the form may be saved: anyone new; someone one may manage.
  bool get editable => adding || canManage(widget.me.role, widget.person!.role);

  /// The quota typed, in bytes: none for none; `double.nan` for one that is not a number.
  double? get quotaBytes {
    final typed = quotaGb.trim().replaceAll(',', '.');
    if (typed.isEmpty) return null;
    final value = double.tryParse(typed);
    return value != null && value.isFinite && value > 0 ? (value * gb).roundToDouble() : double.nan;
  }

  List<Role> get choices {
    final mine = assignable(widget.me.role);
    final current = widget.person?.role;
    return current != null && !mine.contains(current) ? [current, ...mine] : mine;
  }

  Future<void> save() async {
    final model = widget.model;
    final JobEnd done;
    if (adding) {
      done = await model.peopleAct(
        engine.PeopleIntent.addPerson(name: name.trim(), email: email.trim(), role: role, lang: language()),
      );
    } else {
      final person = widget.person!;
      final quota = quotaBytes;
      done = await model.peopleAct(
        engine.PeopleIntent.updatePerson(
          id: person.id,
          name: name.trim(),
          email: email.trim() != (person.email ?? '') ? email.trim() : null,
          role: role != person.role ? role : null,
          setQuota: quota != person.quota,
          quota: quota,
          lang: language(),
        ),
      );
    }
    if (done.ok && mounted) Navigator.of(context).pop();
  }

  Future<void> remove() async {
    final done = await widget.model.peopleAct(engine.PeopleIntent.removePerson(id: widget.person!.id));
    if (done.ok && mounted) Navigator.of(context).pop();
  }

  @override
  Widget build(BuildContext context) {
    final people = widget.model.people;
    final busy = people?.busy ?? false;
    final quota = quotaBytes;
    void close() => Navigator.of(context).pop();
    return DialogFrame(
      key: const ValueKey('person-form'),
      title: adding ? words('people.addTitle') : widget.person!.name,
      onClose: close,
      closeLabel: words('signin.cancel'),
      keys: [
        wordKey(
          context,
          'person-save',
          adding ? words('people.add') : words('people.save'),
          variant: KeyVariant.primary,
          onPressed: busy || !editable || name.trim().isEmpty || (quota?.isNaN ?? false) ? null : save,
        ),
        if (!adding)
          wordKey(
            context,
            'person-remove',
            words('people.remove'),
            danger: true,
            onPressed: busy || !editable ? null : remove,
          ),
        wordKey(context, 'person-cancel', words('signin.cancel'), variant: KeyVariant.ghost, onPressed: close),
      ],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: context.rem(DeckRem.space3),
        children: [
          // The list's own is under the veil while this is open.
          if (people?.error case final error?) failure(context, say(error), id: 'person-problem'),
          DeckField(
            id: 'person-name',
            label: words('people.name'),
            value: name,
            onChanged: (typed) => setState(() => name = typed),
          ),
          DeckField(
            id: 'person-email',
            label: words('people.email'),
            value: email,
            onChanged: (typed) => setState(() => email = typed),
          ),
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: context.rem(DeckRem.space1),
            children: [
              DeckText.legend(context, words('people.role')),
              DeckChoice<Role>(
                id: 'person-role',
                options: [for (final one in choices) (one, roleName(one))],
                value: role,
                onChanged: editable ? (chosen) => setState(() => role = chosen) : (_) {},
              ),
            ],
          ),
          if (!adding)
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                DeckField(
                  id: 'person-quota',
                  label: words('people.quota'),
                  value: quotaGb,
                  numeric: true,
                  placeholder: words('people.noQuota'),
                  onChanged: (typed) => setState(() => quotaGb = typed),
                ),
                note(context, words('people.quotaHint')),
              ],
            ),
        ],
      ),
    );
  }
}

/// Sign-in: email (SMTP) set up and tested; for owners, the instance's address, the home network,
/// and sign-in turned on (by a code to one's own address) or off.
class SigninPanel extends StatefulWidget {
  const SigninPanel({super.key, required this.model, required this.me, required this.people});
  final LibraryModel model;
  final Me me;
  final PeopleView people;

  @override
  State<SigninPanel> createState() => _SigninPanelState();
}

class _SigninPanelState extends State<SigninPanel> {
  String host = '';
  String port = '587';
  String security = 'starttls';
  String username = '';
  String password = '';
  String from = '';
  String testTo = '';
  String address = '';
  String ownEmail = '';
  String setupCode = '';

  /// What was read last, so a new reading fills the form and typing is not undone.
  SmtpShown? smtpRead;
  InstanceSettings? settingsRead;

  LibraryModel get model => widget.model;

  void follow(PeopleView people) {
    if (people.smtp case final smtp? when smtp != smtpRead) {
      smtpRead = smtp;
      host = smtp.host;
      port = '${smtp.port}';
      security = smtp.security;
      username = smtp.username;
      from = smtp.from;
    }
    if (people.settings case final settings? when settings != settingsRead) {
      settingsRead = settings;
      address = settings.address;
    }
  }

  @override
  Widget build(BuildContext context) {
    final people = widget.people;
    follow(people);
    final busy = people.busy;
    final owner = widget.me.role == Role.owner;
    final signin = model.account?.signin ?? false;
    final smtp = people.smtp;
    Widget field(String id, String label, String value, ValueChanged<String> changed, {bool hidden = false}) =>
        DeckField(
          id: id,
          label: label,
          value: value,
          hidden: hidden,
          onChanged: (typed) => setState(() => changed(typed)),
        );
    Widget keyAt(Widget key) => Align(alignment: Alignment.centerLeft, child: key);
    final gap = SizedBox(height: context.rem(DeckRem.space1));
    return Column(
      key: const ValueKey('signin-panel'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: context.rem(DeckRem.space3),
      children: [
        ...said(context, people),
        Text(signin ? words('signin.on') : words('signin.off'), style: DeckText.sans(context)),
        DeckText.legend(context, words('smtp.title')),
        LayoutBuilder(
          builder: (context, room) {
            // Two columns where there is room, as the page's grid (12rem at least each).
            final wide = room.maxWidth >= context.rem(25);
            final width = wide ? (room.maxWidth - context.rem(DeckRem.space3)) / 2 : room.maxWidth;
            Widget cell(Widget child) => SizedBox(width: width, child: child);
            return Wrap(
              spacing: context.rem(DeckRem.space3),
              runSpacing: context.rem(DeckRem.space3),
              children: [
                cell(field('smtp-host', words('smtp.host'), host, (typed) => host = typed)),
                cell(
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      DeckText.legend(context, words('smtp.security')),
                      gap,
                      DeckChoice<String>(
                        id: 'smtp-security',
                        options: const [('starttls', 'STARTTLS'), ('tls', 'TLS'), ('none', '—')],
                        value: security,
                        onChanged: (chosen) => setState(() => security = chosen),
                      ),
                    ],
                  ),
                ),
                cell(
                  DeckField(
                    id: 'smtp-port',
                    label: words('smtp.port'),
                    value: port,
                    numeric: true,
                    onChanged: (typed) => setState(() => port = typed),
                  ),
                ),
                cell(field('smtp-username', words('smtp.username'), username, (typed) => username = typed)),
                cell(
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      field(
                        'smtp-password',
                        words('smtp.password'),
                        password,
                        (typed) => password = typed,
                        hidden: true,
                      ),
                      if (smtp?.password ?? false) note(context, words('smtp.passwordKept')),
                    ],
                  ),
                ),
                cell(
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      field('smtp-from', words('smtp.from'), from, (typed) => from = typed),
                      note(context, words('smtp.fromHint')),
                    ],
                  ),
                ),
              ],
            );
          },
        ),
        keyAt(
          wordKey(
            context,
            'smtp-save',
            words('smtp.save'),
            onPressed: busy || host.trim().isEmpty
                ? null
                : () => model.peopleAct(
                    engine.PeopleIntent.saveSmtp(
                      host: host,
                      port: int.tryParse(port.trim()) ?? 0,
                      security: security,
                      username: username,
                      password: password,
                      from: from,
                    ),
                  ),
          ),
        ),
        if (smtp != null)
          Row(
            crossAxisAlignment: CrossAxisAlignment.end,
            children: [
              Expanded(child: field('smtp-test', words('smtp.testTo'), testTo, (typed) => testTo = typed)),
              SizedBox(width: context.rem(DeckRem.space2)),
              wordKey(
                context,
                'smtp-test-send',
                words('smtp.test'),
                variant: KeyVariant.ghost,
                onPressed: busy || !testTo.contains('@')
                    ? null
                    : () => model.peopleAct(engine.PeopleIntent.testSmtp(to: testTo.trim())),
              ),
            ],
          ),
        if (!owner)
          note(context, words('signin.ownerOnly'))
        else ...[
          const Divider(height: 1),
          DeckText.legend(context, words('signin.address')),
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              DeckField(
                id: 'instance-address',
                label: '',
                value: address,
                placeholder: 'https://music.example.com',
                onChanged: (typed) => setState(() => address = typed),
              ),
              note(context, words('signin.addressHint')),
            ],
          ),
          if (signin) ...[
            DeckText.legend(context, words('signin.network')),
            DeckChoice<bool>(
              id: 'instance-network',
              options: [(false, words('signin.networkOff')), (true, words('signin.networkOn'))],
              value: people.settings?.network ?? false,
              onChanged: (on) => model.peopleAct(engine.PeopleIntent.saveSettings(network: on)),
            ),
            note(context, words('signin.networkHint')),
          ],
          keyAt(
            wordKey(
              context,
              'instance-save',
              words('signin.save'),
              onPressed: busy ? null : () => model.peopleAct(engine.PeopleIntent.saveSettings(address: address)),
            ),
          ),
          if (!signin) ...[
            note(context, smtp != null ? words('signin.turnOnHint') : words('signin.needSmtp')),
            if (smtp != null && !people.setupAsked)
              Row(
                crossAxisAlignment: CrossAxisAlignment.end,
                children: [
                  Expanded(
                    child: field('setup-email', words('signin.yourEmail'), ownEmail, (typed) => ownEmail = typed),
                  ),
                  SizedBox(width: context.rem(DeckRem.space2)),
                  wordKey(
                    context,
                    'setup-send',
                    words('signin.sendCode'),
                    onPressed: busy || !ownEmail.contains('@')
                        ? null
                        : () => model.peopleAct(
                            engine.PeopleIntent.sendSetupCode(email: ownEmail.trim(), lang: language()),
                          ),
                  ),
                ],
              ),
            if (people.setupAsked) ...[
              note(context, words('signin.codeSent', {'email': people.setupEmail})),
              DeckField(
                id: 'setup-code',
                label: words('signin.code'),
                value: setupCode,
                numeric: true,
                onChanged: (typed) => setState(() => setupCode = typed),
              ),
              Wrap(
                spacing: context.rem(DeckRem.space2),
                children: [
                  wordKey(
                    context,
                    'setup-confirm',
                    words('signin.confirm'),
                    variant: KeyVariant.primary,
                    onPressed: busy || setupCode.trim().length < 6
                        ? null
                        : () => model.peopleAct(
                            engine.PeopleIntent.confirmSetupCode(code: setupCode.trim(), lang: language()),
                          ),
                  ),
                  wordKey(
                    context,
                    'setup-cancel',
                    words('signin.cancel'),
                    variant: KeyVariant.ghost,
                    onPressed: () => model.peopleAct(const engine.PeopleIntent.cancelSetup()),
                  ),
                ],
              ),
            ],
          ] else ...[
            note(context, words('signin.turnOffHint')),
            keyAt(
              wordKey(
                context,
                'signin-off',
                words('signin.turnOff'),
                danger: true,
                onPressed: busy ? null : () => model.peopleAct(const engine.PeopleIntent.signinOff()),
              ),
            ),
          ],
        ],
      ],
    );
  }
}

/// A panel over the details: the log, the trash or the backups, read as it opens.
Future<void> showPeoplePanel(BuildContext context, LibraryModel model, PeoplePanel panel) {
  final deck = Deck.of(context);
  model.peopleAct(switch (panel) {
    PeoplePanel.log => const engine.PeopleIntent.loadLog(),
    PeoplePanel.trash => const engine.PeopleIntent.loadTrash(),
    PeoplePanel.backups => const engine.PeopleIntent.loadBackups(),
  });
  return showDialog<void>(
    context: context,
    builder: (context) => Dialog(
      backgroundColor: Colors.transparent,
      insetPadding: EdgeInsets.all(deck.root),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: deck.root * 36, maxHeight: MediaQuery.sizeOf(context).height * .9),
        child: Deck(
          tone: deck.tone,
          root: deck.root,
          rows: deck.rows,
          child: ListenableBuilder(
            listenable: model,
            builder: (context, _) => DialogFrame(
              key: ValueKey('panel:${panel.name}'),
              eyebrow: words('preferences.section.server'),
              title: panelLabel(panel),
              onClose: () => Navigator.of(context).pop(),
              closeLabel: words('sources.close'),
              child: switch (model.people) {
                null => const SizedBox.shrink(),
                final people => switch (panel) {
                  PeoplePanel.log => _log(context, people),
                  PeoplePanel.trash => _trash(context, model, people),
                  PeoplePanel.backups => _backups(context, model, people),
                },
              },
            ),
          ),
        ),
      ),
    ),
  );
}

/// When, small and in the mono face, as the page's `.when`.
Widget _when(BuildContext context, String text) => Text(
  text,
  style: DeckText.mono(context, size: DeckRem.textXs, color: context.tone.fgSubtle),
);

/// A path, small and in the mono face.
Widget _path(BuildContext context, String text) => Text(text, style: DeckText.mono(context, size: DeckRem.textXs));

Widget _padded(BuildContext context, Widget child) => Padding(
  padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2), horizontal: context.rem(DeckRem.space3)),
  child: child,
);

/// The log of changes: when, who did what, to which file.
Widget _log(BuildContext context, PeopleView people) => Column(
  crossAxisAlignment: CrossAxisAlignment.stretch,
  spacing: context.rem(DeckRem.space3),
  children: [
    ...said(context, people),
    if (people.log.isEmpty)
      note(context, words('log.empty'))
    else
      framedList(context, key: const ValueKey('log'), [
        for (final change in people.log)
          _padded(
            context,
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: context.rem(DeckRem.space1),
              children: [
                _when(context, whenText(change.at)),
                Text.rich(
                  TextSpan(
                    text: '${change.person} ${words('log.action.${change.action}')} ',
                    children: [
                      TextSpan(
                        text: change.path.isNotEmpty ? change.path : change.root,
                        style: DeckText.mono(context, size: DeckRem.textXs),
                      ),
                    ],
                  ),
                  style: DeckText.sans(context),
                ),
              ],
            ),
          ),
      ]),
  ],
);

/// The trash: each song put back; all emptied.
Widget _trash(BuildContext context, LibraryModel model, PeopleView people) => Column(
  crossAxisAlignment: CrossAxisAlignment.stretch,
  spacing: context.rem(DeckRem.space3),
  children: [
    ...said(context, people),
    note(context, words('trash.about')),
    if (people.trash.isEmpty)
      note(context, words('trash.empty'))
    else ...[
      framedList(context, key: const ValueKey('trash'), [
        for (final song in people.trash)
          _padded(
            context,
            Row(
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    spacing: context.rem(DeckRem.space1),
                    children: [_when(context, '${whenText(song.at / 1000)} · ${song.by}'), _path(context, song.path)],
                  ),
                ),
                SizedBox(width: context.rem(DeckRem.space2)),
                wordKey(
                  context,
                  'trash-restore:${song.id}',
                  words('trash.restore'),
                  variant: KeyVariant.ghost,
                  onPressed: people.busy ? null : () => model.peopleAct(engine.PeopleIntent.restoreSong(id: song.id)),
                ),
              ],
            ),
          ),
      ]),
      Align(
        alignment: Alignment.centerLeft,
        child: wordKey(
          context,
          'trash-empty',
          words('trash.emptyNow'),
          danger: true,
          onPressed: people.busy ? null : () => model.peopleAct(const engine.PeopleIntent.emptyTrash()),
        ),
      ),
    ],
  ],
);

/// What the last check of the files said, or how far the one going is.
String scrubText(JobState scrub) {
  if (scrub.running) return words('backups.scrubbing', {'done': '${scrub.done}', 'total': '${scrub.total}'});
  final at = scrub.at;
  if (at == null) return words('backups.neverScrubbed');
  final date = whenText(at / 1000);
  return scrub.problems == BigInt.zero
      ? words('backups.scrubOk', {'date': date})
      : words('backups.scrubBad', {'count': '${scrub.problems}', 'date': date});
}

/// How the library's export went, or how far the one going is; empty before any.
String exportText(JobState export) {
  if (!export.running && export.at == null) return '';
  if (export.running) return words('backups.exporting', {'done': '${export.done}', 'total': '${export.total}'});
  if (export.error case final error?) return error;
  return words('backups.exported', {'written': '${export.written}', 'failed': '${export.problems}'});
}

/// The backups: where the library lives, its snapshots (one taken now), its files checked, and
/// the whole library exported to a folder of the server's machine.
Widget _backups(BuildContext context, LibraryModel model, PeopleView people) {
  final backups = people.backups;
  final busy = people.busy;
  return Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: context.rem(DeckRem.space3),
    children: [
      ...said(context, people),
      note(context, words('backups.about', {'folder': backups?.folder ?? ''})),
      DeckText.legend(context, words('backups.snapshots')),
      note(
        context,
        (backups?.snapshots.isEmpty ?? true) ? words('backups.none') : backups!.snapshots.reversed.join(' · '),
        id: 'backups-snapshots',
      ),
      Align(
        alignment: Alignment.centerLeft,
        child: wordKey(
          context,
          'backups-snapshot',
          words('backups.takeNow'),
          onPressed: busy ? null : () => model.peopleAct(const engine.PeopleIntent.takeSnapshot()),
        ),
      ),
      DeckText.legend(context, words('backups.scrub')),
      if (backups != null) note(context, scrubText(backups.scrub), id: 'backups-scrub'),
      Align(
        alignment: Alignment.centerLeft,
        child: wordKey(
          context,
          'backups-scrub-now',
          words('backups.scrubNow'),
          onPressed: busy || (backups?.scrub.running ?? false)
              ? null
              : () => model.peopleAct(const engine.PeopleIntent.startScrub()),
        ),
      ),
      DeckText.legend(context, words('backups.export')),
      note(
        context,
        switch (backups?.export_) {
          final export? when exportText(export).isNotEmpty => exportText(export),
          _ => words('backups.exportAbout'),
        },
        id: 'backups-export-said',
      ),
      Align(
        alignment: Alignment.centerLeft,
        child: wordKey(
          context,
          'backups-export',
          words('backups.exportNow'),
          onPressed: busy || (backups?.export_.running ?? false)
              ? null
              : () => showMachineFolder(
                  context,
                  list: model.machineFolder,
                  chosen: (path) => model.peopleAct(engine.PeopleIntent.exportLibrary(path: path)),
                ),
        ),
      ),
    ],
  );
}
