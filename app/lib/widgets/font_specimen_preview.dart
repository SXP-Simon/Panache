import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';
import '../models/settings.dart';
import '../models/upload.dart';
import '../services/font_preview_loader.dart';

final _runs = RegExp(r'([A-Za-z]+)|([0-9]+)|[^A-Za-z0-9]+');
// Match the engine's alphabetic Han characters, keeping variation selectors
// with their base glyph even when the sample also contains punctuation.
final _hanRuns = RegExp(
  r'(?:(?=\p{Alphabetic})\p{Script=Han}\p{Variation_Selector}*)+',
  unicode: true,
);

TextSpan buildMixedFontSpan({
  required String text,
  required String? primaryFamily,
  required String? latinFamily,
  required int latinScale,
  required bool latinDigits,
  required double baseFontSize,
  required Color inkColor,
}) {
  final style = TextStyle(
    fontFamily: primaryFamily,
    fontFamilyFallback: const [wenKaiFamily],
    fontSize: baseFontSize,
    color: inkColor.computeLuminance() > .82
        ? const Color(0xff23201b)
        : inkColor.withValues(alpha: inkColor.a.clamp(.85, 1.0)),
  );
  final latinStyle = style.copyWith(
    fontFamily: latinFamily ?? primaryFamily,
    fontSize: baseFontSize * latinScale / 100,
  );
  return TextSpan(
    style: style,
    children: [
      for (final match in _runs.allMatches(text))
        TextSpan(
          text: match[0],
          style: match[1] != null || (match[2] != null && latinDigits)
              ? latinStyle
              : style,
        ),
    ],
  );
}

/// Resolves each selection once, including when the requested asset is missing.
class PreviewFontFamilies extends StatefulWidget {
  const PreviewFontFamilies({
    super.key,
    this.fontName,
    this.fontFile,
    this.latinFont,
    required this.builder,
  });
  final String? fontName, latinFont;
  final Upload? fontFile;
  final Widget Function(String? primary, String? latin, bool loading) builder;
  @override
  State<PreviewFontFamilies> createState() => _PreviewFontFamiliesState();
}

class _PreviewFontFamiliesState extends State<PreviewFontFamilies> {
  Future<void>? pending;
  @override
  void initState() {
    super.initState();
    resolve();
  }

  @override
  void didUpdateWidget(PreviewFontFamilies oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.fontFile != oldWidget.fontFile ||
        widget.fontName != oldWidget.fontName ||
        widget.latinFont != oldWidget.latinFont) {
      resolve();
    }
  }

  void resolve() {
    final loader = FontPreviewLoader.instance;
    final jobs = [
      if ((widget.fontFile != null || (widget.fontName?.isNotEmpty ?? false)) &&
          loader.cachedPrimaryFamily(
                fontName: widget.fontName,
                fontFile: widget.fontFile,
              ) ==
              null)
        loader.loadPrimaryFont(
          fontName: widget.fontName,
          fontFile: widget.fontFile,
        ),
      if (latinFontAssetFiles.containsKey(widget.latinFont) &&
          loader.cachedLatinFamily(widget.latinFont) == null)
        loader.loadLatinFont(widget.latinFont),
    ];
    pending = jobs.isEmpty ? null : Future.wait(jobs);
  }

  @override
  Widget build(BuildContext context) => FutureBuilder<void>(
    future: pending,
    builder: (_, snapshot) {
      final loader = FontPreviewLoader.instance;
      return widget.builder(
        loader.cachedPrimaryFamily(
          fontName: widget.fontName,
          fontFile: widget.fontFile,
        ),
        loader.cachedLatinFamily(widget.latinFont),
        snapshot.connectionState == ConnectionState.waiting,
      );
    },
  );
}

class SpecimenSlip extends StatelessWidget {
  const SpecimenSlip({
    super.key,
    required this.text,
    required this.primaryFamily,
    required this.latinFamily,
    required this.latinScale,
    this.overallThickness = 0,
    this.hanThickness = 0,
    this.latinThickness = 0,
    this.digitThickness = 0,
    this.paperFontSize = 70,
    required this.latinDigits,
    required this.baseFontSize,
    required this.inkColor,
    required this.loading,
  });
  final String text;
  final String? primaryFamily, latinFamily;
  final double overallThickness,
      hanThickness,
      latinThickness,
      digitThickness,
      paperFontSize;
  final int latinScale;
  final double baseFontSize;
  final Color inkColor;
  final bool loading, latinDigits;

