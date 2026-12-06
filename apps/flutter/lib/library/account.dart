// The server's dialog (P6 step 5, P7 step 6), as the web draws the sign-in dialog
// (`views/signin-dialog.html`) and Preferences' Account, Sharing and Server: the address of a
// jackbird server, signing in there with a code sent by email (passkeys are the browser's) or
// picking one's profile; then one's music there and the music shared with one (each opened as a
// tab) over three sections: Account (who is in, their name, the sessions open, their passkeys and
// keys for other apps, signing out), Sharing (one's own version or the family's, whom one's music
// is shared with) and Server (`server_details.dart`; the people for owners and admins). Everything
// shown is the engine's (`AccountView`, `ServerView`, `MineView`, `PeopleView`); its requests are
// asked natively.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide TextField;
import 'form.dart';
import 'frame.dart' show language, say, words;
import 'server_details.dart';

/// A role's name.
String roleName(Role role) => words('role.${role.name}');

/// The dialog's sections once someone is in, as Preferences' for an account.
enum ServerSection { account, sharing, server }

/// A section's name.
String sectionLabel(ServerSection section) => words('preferences.section.${section.name}');

/// A moment (seconds since 1970) as the person reads it, in their language (the page's
/// `toLocaleString`, without its seconds).
String whenText(num seconds, [String? lang]) {
  final at = DateTime.fromMillisecondsSinceEpoch((seconds * 1000).round()).toLocal();
  String two(int n) => n.toString().padLeft(2, '0');
  if ((lang ?? language()) == 'es') return '${at.day}/${at.month}/${at.year}, ${at.hour}:${two(at.minute)}';
  final hour = at.hour % 12 == 0 ? 12 : at.hour % 12;
  return '${at.month}/${at.day}/${at.year}, $hour:${two(at.minute)} ${at.hour < 12 ? 'AM' : 'PM'}';
}

/// A session's browser or app, said briefly ("Chrome on Linux"), as the page's `describeAgent`;
/// the agent itself (cut short) when nothing is known of it.
String describeAgent(String agent, String on) {
  const browsers = [
    (r'\bEdg/', 'Edge'),
    (r'\bOPR/', 'Opera'),
    (r'\bFirefox/', 'Firefox'),
    (r'\b(?:Headless)?Chrome/', 'Chrome'),
    (r'\bVersion/[\d.]+.*Safari/', 'Safari'),
  ];
  const systems = [
    (r'\bAndroid\b', 'Android'),
    (r'\b(?:iPhone|iPad|iPod)\b', 'iOS'),
    (r'\bWindows\b', 'Windows'),
    (r'\bMac OS X\b|\bMacintosh\b', 'macOS'),
    (r'\bCrOS\b', 'ChromeOS'),
    (r'\bLinux\b', 'Linux'),
  ];
  String? first(List<(String, String)> known) {
    for (final (pattern, name) in known) {
      if (RegExp(pattern).hasMatch(agent)) return name;
    }
    return null;
  }

  final browser = first(browsers);
  final system = first(systems);
  if (browser != null && system != null) return '$browser $on $system';
  return browser ?? system ?? (agent.length > 40 ? agent.substring(0, 40) : agent);
}

/// The server's dialog: the address, signing in, or who is in and what they can open there.
class ServerDialog extends StatefulWidget {
  const ServerDialog({super.key, required this.model});
  final LibraryModel model;

  @override
  State<ServerDialog> createState() => _ServerDialogState();
}

class _ServerDialogState extends State<ServerDialog> {
  String address = '';
  String email = '';
  String code = '';
  String addName = '';
  String addEmail = '';
  Role addRole = Role.listener;
  bool connecting = false;
  String problem = '';

  /// The section shown once someone is in.
  ServerSection section = ServerSection.account;

  /// One's name as typed (the account's, once someone is in), and a new key's app.
  String myName = '';
  String keyName = '';

  /// Whose music is shared with one, once read.
  List<engine.SharedShelf>? shelves;

  /// Who was in when the parts were read (they are read again for someone else).
  BigInt? readFor;

  LibraryModel get model => widget.model;

