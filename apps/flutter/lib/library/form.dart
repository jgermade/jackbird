// The dialogs' parts (P6 step 4), as the theme's components draw them (field.html, text-input.html,
// checkbox.html, choice.html, modal.html): a labelled text input whose text is the person's while
// it is typed (what the engine sends again replaces it only when the engine changed it), a box, a
// choice of a few, and the frame a dialog is drawn in (its eyebrow and title, its tabs, its body
// and its keys).

import 'package:material_ui/material_ui.dart';

import '../deck/deck.dart';

/// A text input in a field: `label` above it, `value` as the engine holds it, `onChanged` for what
/// is typed. `end`: what sits inside its right end (a box, a key).
class DeckField extends StatefulWidget {
  const DeckField({
    super.key,
    required this.id,
    required this.label,
    required this.value,
    required this.onChanged,
    this.placeholder = '',
    this.end,
    this.lines = 1,
    this.numeric = false,
    this.hidden = false,
    this.onSubmitted,
  });

  /// Its key, for tests (`field:<id>`).
  final String id;
  final String label;
  final String value;
  final ValueChanged<String> onChanged;
  final String placeholder;
  final Widget? end;

  /// More than one: a text area.
  final int lines;
  final bool numeric;

  /// What is typed is not shown (a password).
  final bool hidden;
  final ValueChanged<String>? onSubmitted;

  @override
  State<DeckField> createState() => _DeckFieldState();
}

class _DeckFieldState extends State<DeckField> {
  late final controller = TextEditingController(text: widget.value);

  @override
  void didUpdateWidget(DeckField old) {
    super.didUpdateWidget(old);
    // The engine changed it (a lookup, another track): it shows; what is typed is not sent back.
    if (widget.value != old.value && widget.value != controller.text) {
      controller.value = TextEditingValue(
        text: widget.value,
        selection: TextSelection.collapsed(offset: widget.value.length),
      );
    }
  }

  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final radius = BorderRadius.circular(context.rem(DeckRem.radiusKey));
    OutlineInputBorder edge(Color color) => OutlineInputBorder(
      borderRadius: radius,
      borderSide: BorderSide(color: color),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (widget.label.isNotEmpty) ...[
          DeckText.legend(context, widget.label),
          SizedBox(height: context.rem(DeckRem.space1)),
        ],
        TextField(
          key: ValueKey('field:${widget.id}'),
          controller: controller,
          onChanged: widget.onChanged,
          onSubmitted: widget.onSubmitted,
          minLines: widget.lines,
          maxLines: widget.lines,
          keyboardType: widget.numeric ? TextInputType.number : null,
          obscureText: widget.hidden,
          style: DeckText.sans(context, size: DeckRem.textMd),
          cursorColor: tone.accent,
          decoration: InputDecoration(
            isDense: true,
            filled: true,
            fillColor: tone.field,
            hintText: widget.placeholder,
            hintStyle: DeckText.sans(
              context,
              size: DeckRem.textMd,
              color: tone.fgSubtle,
            ).copyWith(fontStyle: FontStyle.italic),
            contentPadding: EdgeInsets.symmetric(horizontal: context.rem(.625), vertical: context.rem(.5)),
            border: edge(tone.border),
            enabledBorder: edge(tone.border),
            focusedBorder: edge(tone.accent),
            suffixIcon: widget.end == null
                ? null
                : Padding(
                    padding: EdgeInsets.only(right: context.rem(DeckRem.space2)),
                    child: widget.end,
                  ),
            suffixIconConstraints: const BoxConstraints(),
          ),
        ),
      ],
    );
  }
}

/// A box and its words: ticked or not; `mixed`, neither (the tracks differ). `bare`: the box
/// alone, its words said only to screen readers (the web's `.visually-hidden`).
class DeckCheck extends StatelessWidget {
  const DeckCheck({
    super.key,
    required this.label,
    required this.on,
    required this.onChanged,
    this.mixed = false,
    this.tooltip,
    this.bare = false,
  });

