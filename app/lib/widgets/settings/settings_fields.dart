import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/settings.dart';
import '../workbench_controls.dart';
import '../ink_parameter_controls.dart' show settingsSliderOverlay;
import 'validation_message.dart';

Widget settingsGroup(
  String id,
  String title,
  IconData icon,
  List<Widget> children, {
  bool expanded = false,
  bool collapsible = true,
}) {
  return SettingsGroup(
    key: PageStorageKey('settings-$id'),
    title: title,
    icon: icon,
    initiallyExpanded: collapsible ? expanded : null,
    children: children,
  );
}

/// Shared binding for settings fields. File and navigation actions stay with
/// the section that presents them.
class SettingsFields {
  const SettingsFields(
    this.settings,
    this.settingsRevision,
    this.locked,
    this.onEdited,
  );

  final Settings settings;
  final int settingsRevision;
  final bool locked;
  final VoidCallback onEdited;

  ValueChanged<T>? edited<T>(ValueChanged<T> change) => locked
      ? null
      : (value) {
          change(value);
          onEdited();
        };

  Widget settingSwitch(
    String title,
    bool value,
    ValueChanged<bool> change, {
    IconData? icon,
    String? subtitle,
  }) => SwitchListTile(
    contentPadding: EdgeInsets.zero,
    title: Text(title),
    subtitle: subtitle == null ? null : Text(subtitle),
    secondary: icon == null ? null : Icon(icon),
    value: value,
    onChanged: edited(change),
  );

  Widget parameterGrid(
    Iterable<Parameter> fields, {
    bool layoutSliders = false,
    ValueChanged<bool>? onDrag,
  }) => LayoutBuilder(
    builder: (context, constraints) {
      final minWidth = 140 * MediaQuery.textScalerOf(context).scale(1);
      final columns = constraints.maxWidth >= minWidth * 2 + 8 ? 2 : 1;
      return Wrap(
        spacing: 8,
        runSpacing: 12,
        children: [
          for (final p in fields)
            SizedBox(
              // TextField scroll offsets must not share the tile's stored bool.
              key: PageStorageKey('parameter-${p.key}'),
              width: (constraints.maxWidth - 8 * (columns - 1)) / columns,
              child: Semantics(
                identifier: p.key,
                child: SettingsFieldLabel(
                  label: Localizations.localeOf(context).languageCode == 'en'
                      ? p.en
                      : p.zh,
                  child: layoutSliders
                      ? _LayoutParameter(
                          key: ValueKey((p.key, settingsRevision)),
                          parameter: p,
                          value: settings.values[p.key]!,
                          revision: settingsRevision,
                          locked: locked,
                          validator: (s) => validateParameterField(
                            AppLocalizations.of(context)!,
                            Localizations.localeOf(context).languageCode,
                            settings,
                            p,
                            s,
                          ),
                          onDrag: onDrag,
                          onChanged: (raw) {
                            settings.values[p.key] = raw;
                            onEdited();
                          },
                        )
                      : TextFormField(
                          key: ValueKey(
                            p.key.startsWith('strikethrough_')
                                ? '${p.key}-$settingsRevision-${settings.strikethroughEnabled}'
                                : '${p.key}-$settingsRevision',
                          ),
                          initialValue: settings.values[p.key],
                          enabled:
                              !locked &&
                              (!p.key.startsWith('strikethrough_') ||
                                  settings.strikethroughEnabled),
                          keyboardType: const TextInputType.numberWithOptions(
                            decimal: true,
                          ),
                          validator: (s) => validateParameterField(
                            AppLocalizations.of(context)!,
                            Localizations.localeOf(context).languageCode,
                            settings,
                            p,
                            s,
                          ),
                          onChanged: (s) {
                            settings.values[p.key] = s;
                            onEdited();
                          },
                        ),
                ),
              ),
            ),
        ],
      );
    },
  );
}

/// The slider covers common values; the number field retains the full range.
class _LayoutParameter extends StatefulWidget {
  const _LayoutParameter({
    super.key,
    required this.parameter,
    required this.value,
    required this.revision,
    required this.locked,
    required this.validator,
    required this.onChanged,
    this.onDrag,
  });

  final Parameter parameter;
  final String value;
  final int revision;
  final bool locked;
  final FormFieldValidator<String> validator;
  final ValueChanged<String> onChanged;
  final ValueChanged<bool>? onDrag;

  @override
  State<_LayoutParameter> createState() => _LayoutParameterState();
}

class _LayoutParameterState extends State<_LayoutParameter> {
  late final _text = TextEditingController(text: widget.value);
  double? _dragMax;

  @override
  void didUpdateWidget(_LayoutParameter oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (_text.text != widget.value) _text.text = widget.value;
  }

  @override
  void dispose() {
    if (_dragMax != null) widget.onDrag?.call(false);
    _text.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final p = widget.parameter;
    final min = p.minimum.toDouble();
    final commonMax = switch (p.key) {
      'word_spacing' => 100.0,
      'line_spacing' => 400.0,
      _ => 256.0,
    };
    final value = int.tryParse(widget.value)?.toDouble() ?? min;
    final max = _dragMax ?? (value > commonMax ? value : commonMax);
    return Column(
      children: [
        TextFormField(
          key: ValueKey('${p.key}-${widget.revision}'),
          controller: _text,
          enabled: !widget.locked,
          keyboardType: TextInputType.number,
          validator: widget.validator,
          onChanged: widget.onChanged,
        ),
        settingsSliderOverlay(
          Slider(
            key: ValueKey('${p.key}-slider'),
            semanticFormatterCallback: (n) => n.round().toString(),
            min: min,
            max: max,
            value: value.clamp(min, max),
            divisions: (max - min).round().clamp(1, 1000),
            onChangeStart: (_) {
              _dragMax = max;
              widget.onDrag?.call(true);
            },
            onChanged: widget.locked
                ? null
                : (n) {
                    final raw = n.round().toString();
                    if (raw == _text.text) return;
                    _text.text = raw;
                    widget.onChanged(raw);
                  },
            onChangeEnd: (_) {
              _dragMax = null;
              widget.onDrag?.call(false);
            },
          ),
        ),
      ],
    );
  }
}

/// Labels participate in layout rather than painting above an outlined field.
/// This keeps them inside scrolling and animated expansion clip boundaries.
class SettingsFieldLabel extends StatelessWidget {
  const SettingsFieldLabel({
    super.key,
    required this.label,
    required this.child,
  });

  final String label;
  final Widget child;

  @override
  Widget build(BuildContext context) => Semantics(
    label: label,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ExcludeSemantics(
          child: Text(label, style: Theme.of(context).textTheme.labelLarge),
        ),
        const SizedBox(height: 6),
        child,
      ],
    ),
  );
}