  @override
  void initState() {
    super.initState();
    // The email given in "Open", with the server's address.
    email = model.signInEmail ?? '';
  }

  /// The email given in "Open": its code asked at once, where the server sends codes, as the page
  /// does (`addServer`); then forgotten.
  void askGivenCode(AccountView account) {
    final given = model.signInEmail;
    if (given == null || account.me != null || !account.needed || account.busy || account.loading) return;
    if (!account.signin || !account.smtp || account.step != SignInStep.email || account.profiles != null) return;
    model.signInEmail = null;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) model.accountAct(AccountAct.askCode(email: given, lang: language()));
    });
  }

  Future<void> connect() async {
    if (serverAddress(address) == null) {
      setState(() => problem = words('instance.notAddress'));
      return;
    }
    setState(() {
      connecting = true;
      problem = '';
    });
    await model.connect(address);
    if (mounted) setState(() => connecting = false);
  }

  /// Someone is in: their parts read once.
  void readParts(Me me) {
    if (readFor == me.id) return;
    readFor = me.id;
    shelves = null;
    myName = me.name;
    model.accountAct(const AccountAct.loadMine());
    model.serverAct(const ServerAct.loadSharing());
    model.serverAct(const ServerAct.loadUsage());
    model.mineAct(const MineAct.start());
    if (me.role == Role.owner || me.role == Role.admin) {
      model.peopleAct(const engine.PeopleIntent.show_());
    }
    model.shelves().then(
      (found) {
        if (mounted) setState(() => shelves = found);
      },
      onError: (Object _) {
        if (mounted) setState(() => shelves = const []);
      },
    );
  }

  Future<void> open({BigInt? shelf, required String label}) async {
    await model.openServerMusic(shelf: shelf, label: label);
    model.closeServer();
  }

  @override
  Widget build(BuildContext context) {
    final account = model.account;
    final home = model.home;
    final me = account?.me;
    if (me != null) readParts(me);
    if (account != null) askGivenCode(account);
    final Widget body;
    final List<Widget> keys;
    var title = words('sources.server');
    if (home == null || account == null) {
      body = _address(context);
      keys = [
        wordKey(
          context,
          'server-connect',
          words('instance.connect'),
          variant: KeyVariant.primary,
          onPressed: connecting || address.trim().isEmpty ? null : connect,
        ),
      ];
    } else if (me == null && account.profiles != null) {
      title = words('account.whoTitle');
      body = _profiles(context, account);
      keys = const [];
    } else if (me == null) {
      title = words('account.signInTitle');
      (body, keys) = _signIn(context, account);
    } else {
      title = sectionLabel(section);
      body = _in(context, me, account);
      keys = const [];
    }
    return DialogFrame(
      key: const ValueKey('server-dialog'),
      eyebrow: home ?? words('account.eyebrow'),
      title: title,
      onClose: model.closeServer,
      closeLabel: words('sources.close'),
      keys: keys,
      tabs: me == null
          ? null
          : Padding(
              padding: EdgeInsets.fromLTRB(
                context.rem(DeckRem.space4),
                0,
                context.rem(DeckRem.space4),
                context.rem(DeckRem.space2),
              ),
              child: DeckChoice<ServerSection>(
                id: 'server-section',
                value: section,
                options: [for (final one in ServerSection.values) (one, sectionLabel(one))],
                onChanged: (chosen) => setState(() => section = chosen),
              ),
            ),
      child: body,
    );
  }

  Widget _address(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      note(context, words('sources.serverHint')),
      DeckField(
        id: 'server-address',
        label: words('instance.address'),
        placeholder: words('instance.addressHint'),
        value: address,
        onChanged: (typed) => setState(() => address = typed),
        onSubmitted: (_) => connect(),
      ),
      if (problem.isNotEmpty) note(context, problem, bad: true, id: 'server-problem'),
    ],
  );

  Widget _profiles(BuildContext context, AccountView account) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      note(context, words('account.whoHint')),
      for (final profile in account.profiles ?? const <Profile>[])
        Padding(
          padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space1)),
          child: wordKey(
            context,
            'profile:${profile.id}',
            '${profile.name} · ${roleName(profile.role)}',
            onPressed: account.busy ? null : () => model.accountAct(AccountAct.pickProfile(id: profile.id)),
          ),
        ),
      if (account.error case final error?) note(context, say(error), bad: true, id: 'server-problem'),
    ],
  );

  (Widget, List<Widget>) _signIn(BuildContext context, AccountView account) {
    final codeStep = account.step == SignInStep.code;
    final busy = account.busy;
    final body = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (!codeStep) ...[
          note(context, words('instance.emailHint')),
          DeckField(
            id: 'signin-email',
            label: words('account.email'),
            value: email,
            onChanged: (typed) => setState(() => email = typed),
            onSubmitted: (_) => askCode(),
          ),
        ] else ...[
          note(context, words('account.codeSent', {'email': account.email})),
          DeckField(
            id: 'signin-code',
            label: words('account.code'),
            value: code,
            numeric: true,
            onChanged: (typed) => setState(() => code = typed),
            onSubmitted: (_) => checkCode(),
          ),
        ],
        if (account.error case final error?) note(context, say(error), bad: true, id: 'server-problem'),
      ],
    );
    final keys = codeStep
        ? [
            wordKey(
              context,
              'signin-other',
              words('account.otherAddress'),
              variant: KeyVariant.ghost,
              onPressed: busy
                  ? null
                  : () => model.send(const engine.LibraryIntent.account(act: AccountAct.otherAddress())),
            ),
            wordKey(
              context,
              'signin-check',
              words('account.signIn'),
              variant: KeyVariant.primary,
              onPressed: busy || code.trim().isEmpty ? null : checkCode,
            ),
          ]
        : [
            wordKey(
              context,
              'signin-send',
              words('account.sendCode'),
              variant: KeyVariant.primary,
              onPressed: busy || email.trim().isEmpty ? null : askCode,
            ),
          ];
    return (body, keys);
  }

  void askCode() {
    if (email.trim().isEmpty) return;
    model.accountAct(AccountAct.askCode(email: email.trim(), lang: language()));
  }

  void checkCode() {
    if (code.trim().isEmpty) return;
    model.accountAct(AccountAct.checkCode(code: code.trim()));
    setState(() => code = '');
  }

  /// Someone in: their music and the music shared with them, over the section chosen.
  Widget _in(BuildContext context, Me me, AccountView account) {
    final music = Wrap(
      spacing: context.rem(DeckRem.space2),
      runSpacing: context.rem(DeckRem.space2),
      children: [
        wordKey(
          context,
          'server-my-music',
          words('roots.myMusic'),
          variant: KeyVariant.primary,
          onPressed: () => open(label: words('roots.myMusic')),
        ),
        for (final shelf in shelves ?? const <engine.SharedShelf>[])
          wordKey(
            context,
            'server-shelf:${shelf.shelf}',
            words('sources.sharedBy', {'name': shelf.name}),
            onPressed: () => open(shelf: shelf.shelf, label: words('sources.sharedBy', {'name': shelf.name})),
          ),
      ],
    );
    final people = model.people;
    final manages = me.role == Role.owner || me.role == Role.admin;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: context.rem(DeckRem.space4),
      children: [
        music,
        switch (section) {
          ServerSection.account => _account(context, me, account),
          ServerSection.sharing => _sharing(context),
          ServerSection.server => ServerDetails(
            model: model,
            me: me,
            people: manages && people != null
                ? Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [DeckText.legend(context, words('people.tabPeople')), _people(context, me, people)],
                  )
                : null,
          ),
        },
      ],
    );
  }

  /// A list's row: what it is, and its key at the right.
  Widget _item(BuildContext context, String id, Widget label, Widget key) => Container(
    key: ValueKey(id),
    padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space1), horizontal: context.rem(DeckRem.space3)),
    child: Row(
      children: [
        Expanded(child: label),
        SizedBox(width: context.rem(DeckRem.space2)),
        key,
      ],
    ),
  );

  /// A framed list, as the page's `.items`.
  Widget _items(BuildContext context, List<Widget> rows) {
    final tone = context.tone;
    return DecoratedBox(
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

  /// A row's words: its name, and after it, smaller, when it was last used.
  Widget _named(BuildContext context, String name, String? after) {
    final tone = context.tone;
    return Text.rich(
      TextSpan(
        text: name,
        children: [
          if (after != null)
            TextSpan(
              text: ' · $after',
              style: TextStyle(color: tone.fgMuted, fontSize: context.rem(DeckRem.textXs)),
            ),
        ],
      ),
      style: DeckText.sans(context),
    );
  }

  /// Account: who is in (the sessions open beside it), their name, their passkeys, their keys for
  /// other apps, and signing out (or switching profile).
  Widget _account(BuildContext context, Me me, AccountView account) {
    final tone = context.tone;
    final busy = account.busy;
    final sessionsSaid = words('account.sessionsOpen', {'count': '${account.sessions.length}'});
    Widget remove(String id, VoidCallback act) =>
        wordKey(context, id, words('account.remove'), variant: KeyVariant.ghost, onPressed: busy ? null : act);
    return Column(
      key: const ValueKey('server-account'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: context.rem(DeckRem.space3),
      children: [
        Row(
          children: [
            Expanded(
              child: Text.rich(
                TextSpan(
                  text: words('account.as', {'name': me.name, 'role': roleName(me.role)}),
                  children: [
                    if (me.email case final address?)
                      TextSpan(
                        text: ' · $address',
                        style: TextStyle(color: tone.fgMuted),
                      ),
                  ],
                ),
                key: const ValueKey('server-me'),
                style: DeckText.sans(context, size: DeckRem.textMd),
              ),
            ),
            if (account.signin)
              DeckKey(
                key: const ValueKey('sessions-open'),
                label: sessionsSaid,
                size: KeySize.sm,
                square: true,
                onPressed: () => showSessions(context, model),
                child: const Glyph(AccountGlyphs.sessions),
              ),
          ],
        ),
        if (account.error case final error?) note(context, say(error), bad: true, id: 'account-problem'),
        Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Expanded(
              child: DeckField(
                id: 'account-name',
                label: words('account.name'),
                value: myName,
                onChanged: (typed) => setState(() => myName = typed),
              ),
            ),
            SizedBox(width: context.rem(DeckRem.space2)),
            wordKey(
              context,
              'account-save-name',
              words('account.saveName'),
              onPressed: busy || myName.trim().isEmpty || myName.trim() == me.name
                  ? null
                  : () => model.accountAct(AccountAct.renameMe(name: myName.trim())),
            ),
          ],
        ),
        if (account.signin) ...[
          DeckText.legend(context, words('account.passkeys')),
          if (account.passkeys.isEmpty)
            note(context, words('account.passkeysNone'))
          else
            _items(context, [
              for (final passkey in account.passkeys)
                _item(
                  context,
                  'passkey:${passkey.id}',
                  _named(context, passkey.name, null),
                  remove(
                    'passkey-remove:${passkey.id}',
                    () => model.accountAct(AccountAct.removePasskey(id: passkey.id)),
                  ),
                ),
            ]),
          note(context, words('account.passkeysApp')),
        ],
        DeckText.legend(context, words('account.keys')),
        note(context, words('account.keysHint')),
        if (account.keys.isEmpty)
          note(context, words('account.keysNone'))
        else
          _items(context, [
            for (final key in account.keys)
              _item(
                context,
                'key:${key.id}',
                _named(
                  context,
                  key.name,
                  key.used == null ? null : words('account.sessionSeen', {'date': whenText(key.used!)}),
                ),
                remove('key-remove:${key.id}', () => model.accountAct(AccountAct.removeKey(id: key.id))),
              ),
          ]),
        if (account.newKey.isNotEmpty)
          SelectableText(
            words('account.newKey', {'key': account.newKey}),
            key: const ValueKey('new-key'),
            style: DeckText.mono(context, color: tone.fg),
          ),
        Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Expanded(
              child: DeckField(
                id: 'key-name',
                label: words('account.keyName'),
                value: keyName,
                onChanged: (typed) => setState(() => keyName = typed),
              ),
            ),
            SizedBox(width: context.rem(DeckRem.space2)),
            wordKey(
              context,
              'key-add',
              words('account.addKey'),
              onPressed: busy || keyName.trim().isEmpty
                  ? null
                  : () {
                      model.accountAct(AccountAct.addKey(name: keyName.trim()));
                      setState(() => keyName = '');
                    },
            ),
          ],
        ),
        if (account.signin || (account.profiles?.length ?? 0) > 1)
          Align(
            alignment: Alignment.centerLeft,
            child: wordKey(
              context,
              'server-sign-out',
              account.signin ? words('account.signOut') : words('account.switch'),
              variant: KeyVariant.ghost,
              onPressed: () => model.send(const engine.LibraryIntent.account(act: AccountAct.signOut())),
            ),
          ),
      ],
    );
  }

  /// Sharing: one's own version or the family's, and whom one's music is shared with.
  Widget _sharing(BuildContext context) {
    final sharing = model.server?.sharing;
    final mine = model.mine;
    return Column(
      key: const ValueKey('server-sharing'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: context.rem(DeckRem.space2),
      children: [
        if (mine != null) ...[
          DeckText.legend(context, words('account.ownVersion')),
          note(context, words('account.ownVersionHint')),
          DeckChoice<bool>(
            id: 'own-version',
            options: [(false, words('account.familyVersion')), (true, words('account.mineVersion'))],
            value: mine.ownVersion,
            onChanged: (on) => model.mineAct(MineAct.showOwnVersion(on_: on)),
          ),
          Align(
            alignment: Alignment.centerLeft,
            child: wordKey(
              context,
              'clear-history',
              words('account.clearHistory'),
              variant: KeyVariant.ghost,
              onPressed: () => model.mineAct(const MineAct.clearHistory()),
            ),
          ),
          if (mine.error case final error?) note(context, say(error), bad: true),
          SizedBox(height: context.rem(DeckRem.space2)),
        ],
        if (sharing != null && sharing.loaded) ...[
          DeckText.legend(context, words('sharing.title')),
          note(context, words('sharing.hint')),
          if (sharing.candidates.isEmpty)
            note(context, words('sharing.nobody'))
          else ...[
            DeckCheck(
              key: const ValueKey('share-everyone'),
              label: words('sharing.everyone'),
              on: sharing.everyone,
              onChanged: sharing.busy ? null : (on) => model.serverAct(ServerAct.shareWithEveryone(on_: on)),
            ),
            if (!sharing.everyone)
              for (final candidate in sharing.candidates)
                Padding(
                  padding: EdgeInsets.only(left: context.rem(DeckRem.space4)),
                  child: DeckCheck(
                    key: ValueKey('share-with:${candidate.id}'),
                    label: candidate.name,
                    on: sharing.people.contains(candidate.id),
                    onChanged: sharing.busy
                        ? null
                        : (on) => model.serverAct(ServerAct.shareWith(person: candidate.id, on_: on)),
                  ),
                ),
          ],
          if (sharing.error case final error?) note(context, say(error), bad: true),
        ],
      ],
    );
  }

  Widget _people(BuildContext context, Me me, PeopleView people) {
    final tone = context.tone;
    return Column(
      key: const ValueKey('people'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final person in people.list)
          Padding(
            key: ValueKey('person:${person.id}'),
            padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space1)),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    [person.name, if (person.id == me.id) '(${words('people.you')})', ?person.email].join(' · '),
                    style: DeckText.sans(context, color: person.enabled ? tone.fg : tone.fgSubtle),
                  ),
                ),
                Text(roleName(person.role), style: DeckText.sans(context, color: tone.fgMuted)),
                if (person.id != me.id) ...[
                  SizedBox(width: context.rem(DeckRem.space2)),
                  wordKey(
                    context,
                    'person-remove:${person.id}',
                    words('people.remove'),
                    variant: KeyVariant.ghost,
                    danger: true,
                    onPressed: people.busy
                        ? null
                        : () => model.peopleAct(engine.PeopleIntent.removePerson(id: person.id)),
                  ),
                ],
              ],
            ),
          ),
        SizedBox(height: context.rem(DeckRem.space2)),
        DeckText.legend(context, words('people.addTitle')),
        SizedBox(height: context.rem(DeckRem.space1)),
        Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            Expanded(
              child: DeckField(
                id: 'person-name',
                label: words('people.name'),
                value: addName,
                onChanged: (typed) => setState(() => addName = typed),
              ),
            ),
            SizedBox(width: context.rem(DeckRem.space2)),
            Expanded(
              child: DeckField(
                id: 'person-email',
                label: words('people.email'),
                value: addEmail,
                onChanged: (typed) => setState(() => addEmail = typed),
              ),
            ),
          ],
        ),
        SizedBox(height: context.rem(DeckRem.space2)),
        Row(
          children: [
            Expanded(
              child: DeckChoice<Role>(
                id: 'person-role',
                options: [
                  for (final role in [Role.listener, Role.editor, Role.admin]) (role, roleName(role)),
                ],
                value: addRole,
                onChanged: (role) => setState(() => addRole = role),
              ),
            ),
            wordKey(
              context,
              'person-add',
              words('people.add'),
              onPressed: people.busy || addName.trim().isEmpty
                  ? null
                  : () {
                      model.peopleAct(
                        engine.PeopleIntent.addPerson(
                          name: addName.trim(),
                          email: addEmail.trim(),
                          role: addRole,
                          lang: language(),
                        ),
                      );
                      setState(() {
                        addName = '';
                        addEmail = '';
                      });
                    },
            ),
          ],
        ),
        if (people.error case final error?) note(context, say(error), bad: true, id: 'people-problem'),
        if (people.notice case final said?) note(context, say(said), id: 'people-notice'),
      ],
    );
  }
}

