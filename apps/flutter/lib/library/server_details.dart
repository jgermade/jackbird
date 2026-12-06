// The server's details (P7 step 6), as the page's Preferences, Server draws them
// (`src/views/server-details.html`): which server, then the space one's music takes against one's
// quota and, for owners, the disk's; the machine's load and temperatures, asked natively every
// 3 s while shown (`GET /api/machine`, read through `domain/machine.rs`); and the version, updated
// where the server can update itself, said why not where it cannot. What it shows is the engine's
// (`ServerView`) but the machine's reading, which the page also asks for itself.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';
import '../engine/library.dart';
import '../src/rust/api/library.dart' as engine;
import '../src/rust/api/library_wire.dart' hide TextField;
import 'form.dart';
import 'frame.dart' show counted, language, say, words;

/// Bytes as the page writes a drive's size (`formatDriveSize`): KB, MB or GB, one decimal at most,
/// in the person's language.
String driveSize(double bytes, [String? lang]) {
  final (value, unit) = bytes >= 1e9
      ? (bytes / 1e9, 'GB')
      : bytes >= 1e6
      ? (bytes / 1e6, 'MB')
      : (bytes / 1e3, 'KB');
  final rounded = (value * 10).round() / 10;
  final spanish = (lang ?? language()) == 'es';
  final whole = rounded.truncate().toString();
  // Thousands grouped as each language writes them: English from 1,000; Spanish from 10.000.
  final grouped = whole.length > (spanish ? 4 : 3)
      ? whole.replaceAllMapped(RegExp(r'\B(?=(\d{3})+$)'), (_) => spanish ? '.' : ',')
      : whole;
  final tenth = ((rounded - rounded.truncate()) * 10).round();
  return '$grouped${tenth == 0 ? '' : '${spanish ? ',' : '.'}$tenth'} $unit';
}

/// A part of a usage bar: how much, in which colour.
typedef UsagePart = ({double amount, Color color});

