import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';
import '../models/writerstudio_project.dart';

String _mm(double value) =>
    value.toStringAsFixed(2).replaceFirst(RegExp(r'\.?0+$'), '');

String _length(double mm) =>
    mm < 1000 ? '${_mm(mm)} mm' : '${(mm / 1000).toStringAsFixed(2)} m';

/// Draw only the selected sheet. Zooming and showing lifts are local actions;
/// neither one changes the project to save.
class WriterStudioPreview extends StatefulWidget {
  const WriterStudioPreview({
    super.key,
    required this.project,
    required this.penMm,
    this.initialPage = 0,
  });

  final WriterStudioProject project;
  final double penMm;
  final int initialPage;

  @override
  State<WriterStudioPreview> createState() => _WriterStudioPreviewState();
}

class _WriterStudioPreviewState extends State<WriterStudioPreview> {
  final _transform = TransformationController();
  late int _index = widget.initialPage;
  bool _travel = false;
  late _PagePaths _paths = _PagePaths(_page);
  Size _viewport = Size.zero;

  WriterStudioPage get _page => widget.project.pages[_index];

  @override
  void didUpdateWidget(WriterStudioPreview oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.project != oldWidget.project ||
        widget.initialPage != oldWidget.initialPage) {
      _index = widget.initialPage;
      _paths = _PagePaths(_page);
      _transform.value = Matrix4.identity();
    }
  }

  @override
  void dispose() {
    _transform.dispose();
    super.dispose();
  }

  void _move(int index) {
    setState(() {
      _index = index;
      _paths = _PagePaths(_page);
      _transform.value = Matrix4.identity();
    });
  }

  void _zoom(double step) {
    final center = _viewport.center(Offset.zero);
    final scale = (_transform.value.getMaxScaleOnAxis() * step).clamp(
      1.0,
      12.0,
    );
    final offset = center - _transform.toScene(center) * scale;
    _transform.value = Matrix4.identity()
      ..translateByDouble(
        offset.dx.clamp(_viewport.width * (1 - scale), 0.0),
        offset.dy.clamp(_viewport.height * (1 - scale), 0.0),
        0,
        1,
      )
      ..scaleByDouble(scale, scale, scale, 1);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      // Large text can move controls onto extra rows. Keep a usable drawing
      // area and let the measurements scroll instead of clipping the preview.
      if (box.maxHeight < 380 ||
          MediaQuery.textScalerOf(context).scale(16) > 19) {
        return SingleChildScrollView(child: _sheet(scrollable: true));
      }
      return _sheet(scrollable: false);
    },
  );

  Widget _sheet({required bool scrollable}) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    final c = theme.colorScheme;
    final page = _page;
    final count = widget.project.pages.length;
    final measurement = l.plotMeasure(
      _mm(page.widthMm),
      _mm(page.heightMm),
      _mm(widget.penMm),
    );
    final title = count == 1
        ? l.plotSheet(page.number)
        : '${_index + 1} / $count';
    final metrics = [
      l.plotCount(page.strokes.length),
      l.plotInkLength(_length(page.penDownMm)),
      l.plotAirLength(_length(page.penUpMm)),
    ];
    final extra = page.extraStrokes;
    final native = page.nativeStrokes;
    final drawing = Semantics(
      label: '$title  $measurement',
      image: true,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(20),
        child: ColoredBox(
          color: c.surfaceContainerHighest,
          child: LayoutBuilder(
            builder: (context, bounds) {
              _viewport = bounds.biggest;
              return InteractiveViewer(
                key: const ValueKey('plot-canvas'),
                transformationController: _transform,
                maxScale: 12,
                child: CustomPaint(
                  painter: _PlotPainter(_paths, widget.penMm, _travel),
                  size: bounds.biggest,
                ),
              );
            },
          ),
        ),
      ),
    );
    return Column(
      children: [
        Wrap(
          alignment: WrapAlignment.center,
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: 12,
          children: [
            Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (count > 1)
                  IconButton(
                    key: const ValueKey('plot-previous'),
                    onPressed: _index > 0 ? () => _move(_index - 1) : null,
                    icon: const Icon(Icons.chevron_left),
                    tooltip: l.previousPage,
                  ),
                Text(title, style: theme.textTheme.titleMedium),
                if (count > 1)
                  IconButton(
                    key: const ValueKey('plot-next'),
                    onPressed: _index < count - 1
                        ? () => _move(_index + 1)
                        : null,
                    icon: const Icon(Icons.chevron_right),
                    tooltip: l.nextPage,
                  ),
              ],
            ),
            Text(measurement, style: theme.textTheme.bodyMedium),
          ],
        ),
        const SizedBox(height: 8),
        scrollable
            ? SizedBox(height: 310, child: drawing)
            : Expanded(child: drawing),
        const SizedBox(height: 4),
        Wrap(
          alignment: WrapAlignment.center,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            IconButton(
              key: const ValueKey('plot-zoom-out'),
              onPressed: () => _zoom(1 / 1.6),
              icon: const Icon(Icons.remove_circle_outline),
              tooltip: l.previewZoomOut,
            ),
            ValueListenableBuilder(
              valueListenable: _transform,
              builder: (context, matrix, _) => TextButton.icon(
                key: const ValueKey('plot-fit'),
                onPressed: () => _transform.value = Matrix4.identity(),
                icon: const Icon(Icons.fit_screen_outlined),
                label: Tooltip(
                  message: l.resetPreviewZoom,
                  child: Text('${(matrix.getMaxScaleOnAxis() * 100).round()}%'),
                ),
              ),
            ),
            IconButton(
              key: const ValueKey('plot-zoom-in'),
              onPressed: () => _zoom(1.6),
              icon: const Icon(Icons.add_circle_outline),
              tooltip: l.previewZoomIn,
            ),
            FilterChip(
              key: const ValueKey('plot-travel'),
              avatar: const Icon(Icons.route_outlined, size: 18),
              label: Text(l.plotTravel),
              showCheckmark: false,
              selected: _travel,
              onSelected: (value) => setState(() => _travel = value),
            ),
          ],
        ),
        Wrap(
          alignment: WrapAlignment.center,
          spacing: 15,
          runSpacing: 4,
          children: [
            for (final metric in metrics)
              Text(metric, style: theme.textTheme.labelLarge),
          ],
        ),
        if (native != null && extra != null)
          Text(
            l.plotSources(native, page.strokes.length - native - extra, extra),
            textAlign: TextAlign.center,
            style: theme.textTheme.bodySmall?.copyWith(
              color: c.onSurfaceVariant,
            ),
          ),
        const SizedBox(height: 4),
        Text(
          page.nearEdge
              ? l.plotEdge
              : _travel
              ? l.plotTravelHelp
              : l.plotSimulated,
          textAlign: TextAlign.center,
          style: theme.textTheme.bodySmall?.copyWith(
            color: page.nearEdge ? c.error : c.onSurfaceVariant,
          ),
        ),
      ],
    );
  }
}