/// The account's glyphs (`preferences-dialog.html`).
abstract final class AccountGlyphs {
  /// The sessions open: a screen and a phone.
  static const sessions =
      '<rect x="1.5" y="2.5" width="9.5" height="7" rx=".75" fill="none" stroke="#000" stroke-width="1.4"/><path d="M4.5 12.5h3.5" fill="none" stroke="#000" stroke-width="1.4" stroke-linecap="round"/><rect x="11.25" y="6" width="3.25" height="7.5" rx=".6" fill="none" stroke="#000" stroke-width="1.4"/>';
}

/// The sessions open on one's account, each ended there (`account.sessions`), over the dialog.
Future<void> showSessions(BuildContext context, LibraryModel model) {
  final deck = Deck.of(context);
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
          child: ListenableBuilder(
            listenable: model,
            builder: (context, _) => SessionsDialog(model: model),
          ),
        ),
      ),
    ),
  );
}

class SessionsDialog extends StatelessWidget {
  const SessionsDialog({super.key, required this.model});
  final LibraryModel model;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final account = model.account;
    final sessions = account?.sessions ?? const <SessionInfo>[];
    return DialogFrame(
      key: const ValueKey('sessions-dialog'),
      eyebrow: words('account.title'),
      title: words('account.sessions'),
      onClose: () => Navigator.of(context).pop(),
      closeLabel: words('sources.close'),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final session in sessions)
            Container(
              key: ValueKey('session:${session.id}'),
              padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space2)),
              decoration: BoxDecoration(
                border: Border(bottom: BorderSide(color: tone.border)),
              ),
              child: Row(
                children: [
                  Expanded(
                    child: Text.rich(
                      TextSpan(
                        text: switch (describeAgent(session.agent, words('account.on'))) {
                          '' => '—',
                          final said => said,
                        },
                        children: [
                          TextSpan(
                            text: ' · ${words('account.sessionSeen', {'date': whenText(session.seen)})}',
                            style: TextStyle(color: tone.fgMuted, fontSize: context.rem(DeckRem.textXs)),
                          ),
                        ],
                      ),
                      style: DeckText.sans(context),
                    ),
                  ),
                  SizedBox(width: context.rem(DeckRem.space2)),
                  wordKey(
                    context,
                    'session-end:${session.id}',
                    words('account.endSession'),
                    variant: KeyVariant.ghost,
                    onPressed: account?.busy ?? true
                        ? null
                        : () => model.accountAct(AccountAct.endSession(id: session.id)),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
