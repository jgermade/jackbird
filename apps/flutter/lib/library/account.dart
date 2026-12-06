// The server's dialog (P6 step 5), as the web draws the sign-in dialog (`views/signin-dialog.html`)
// and the preferences' "Account", sharing and usage: the address of a jackbird server, signing in
// there with a code sent by email (passkeys stay the browser's for now) or picking one's profile,
// then who is in, one's music there and the music shared with one (each opened as a tab), whom
// one's music is shared with, what it takes, one's own version or the family's, and the people
// (owners and admins). Everything shown is the engine's (`AccountView`, `ServerView`, `MineView`,
// `PeopleView`); its requests are asked natively.

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide TextField;
import 'form.dart';
import 'frame.dart' show language, say, words;

/// A role's name.
String roleName(Role role) => words('role.${role.name}');

/// Bytes as a person reads them (`1.2 GB`).
String bytesText(double bytes) {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  var value = bytes;
  var unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  return '${value.toStringAsFixed(unit == 0 || value >= 10 ? 0 : 1)} ${units[unit]}';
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
      title = words('account.title');
      body = _in(context, me);
      keys = [
        wordKey(
          context,
          'server-sign-out',
          words('account.signOut'),
          onPressed: () => model.send(const engine.LibraryIntent.account(act: AccountAct.signOut())),
        ),
      ];
    }
    return DialogFrame(
      key: const ValueKey('server-dialog'),
      eyebrow: home ?? words('account.eyebrow'),
      title: title,
      onClose: model.closeServer,
      closeLabel: words('sources.close'),
      keys: keys,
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

  Widget _in(BuildContext context, Me me) {
    final tone = context.tone;
    final parts = model.server;
    final sharing = parts?.sharing;
    final usage = parts?.usage;
    final mine = model.mine;
    final people = model.people;
    final manages = me.role == Role.owner || me.role == Role.admin;
    final gap = SizedBox(height: context.rem(DeckRem.space3));
    Widget heading(String text) => Padding(
      padding: EdgeInsets.only(top: context.rem(DeckRem.space2), bottom: context.rem(DeckRem.space1)),
      child: DeckText.legend(context, text),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          words('account.as', {'name': me.name, 'role': roleName(me.role)}),
          key: const ValueKey('server-me'),
          style: DeckText.sans(context, size: DeckRem.textMd, weight: DeckType.weightMedium),
        ),
        if (me.email case final address?) Text(address, style: DeckText.mono(context, color: tone.fgMuted)),
        gap,
        Wrap(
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
        ),
        if (usage != null && usage.loaded) ...[
          heading(words('usage.title')),
          Text(
            usage.quota == null
                ? words('usage.used', {'used': bytesText(usage.bytes)})
                : words('usage.ofQuota', {'used': bytesText(usage.bytes), 'quota': bytesText(usage.quota!)}),
            key: const ValueKey('server-usage'),
            style: DeckText.sans(context),
          ),
          if (usage.disk case final disk?)
            note(context, words('usage.disk', {'free': bytesText(disk.free), 'total': bytesText(disk.total)})),
        ],
        if (sharing != null && sharing.loaded) ...[
          heading(words('sharing.title')),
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
                  padding: EdgeInsets.only(left: context.rem(DeckRem.space4), top: context.rem(DeckRem.space1)),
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
        if (mine != null) ...[
          heading(words('account.ownVersion')),
          note(context, words('account.ownVersionHint')),
          DeckChoice<bool>(
            id: 'own-version',
            options: [(false, words('account.familyVersion')), (true, words('account.mineVersion'))],
            value: mine.ownVersion,
            onChanged: (on) => model.mineAct(MineAct.showOwnVersion(on_: on)),
          ),
          if (mine.error case final error?) note(context, say(error), bad: true),
        ],
        if (manages && people != null) ...[heading(words('people.tabPeople')), _people(context, me, people)],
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
