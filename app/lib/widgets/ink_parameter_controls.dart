import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';
import '../models/ink_page.dart';
import '../models/settings.dart';
import 'ink_color_control.dart';

class InkParameterControls extends StatelessWidget {
  const InkParameterControls({
    super.key,
    required this.look,
    required this.onChanged,
    required this.colorKey,
    this.thicknessAdjustments,
  });

  final InkLook look;
  final ValueChanged<InkLook>? onChanged;
  final Key colorKey;

  // Only the settings panel can regenerate glyphs. The quick preview
  // works on a flattened ink layer and only offers global adjustments.
  final Widget? thicknessAdjustments;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    return Column(
      children: [
        InkColorControl(
          key: colorKey,
          color: Color(look.color),
          onChanged: onChanged == null
              ? null
              : (color) => onChanged!((
                  opacity: look.opacity,
                  thickness: look.thickness,
                  softness: look.softness,
                  color: color.toARGB32(),
                )),
        ),
        for (final (i, label, id, value) in [
          (0, l.inkOpacity, 'ink-opacity', look.opacity.toDouble()),
          (1, l.inkThickness, 'ink-thickness', look.thickness),
          (2, l.inkSoftness, 'ink-softness', look.softness),
        ]) ...[
          NumericSlider(
            label: label,
            id: id,
            value: value,
            parameter: inkParameters[i],
            unit: i == 0 ? '%' : 'px',
            onChanged: onChanged == null
                ? null
                : (next) => onChanged!((
                    opacity: i == 0 ? next.round() : look.opacity,
                    thickness: i == 1 ? next : look.thickness,
                    softness: i == 2 ? next : look.softness,
                    color: look.color,
                  )),
          ),
          if (i == 1) ?thicknessAdjustments,
        ],
      ],
    );
  }
}

class NumericSlider extends StatefulWidget {
  const NumericSlider({
    super.key,
    required this.label,
    required this.id,
    required this.value,
    required this.parameter,
    required this.unit,
    required this.onChanged,
  });

  final String label, id, unit;
  final double value;
  final Parameter parameter;
  final ValueChanged<double>? onChanged;

  @override
  State<NumericSlider> createState() => _NumericSliderState();
}

class _NumericSliderState extends State<NumericSlider> {
  late final _controller = TextEditingController(text: formatted);
  late final _focus = FocusNode()..addListener(_resetOnBlur);

  int get digits => widget.parameter.fractionalInk ? 1 : 0;
  String get formatted => widget.value.toStringAsFixed(digits);

  void _resetOnBlur() {
    if (!_focus.hasFocus) _controller.text = formatted;
  }

  @override
  void didUpdateWidget(covariant NumericSlider oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.value != widget.value && !_focus.hasFocus) {
      _controller.text = formatted;
    }
  }

  @override
  void dispose() {
    _focus.dispose();
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final min = widget.parameter.minimum.toDouble();
    final max = widget.parameter.maximum!.toDouble();
    final theme = Theme.of(context);
    final numberStyle = theme.textTheme.bodyLarge!;
    final numberLength = math.max(
      min.toStringAsFixed(digits).length,
      max.toStringAsFixed(digits).length,
    );
    // Reserve space for the signed value, suffix, caret and input padding.
    final em = MediaQuery.textScalerOf(context).scale(numberStyle.fontSize!);
    final numberWidth = 24 + em * (numberLength + widget.unit.length + 1);
    final multiplier = digits == 0 ? 1 : 10;
    final slider = Semantics(
      label: widget.label,
      child: Slider(
        key: ValueKey(widget.id),
        min: min,
        max: max,
        divisions: ((max - min) * multiplier).round(),
        value: widget.value,
        label: formatted,
        onChanged: widget.onChanged == null
            ? null
            : (value) {
                final next = (value * multiplier).round() / multiplier;
                _controller.text = next.toStringAsFixed(digits);
                widget.onChanged!(next);
              },
      ),
    );
    return Padding(
      padding: const EdgeInsets.only(top: 6),
      child: Column(
        children: [
          OverflowBar(
            alignment: MainAxisAlignment.spaceBetween,
            overflowAlignment: OverflowBarAlignment.end,
            spacing: 8,
            children: [
              Text(widget.label),
              SizedBox(
                width: numberWidth,
                child: Semantics(
                  label: widget.label,
                  child: TextField(
                    key: ValueKey('${widget.id}-number'),
                    controller: _controller,
                    focusNode: _focus,
                    enabled: widget.onChanged != null,
                    style: widget.onChanged == null
                        ? null
                        : numberStyle.copyWith(
                            color: theme.colorScheme.secondary,
                          ),
                    keyboardType: TextInputType.numberWithOptions(
                      decimal: digits > 0,
                      signed: min < 0,
                    ),
                    textAlign: TextAlign.end,
                    decoration: InputDecoration(
                      isDense: true,
                      contentPadding: const EdgeInsets.symmetric(
                        horizontal: 8,
                        vertical: 10,
                      ),
                      suffixText: widget.unit,
                    ),
                    onChanged: (raw) {
                      if (widget.parameter.accepts(raw)) {
                        widget.onChanged?.call(double.parse(raw));
                      }
                    },
                  ),
                ),
              ),
            ],
          ),
          settingsSliderOverlay(slider),
        ],
      ),
    );
  }
}

// Keep the SDK's value-indicator portal in the slider's semantics subtree
// when the settings pane is hidden on Windows.
Widget settingsSliderOverlay(Widget slider) =>
    !kIsWeb && defaultTargetPlatform == TargetPlatform.windows
    ? Overlay.wrap(
        alwaysSizeToContent: true,
        clipBehavior: Clip.none,
        child: slider,
      )
    : slider;