  Widget _sample() {
    final span = buildMixedFontSpan(
      text: text,
      primaryFamily: primaryFamily,
      latinFamily: latinFamily,
      latinScale: latinScale,
      latinDigits: latinDigits,
      baseFontSize: baseFontSize,
      inkColor: inkColor,
    );
    Widget line(TextSpan value) =>
        Text.rich(value, maxLines: 2, overflow: TextOverflow.ellipsis);
    if (overallThickness == 0 &&
        hanThickness == 0 &&
        latinThickness == 0 &&
        digitThickness == 0) {
      return line(span);
    }

    // Trace the same outlines without changing character advances. Keep
    // dstOut local so thinning never erases the paper or the ruled lines.
    final scale = paperFontSize.isFinite && paperFontSize > 0
        ? baseFontSize / paperFontSize
        : 1.0;
    TextSpan edge(String text, TextStyle style, double adjustment) {
      final offset = overallThickness + adjustment;
      final stroke = Paint()
        ..style = PaintingStyle.stroke
        ..strokeJoin = StrokeJoin.round
        ..strokeWidth = 2 * offset.abs() * scale
        ..blendMode = offset < 0 ? BlendMode.dstOut : BlendMode.srcOver
        ..color = offset == 0
            ? Colors.transparent
            : offset < 0
            ? const Color(0xb3000000)
            : style.color!;
      return TextSpan(
        text: text,
        style: style.copyWith(foreground: stroke),
      );
    }

    Iterable<TextSpan> edges(TextSpan run) sync* {
      final text = run.text!;
      final style = run.style!;
      final code = text.codeUnitAt(0);
      if (code >= 48 && code <= 57) {
        yield edge(text, style, digitThickness);
      } else if (code >= 65 && code <= 90 || code >= 97 && code <= 122) {
        yield edge(text, style, latinThickness);
      } else {
        var start = 0;
        if (hanThickness != 0) {
          for (final match in _hanRuns.allMatches(text)) {
            if (match.start > start) {
              yield edge(text.substring(start, match.start), style, 0);
            }
            yield edge(match[0]!, style, hanThickness);
            start = match.end;
          }
        }
        if (start < text.length) yield edge(text.substring(start), style, 0);
      }
    }

    return ClipRect(
      clipBehavior: Clip.antiAliasWithSaveLayer,
      child: Stack(
        children: [
          line(span),
          ExcludeSemantics(
            child: line(
              TextSpan(
                style: span.style,
                children: span.children!
                    .cast<TextSpan>()
                    .expand(edges)
                    .toList(),
              ),
            ),
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Container(
    constraints: const BoxConstraints(minHeight: 74),
    clipBehavior: Clip.antiAlias,
    decoration: BoxDecoration(
      color: const Color(0xfffaf6ed),
      borderRadius: BorderRadius.circular(12),
      border: Border.all(color: Theme.of(context).colorScheme.outlineVariant),
    ),
    child: CustomPaint(
      painter: const _Rules(),
      child: Stack(
        alignment: Alignment.centerLeft,
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
            child: AnimatedSwitcher(
              duration: const Duration(milliseconds: 180),
              child: KeyedSubtree(
                key: ValueKey((primaryFamily, latinFamily)),
                child: _sample(),
              ),
            ),
          ),
          if (loading || inkColor.computeLuminance() > .82)
            Positioned(
              right: 4,
              top: 4,
              child: loading
                  ? const SizedBox.square(
                      dimension: 12,
                      child: CircularProgressIndicator(strokeWidth: 1.5),
                    )
                  : Tooltip(
                      message: AppLocalizations.of(context)!.fontInkHint,
                      child: const Icon(
                        Icons.contrast,
                        size: 13,
                        color: Color(0xff746b59),
                      ),
                    ),
            ),
        ],
      ),
    ),
  );
}

class _Rules extends CustomPainter {
  const _Rules();
  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = const Color(0x99e4dccb)
      ..strokeWidth = .6;
    for (double y = 28; y < size.height; y += 28) {
      canvas.drawLine(Offset(0, y), Offset(size.width, y), paint);
    }
  }

  @override
  bool shouldRepaint(_Rules oldDelegate) => false;
}

class FontSpecimenPreview extends StatefulWidget {
  factory FontSpecimenPreview.fromSettings({
    required Key key,
    required Settings settings,
    required Upload? fontFile,
  }) => FontSpecimenPreview(
    key: key,
    fontName: settings.font,
    fontFile: fontFile,
    latinFont: settings.latinFont,
    latinScale: settings.latinScale,
    latinDigits: settings.latinDigits,
    overallThickness: settings.inkLook.thickness,
    hanThickness: settings.hanThickness,
    latinThickness: settings.latinThickness,
    digitThickness: settings.digitThickness,
    paperFontSize: double.tryParse(settings.values['font_size'] ?? '') ?? 70,
    inkColor: Color(settings.inkLook.color),
  );

  const FontSpecimenPreview({
    super.key,
    required this.fontName,
    this.fontFile,
    required this.latinFont,
    required this.latinScale,
    this.overallThickness = 0,
    this.hanThickness = 0,
    this.latinThickness = 0,
    this.digitThickness = 0,
    this.paperFontSize = 70,
    required this.latinDigits,
    required this.inkColor,
  });
  final String? fontName, latinFont;
  final Upload? fontFile;
  final double overallThickness,
      hanThickness,
      latinThickness,
      digitThickness,
      paperFontSize;
  final int latinScale;
  final bool latinDigits;
  final Color inkColor;
  @override
  State<FontSpecimenPreview> createState() => _FontSpecimenPreviewState();
}

class _FontSpecimenPreviewState extends State<FontSpecimenPreview> {
  String? sample;
  bool editing = false;

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context)!;
    final name = formatFontDisplayName(
      widget.fontFile?.name ?? widget.fontName ?? '',
    );
    final theme = Theme.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(
              child: Wrap(
                spacing: 6,
                runSpacing: 2,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  Text(l.fontSpecimenLabel, style: theme.textTheme.labelMedium),
                  if (name.isNotEmpty)
                    DecoratedBox(
                      decoration: BoxDecoration(
                        color: theme.colorScheme.secondaryContainer,
                        borderRadius: BorderRadius.circular(8),
                      ),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 6,
                          vertical: 2,
                        ),
                        child: Text(
                          [name, ?latinFonts[widget.latinFont]].join(' + '),
                          style: theme.textTheme.labelSmall?.copyWith(
                            color: theme.colorScheme.onSecondaryContainer,
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
            IconButton(
              tooltip: l.fontSpecimenEdit,
              onPressed: () => setState(() => editing = !editing),
              icon: Icon(editing ? Icons.check : Icons.edit_outlined, size: 18),
            ),
          ],
        ),
        PreviewFontFamilies(
          fontName: widget.fontName,
          fontFile: widget.fontFile,
          latinFont: widget.latinFont,
          builder: (primary, latin, loading) => SpecimenSlip(
            loading: loading,
            text: sample ?? l.fontSpecimenDefault,
            primaryFamily: primary,
            latinFamily: latin,
            latinScale: widget.latinScale,
            latinDigits: widget.latinDigits,
            baseFontSize: 24,
            overallThickness: widget.overallThickness,
            hanThickness: widget.hanThickness,
            latinThickness: widget.latinThickness,
            digitThickness: widget.digitThickness,
            paperFontSize: widget.paperFontSize,
            inkColor: widget.inkColor,
          ),
        ),
        if (editing)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: TextFormField(
              autofocus: true,
              initialValue: sample ?? l.fontSpecimenDefault,
              decoration: InputDecoration(labelText: l.fontSampleText),
              onChanged: (value) => setState(() => sample = value),
              onFieldSubmitted: (_) => setState(() => editing = false),
            ),
          ),
      ],
    );
  }
}
