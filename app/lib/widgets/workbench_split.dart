import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../l10n/app_localizations.dart';

/// The navigation rail stays fixed while the active tool and preview share space.
class WorkbenchSplit extends StatefulWidget {
  const WorkbenchSplit({
    super.key,
    required this.navigationWidth,
    required this.defaultWidth,
    required this.paneWidth,
    required this.onChanged,
    required this.tools,
    required this.preview,
  });

  final double navigationWidth, defaultWidth;
  final double? paneWidth;
  final ValueChanged<double?>? onChanged;
  final Widget tools, preview;

  @override
  State<WorkbenchSplit> createState() => _WorkbenchSplitState();
}

class _WorkbenchSplitState extends State<WorkbenchSplit> {
  static const _handle = 24.0;
  static const _minPane = 260.0;
  static const _minPreview = 460.0;
  static const _step = 20.0;
  final _focus = FocusNode();
  bool _highlight = false;
  double? _dragWidth;

  @override
  void dispose() {
    _focus.dispose();
    super.dispose();
  }

  void _commit(double? width) {
    setState(() => _dragWidth = null);
    widget.onChanged?.call(width);
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final colors = Theme.of(context).colorScheme;
    return LayoutBuilder(
      builder: (context, bounds) {
        final maxPane = math.max(
          _minPane,
          bounds.maxWidth - widget.navigationWidth - _handle - _minPreview,
        );
        // Resizing the window only clamps the visible pane. Keep the saved width.
        double limit(double width) => width.clamp(_minPane, maxPane);
        final width = limit(
          _dragWidth ?? widget.paneWidth ?? widget.defaultWidth,
        );
        void adjust(double delta) {
          final next = limit(width + delta);
          if (next != width) _commit(next);
        }

        void reset() => _commit(null);
        final active = _highlight || _focus.hasFocus || _dragWidth != null;

        return Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SizedBox(
              width: widget.navigationWidth + width,
              child: widget.tools,
            ),
            Semantics(
              slider: true,
              label: l.paneWidth,
              hint: l.resizePane,
              value: width.round().toString(),
              increasedValue: limit(width + _step).round().toString(),
              decreasedValue: limit(width - _step).round().toString(),
              onIncrease: width < maxPane ? () => adjust(_step) : null,
              onDecrease: width > _minPane ? () => adjust(-_step) : null,
              onTap: reset,
              child: CallbackShortcuts(
                bindings: {
                  const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
                      adjust(-_step),
                  const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
                      adjust(_step),
                  const SingleActivator(LogicalKeyboardKey.enter): reset,
                },
                child: FocusableActionDetector(
                  focusNode: _focus,
                  mouseCursor: SystemMouseCursors.resizeColumn,
                  onFocusChange: (_) => setState(() {}),
                  onShowHoverHighlight: (value) =>
                      setState(() => _highlight = value),
                  child: Tooltip(
                    message: l.resizePane,
                    excludeFromSemantics: true,
                    child: GestureDetector(
                      key: const ValueKey('workbench-divider'),
                      behavior: HitTestBehavior.opaque,
                      excludeFromSemantics: true,
                      dragStartBehavior: DragStartBehavior.down,
                      onTap: _focus.requestFocus,
                      onDoubleTap: reset,
                      onHorizontalDragUpdate: (details) => setState(() {
                        _dragWidth = limit(
                          (_dragWidth ?? width) + details.delta.dx,
                        );
                      }),
                      onHorizontalDragCancel: () =>
                          setState(() => _dragWidth = null),
                      onHorizontalDragEnd: (_) {
                        if (_dragWidth != null) _commit(_dragWidth);
                      },
                      child: SizedBox(
                        width: _handle,
                        child: Center(
                          child: Container(
                            width: active ? 6 : 4,
                            height: 64,
                            decoration: BoxDecoration(
                              color: active
                                  ? colors.primary
                                  : colors.outlineVariant,
                              borderRadius: BorderRadius.circular(4),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
            Expanded(child: widget.preview),
          ],
        );
      },
    );
  }
}