/// A continuous bar of how a whole is used (the page's `usage-bar.html`): each part a colour, the
/// rest of the sunken track free; read as one image, `label` saying it.
class UsageBar extends StatelessWidget {
  const UsageBar({super.key, required this.parts, required this.max, required this.label});
  final List<UsagePart> parts;
  final double max;
  final String label;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final height = context.rem(.375);
    return Semantics(
      image: true,
      label: label,
      child: Container(
        height: height,
        decoration: BoxDecoration(
          color: tone.sunken,
          borderRadius: BorderRadius.circular(height),
          border: Border.all(color: tone.border, width: .5),
        ),
        clipBehavior: Clip.antiAlias,
        child: LayoutBuilder(
          builder: (context, room) => Row(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final part in parts)
                SizedBox(
                  width: room.maxWidth * (part.amount / (max <= 0 ? 1 : max)).clamp(0, 1),
                  child: ColoredBox(color: part.color),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

/// The server's details, while its section shows: its parts read, the machine watched (owners).
class ServerDetails extends StatefulWidget {
  const ServerDetails({super.key, required this.model, required this.me, this.people});
  final LibraryModel model;
  final Me me;

  /// The people (admins and owners), under the summary.
  final Widget? people;

  @override
  State<ServerDetails> createState() => _ServerDetailsState();
}

class _ServerDetailsState extends State<ServerDetails> {
  /// How often the machine is asked while shown, as the page.
  static const every = Duration(seconds: 3);

  engine.MachineShown? machine;
  Timer? watch;

  bool get owner => widget.me.role == Role.owner;

  @override
  void initState() {
    super.initState();
    widget.model.serverAct(const ServerAct.loadUsage());
    if (owner) {
      widget.model.serverAct(const ServerAct.loadUpdate());
      ask();
      watch = Timer.periodic(every, (_) => ask());
    }
  }

  @override
  void dispose() {
    watch?.cancel();
    super.dispose();
  }

  /// The machine asked once more; an answer that is not one leaves the last.
  void ask() {
    widget.model.machine(language()).then((read) {
      if (mounted && read != null) setState(() => machine = read);
    }, onError: (Object _) {});
  }

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final parts = widget.model.server;
    final usage = parts?.usage;
    final update = parts?.update;
    final reading = machine;
    Widget hint(String said, {Key? key}) => Text(
      said,
      key: key,
      style: DeckText.sans(context, size: DeckRem.textXs, color: tone.fgMuted),
    );
    Widget sub(String legend, List<Widget> children) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: context.rem(DeckRem.space3),
      children: [DeckText.legend(context, legend), ...children],
    );
    Color hot(bool on) => on ? tone.accent : tone.infoLed;
    final host = Uri.tryParse(widget.model.home ?? '')?.host ?? '';
    return Column(
      key: const ValueKey('server-details'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: context.rem(DeckRem.space5),
      children: [
        Text(
          host,
          key: const ValueKey('server-host'),
          style: DeckText.mono(context, color: tone.fg),
        ),
        if (usage != null && usage.loaded)
          sub(words('usage.title'), [
            hint(
              '${usage.quota == null ? words('usage.used', {'used': driveSize(usage.bytes)}) : words('usage.ofQuota', {'used': driveSize(usage.bytes), 'quota': driveSize(usage.quota!)})}'
              ' · ${counted('tracks.count', usage.songs.toInt())}',
              key: const ValueKey('server-usage'),
            ),
            if (usage.quota case final quota?)
              UsageBar(parts: [(amount: usage.bytes, color: tone.infoLed)], max: quota, label: words('usage.meter'))
            else
              hint(words('usage.noQuota')),
            if (usage.disk case final disk?) ...[
              hint(words('usage.disk', {'free': driveSize(disk.free), 'total': driveSize(disk.total)})),
              UsageBar(
                parts: [(amount: disk.total - disk.free, color: tone.fgMuted)],
                max: disk.total,
                label: words('usage.diskMeter'),
              ),
            ],
          ]),
        if (owner && reading != null)
          sub(words('machine.title'), [
            _gauge(
              context,
              words('machine.cpu'),
              [
                reading.cpuText,
                counted('machine.cores', reading.cpuCores),
                reading.cpuName,
              ].where((part) => part.isNotEmpty).join(' · '),
              UsageBar(
                parts: [(amount: reading.cpuPercent, color: hot(reading.cpuHot))],
                max: 100,
                label: words('machine.cpuMeter'),
              ),
              id: 'machine-cpu',
            ),
            for (final gpu in reading.gpus)
              _gauge(
                context,
                gpu.name,
                [gpu.percentText, gpu.celsiusText].where((part) => part.isNotEmpty).join(' · '),
                gpu.percent == null
                    ? null
                    : UsageBar(
                        parts: [(amount: gpu.percent!, color: hot(gpu.hot))],
                        max: 100,
                        label: words('machine.gpuMeter', {'name': gpu.name}),
                      ),
              ),
            if (reading.sensors.isEmpty)
              hint(words('machine.noTemperatures'))
            else
              Semantics(
                label: words('machine.temperatures'),
                child: Wrap(
                  spacing: context.rem(DeckRem.space4),
                  runSpacing: context.rem(DeckRem.space1),
                  children: [
                    for (final sensor in reading.sensors)
                      SizedBox(
                        width: context.rem(11),
                        child: Row(
                          children: [
                            Expanded(
                              child: Text(
                                sensor.label,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: DeckText.sans(context, color: tone.fgMuted),
                              ),
                            ),
                            Text(
                              sensor.celsiusText,
                              style: DeckText.sans(context, color: sensor.hot ? tone.accent : tone.fg),
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
              ),
          ]),
        if (owner && update != null)
          sub(words('server.versionTitle'), [
            hint(versionLine(update), key: const ValueKey('server-version')),
            if (updateHint(update) case final said when said.isNotEmpty) hint(said),
            if (update.newer && update.can == UpdateWay.yes)
              Align(
                alignment: Alignment.centerLeft,
                child: wordKey(
                  context,
                  'server-update',
                  update.busy ? words('server.updating') : words('server.update', {'version': update.latest}),
                  variant: KeyVariant.primary,
                  onPressed: update.busy ? null : () => widget.model.serverAct(const ServerAct.update()),
                ),
              ),
            if (update.error case final error?) note(context, say(error), bad: true, id: 'server-update-problem'),
          ]),
        ?widget.people,
      ],
    );
  }

  /// A load: what it is, its numbers, and its bar.
  Widget _gauge(BuildContext context, String what, String line, Widget? bar, {String? id}) {
    final tone = context.tone;
    return Column(
      key: id == null ? null : ValueKey(id),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: context.rem(DeckRem.space2),
      children: [
        Text.rich(
          TextSpan(
            children: [
              TextSpan(
                text: what,
                style: TextStyle(color: tone.fg),
              ),
              TextSpan(text: ' $line'),
            ],
          ),
          style: DeckText.sans(context, size: DeckRem.textXs, color: tone.fgMuted),
        ),
        ?bar,
      ],
    );
  }
}

/// The version as the page says it: being asked, just updated, a newer one out, the latest, or
/// only which.
String versionLine(UpdateView update) => !update.loaded
    ? words('server.checking')
    : update.done.isNotEmpty
    ? words('server.updated', {'version': update.done})
    : update.newer
    ? words('server.newer', {'version': update.version, 'latest': update.latest})
    : update.latest.isNotEmpty
    ? words('server.latest', {'version': update.version})
    : words('server.version', {'version': update.version});

/// Where it cannot update itself, what to do instead.
String updateHint(UpdateView update) => !update.newer || update.can == null || update.can == UpdateWay.yes
    ? ''
    : words('server.cannot.${update.can!.name}');
