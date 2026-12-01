import 'dart:async';
import 'dart:typed_data';
import 'package:flutter/material.dart';
import '../../../l10n/app_localizations.dart';
import '../../../services/workspace.dart';
import '../../../tex_packages/handwritten_specimen.dart';
import 'studio_widgets.dart';

class HandwrittenPreview extends StatefulWidget {
  const HandwrittenPreview({
    super.key,
    required this.workspace,
    required this.output,
    required this.available,
  });
  final Workspace? workspace;
  final String output;
  final bool available;
  @override
  State<HandwrittenPreview> createState() => _HandwrittenPreviewState();
}

class _HandwrittenPreviewState extends State<HandwrittenPreview> {
  Timer? debounce;
  int revision = 0;
  Uint8List? bytes;
  bool failed = false;
  bool get ready => widget.available && widget.output.trim().isNotEmpty;
  @override
  void initState() {
    super.initState();
    schedule();
  }

  @override
  void didUpdateWidget(HandwrittenPreview old) {
    super.didUpdateWidget(old);
    if (old.workspace != widget.workspace ||
        old.output != widget.output ||
        old.available != widget.available) {
      schedule();
    }
  }

  void schedule({bool immediate = false}) {
    debounce?.cancel();
    final current = ++revision;
    bytes = null;
    failed = false;
    if (!ready) return;
    if (immediate) {
      render(current);
    } else {
      debounce = Timer(
        const Duration(milliseconds: 450),
        () => render(current),
      );
    }
  }

  Future<void> render(int current) async {
    bool active() =>
        mounted &&
        current == revision &&
        widget.workspace!.connected &&
        widget.workspace!.generation.available;
    if (!active()) return;
    try {
      final page = await renderHandwrittenSpecimen(
        widget.workspace!,
        widget.output,
        isCurrent: active,
      );
      if (active()) setState(() => bytes = page);
    } catch (_) {
      if (active()) setState(() => failed = true);
    }
  }

  @override
  void dispose() {
    debounce?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    return StudioCard(
      l.texHandwrittenPreview,
      [
        Container(
          alignment: Alignment.center,
          padding: const EdgeInsets.all(12),
          height: 150,
          decoration: BoxDecoration(
            color: ready
                ? const Color(0xfffaf6ed)
                : Theme.of(context).colorScheme.surfaceContainerLowest,
            border: Border.all(
              color: Theme.of(context).colorScheme.outlineVariant,
            ),
            borderRadius: BorderRadius.circular(12),
            boxShadow: const [
              BoxShadow(
                color: Color(0x12000000),
                blurRadius: 4,
                offset: Offset(0, 2),
              ),
            ],
          ),
          child: !widget.available
              ? Text(l.texHandwrittenOffline, textAlign: TextAlign.center)
              : !ready
              ? Text(l.texNoFormula)
              : failed
              ? Text(
                  l.texPreviewFailed,
                  style: const TextStyle(color: Colors.black87),
                )
              : bytes == null
              ? const CircularProgressIndicator(strokeWidth: 2)
              : SizedBox.expand(
                  child: Image.memory(
                    bytes!,
                    fit: BoxFit.contain,
                    errorBuilder: (_, _, _) => Text(
                      l.texPreviewFailed,
                      style: const TextStyle(color: Colors.black87),
                    ),
                  ),
                ),
        ),
      ],
      action: widget.available
          ? IconButton(
              tooltip: l.texRefreshPreview,
              icon: const Icon(Icons.refresh),
              onPressed: ready
                  ? () => setState(() => schedule(immediate: true))
                  : null,
            )
          : null,
    );
  }
}