  final String label;
  final bool on;
  final bool mixed;
  final ValueChanged<bool>? onChanged;
  final String? tooltip;
  final bool bare;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    final side = context.rem(.875);
    final enabled = onChanged != null;
    return Semantics(
      checked: on,
      mixed: mixed ? true : null,
      enabled: enabled,
      label: label,
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: enabled ? () => onChanged!(!on) : null,
        child: Opacity(
          opacity: enabled ? 1 : .55,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              DeckBox(
                width: side,
                height: side,
                color: on ? tone.accent : tone.field,
                radius: BorderRadius.circular(context.rem(.125)),
                border: Border.all(color: on ? tone.accentInk : tone.borderStrong),
                child: on
                    ? Center(child: Glyph(_tick, size: .625, color: tone.onAccent))
                    : mixed
                    ? Center(
                        child: SizedBox(
                          width: side / 2,
                          height: 2,
                          child: ColoredBox(color: tone.fgMuted),
                        ),
                      )
                    : null,
              ),
              if (!bare) ...[
                SizedBox(width: context.rem(DeckRem.space1)),
                Flexible(
                  child: Text(label, style: DeckText.sans(context, color: tone.fgMuted)),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

const _tick =
    '<path d="M3.5 8.5l3 3 6-7" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>';

/// One of a few, as keys side by side: the chosen one down.
class DeckChoice<T> extends StatelessWidget {
  const DeckChoice({super.key, required this.id, required this.options, required this.value, required this.onChanged});

  final String id;
  final List<(T, String)> options;
  final T value;
  final ValueChanged<T> onChanged;

  @override
  Widget build(BuildContext context) => Wrap(
    spacing: context.rem(DeckRem.space1),
    runSpacing: context.rem(DeckRem.space1),
    children: [
      for (final (option, label) in options)
        DeckKey(
          key: ValueKey('$id:${option is Enum ? option.name : option}'),
          label: label,
          size: KeySize.sm,
          pressed: option == value,
          onPressed: option == value ? () {} : () => onChanged(option),
          child: Text(label, style: DeckText.sans(context, weight: DeckType.weightMedium)),
        ),
    ],
  );
}

/// A key with words, as a dialog's foot has them.
Widget wordKey(
  BuildContext context,
  String id,
  String label, {
  VoidCallback? onPressed,
  KeyVariant variant = KeyVariant.secondary,
  bool danger = false,
}) => DeckKey(
  key: ValueKey(id),
  label: label,
  variant: variant,
  onPressed: onPressed,
  child: Text(
    label,
    style: DeckText.sans(
      context,
      weight: DeckType.weightMedium,
      color: danger && onPressed != null ? context.tone.bad : null,
    ),
  ),
);

/// A dialog's frame: its eyebrow and title, its tabs under them, its body (scrolled), its keys at
/// the foot (`status` at their left: the file being written).
class DialogFrame extends StatelessWidget {
  const DialogFrame({
    super.key,
    this.eyebrow = '',
    required this.title,
    this.tabs,
    required this.child,
    this.keys = const [],
    this.status = '',
    this.onClose,
    this.closeLabel = '',
    this.scrolls = true,
  });

  final String eyebrow;
  final String title;
  final Widget? tabs;
  final Widget child;
  final List<Widget> keys;
  final String status;
  final VoidCallback? onClose;
  final String closeLabel;

  /// Its body scrolls as a whole; not, for a body with a list of its own (the search's).
  final bool scrolls;

  @override
  Widget build(BuildContext context) {
    final tone = context.tone;
    return DeckBox(
      color: tone.surface,
      radius: BorderRadius.circular(context.rem(DeckRem.radiusMd)),
      border: Border.all(color: tone.border),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Padding(
            padding: EdgeInsets.fromLTRB(
              context.rem(DeckRem.space4),
              context.rem(DeckRem.space3),
              context.rem(DeckRem.space2),
              context.rem(DeckRem.space2),
            ),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      if (eyebrow.isNotEmpty) DeckText.legend(context, eyebrow),
                      Text(
                        title,
                        key: const ValueKey('dialog-title'),
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: DeckText.sans(context, size: DeckRem.textLg, weight: DeckType.weightBold),
                      ),
                    ],
                  ),
                ),
                if (onClose != null)
                  DeckKey(
                    key: const ValueKey('dialog-close'),
                    label: closeLabel,
                    variant: KeyVariant.ghost,
                    size: KeySize.sm,
                    square: true,
                    onPressed: onClose,
                    child: const Glyph(Glyphs.close, size: .625),
                  ),
              ],
            ),
          ),
          ?tabs,
          DecoratedBox(
            decoration: BoxDecoration(
              border: Border(top: BorderSide(color: tone.border)),
            ),
            child: const SizedBox(width: double.infinity),
          ),
          Flexible(
            child: scrolls
                ? SingleChildScrollView(padding: EdgeInsets.all(context.rem(DeckRem.space4)), child: child)
                : Padding(padding: EdgeInsets.all(context.rem(DeckRem.space4)), child: child),
          ),
          if (keys.isNotEmpty || status.isNotEmpty)
            DecoratedBox(
              decoration: BoxDecoration(
                border: Border(top: BorderSide(color: tone.border)),
              ),
              child: Padding(
                padding: EdgeInsets.symmetric(
                  vertical: context.rem(DeckRem.space3),
                  horizontal: context.rem(DeckRem.space4),
                ),
                // With no file being written, the keys wrap where they do not fit (a phone), at the
                // right as the page's.
                child: status.isEmpty
                    ? Align(alignment: Alignment.centerRight, child: footKeys(context))
                    : Row(
                        children: [
                          Expanded(
                            child: Text(
                              status,
                              key: const ValueKey('dialog-status'),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: DeckText.mono(context, color: tone.fgMuted),
                            ),
                          ),
                          footKeys(context),
                        ],
                      ),
              ),
            ),
        ],
      ),
    );
  }

  Widget footKeys(BuildContext context) => Wrap(
    alignment: WrapAlignment.end,
    spacing: context.rem(DeckRem.space2),
    runSpacing: context.rem(DeckRem.space2),
    children: keys,
  );
}

/// A short text in a colour: what went wrong (`bad`), or a word to know.
Widget note(BuildContext context, String text, {bool bad = false, String? id}) => Padding(
  padding: EdgeInsets.symmetric(vertical: context.rem(DeckRem.space1)),
  child: Text(
    text,
    key: id == null ? null : ValueKey(id),
    style: DeckText.sans(context, color: bad ? context.tone.bad : context.tone.fgMuted),
  ),
);