class _PagePaths {
  _PagePaths(this.page) {
    for (final line in page.strokes) {
      if (line != page.strokes.first) lifts.lineTo(line[0], line[1]);
      ink.moveTo(line[0], line[1]);
      for (var i = 2; i < line.length; i += 2) {
        ink.lineTo(line[i], line[i + 1]);
      }
      lifts.moveTo(line[line.length - 2], line.last);
    }
  }
  final WriterStudioPage page;
  final ink = Path();
  final lifts = Path();
}

class _PlotPainter extends CustomPainter {
  const _PlotPainter(this.paths, this.penMm, this.travel);
  final _PagePaths paths;
  final double penMm;
  final bool travel;

  @override
  void paint(Canvas canvas, Size size) {
    final page = paths.page;
    final scale = math.min(
      (size.width - 24) / page.widthMm,
      (size.height - 24) / page.heightMm,
    );
    if (scale <= 0) return;
    final paper = Rect.fromCenter(
      center: size.center(Offset.zero),
      width: page.widthMm * scale,
      height: page.heightMm * scale,
    );
    canvas.drawShadow(Path()..addRect(paper), Colors.black38, 4, false);
    canvas.drawRect(paper, Paint()..color = Colors.white);
    canvas.save();
    canvas.clipRect(paper);
    canvas.translate(paper.left, paper.top);
    canvas.scale(scale);
    if (travel) {
      canvas.drawPath(
        paths.lifts,
        Paint()
          ..color = const Color(0x9fce5a1f)
          ..style = PaintingStyle.stroke
          ..strokeWidth = .19,
      );
    }
    canvas.drawPath(
      paths.ink,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = penMm
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round
        ..color = const Color(0xff162f45),
    );
    canvas.restore();
  }

  @override
  bool shouldRepaint(_PlotPainter oldDelegate) =>
      oldDelegate.paths != paths ||
      oldDelegate.penMm != penMm ||
      oldDelegate.travel != travel;
}
