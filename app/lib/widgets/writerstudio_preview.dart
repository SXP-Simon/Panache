import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../l10n/app_localizations.dart';
import '../models/writerstudio_project.dart';

String _mm(double value) =>
    value.toStringAsFixed(2).replaceFirst(RegExp(r'\.?0+$'), '');

String _length(double mm) =>
    mm < 1000 ? '${_mm(mm)} mm' : '${(mm / 1000).toStringAsFixed(2)} m';

// The paper stays white in both themes. Keep the same swatches on the
// legend and the sheet, separate from orange pen-up travel.
extension on WriterStudioStrokeKind {
  Color get color => switch (this) {
    WriterStudioStrokeKind.native => const Color(0xff00745d),
    WriterStudioStrokeKind.centerline => const Color(0xff2549a0),
    WriterStudioStrokeKind.extra => const Color(0xffbc1d65),
  };

  String countLabel(AppLocalizations l, int count) => switch (this) {
    WriterStudioStrokeKind.native => l.plotNativeCount(count),
    WriterStudioStrokeKind.centerline => l.plotTracedCount(count),
    WriterStudioStrokeKind.extra => l.plotExtraCount(count),
  };
}

/// The point under the viewport centre, relative to the paper centre.
/// Retain only viewing choices when comparing pen settings, never old ink.
typedef WriterStudioInspection = ({
  int number,
  Size paperMm,
  double zoom,
  Offset offsetMm,
  bool travel,
  bool kinds,
});

/// Draw only the selected sheet. Zoom, travel lines and path colors are local
/// viewing choices. They never modify the project to save.
class WriterStudioPreview extends StatefulWidget {
  const WriterStudioPreview({
    super.key,
    required this.project,
    required this.penMm,
    this.initialPage = 0,
    this.inspection,
  });

  final WriterStudioProject project;
  final double penMm;
  final int initialPage;
  final WriterStudioInspection? inspection;

  @override
  WriterStudioPreviewState createState() => WriterStudioPreviewState();
}

class WriterStudioPreviewState extends State<WriterStudioPreview> {
  final _transform = TransformationController();
  late int _index = widget.initialPage;
  bool _travel = false, _showKinds = false;
  late _PagePaths _paths = _PagePaths(_page);
  Size _viewport = Size.zero;

  WriterStudioPage get _page => widget.project.pages[_index];
  WriterStudioPage get currentPage => _page;
  WriterStudioInspection? _restore;

  WriterStudioInspection? get inspection {
    if (_restore != null) return _restore;
    final fit = _paths.fit(_viewport);
    if (fit <= 0) return null;
    final center = _viewport.center(Offset.zero);
    return (
      number: _page.number,
      paperMm: Size(_page.widthMm, _page.heightMm),
      zoom: _transform.value.getMaxScaleOnAxis(),
      offsetMm: (_transform.toScene(center) - center) / fit,
      travel: _travel,
      kinds: _showKinds,
    );
  }

  @override
  void initState() {
    super.initState();
    final view = widget.inspection;
    if (view == null) return;
    final index = widget.project.pages.indexWhere(
      (page) =>
          page.number == view.number &&
          Size(page.widthMm, page.heightMm) == view.paperMm,
    );
    if (index < 0) return;
    _index = index;
    _travel = view.travel;
    _showKinds = view.kinds;
    _restore = view;
  }

  @override
  void didUpdateWidget(WriterStudioPreview oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.project != oldWidget.project) _showKinds = false;
    if (widget.project != oldWidget.project ||
        widget.initialPage != oldWidget.initialPage) {
      _restore = null;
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
      _restore = null;
      _index = index;
      _paths = _PagePaths(_page);
      _transform.value = Matrix4.identity();
    });
  }

  // Keep the usual 12× range. On long sheets aim for 12 logical pixels
  // per mm, so a 0.1 mm pen and a 0.2 mm gap can be inspected separately.
  double get _maxZoom {
    final fit = _paths.fit(_viewport);
    return fit > 0 ? (12 / fit).clamp(12.0, 48.0).ceilToDouble() : 12;
  }

  void _zoom(double step) {
    final center = _viewport.center(Offset.zero);
    _focus(
      _transform.value.getMaxScaleOnAxis() * step,
      _transform.toScene(center),
    );
  }

  void _focus(double requested, Offset scene) {
    final scale = requested.clamp(1.0, _maxZoom);
    final offset = _viewport.center(Offset.zero) - scene * scale;
    _transform.value = Matrix4.identity()
      ..translateByDouble(
        offset.dx.clamp(_viewport.width * (1 - scale), 0.0),
        offset.dy.clamp(_viewport.height * (1 - scale), 0.0),
        0,
        1,
      )
      ..scaleByDouble(scale, scale, scale, 1);
  }

  void _resize(Size size) {
    if (_viewport == size) return;
    final view = inspection;
    _viewport = size;
    if (view == null) return;
    // A parent may try several sizes in one frame. The matrix still belongs
    // to the last painted size, so keep its paper point until layout settles.
    _restore = view.zoom > 1 ? view : null;
    if (_restore == null || _paths.fit(size) <= 0) return;
    final matrix = _transform.value;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || _viewport != size || _restore != view) return;
      _restore = null;
      if (_transform.value == matrix) {
        _focus(
          view.zoom,
          size.center(Offset.zero) + view.offsetMm * _paths.fit(size),
        );
      }
    });
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => SingleChildScrollView(
      child: ConstrainedBox(
        constraints: BoxConstraints(minHeight: box.maxHeight),
        child: IntrinsicHeight(child: _sheet(narrow: box.maxWidth < 450)),
      ),
    ),
  );

  Widget _sheet({required bool narrow}) {
    final l = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    final c = theme.colorScheme;
    final page = _page;
    final count = widget.project.pages.length;
    final rawMeasurement = l.plotMeasure(
      _mm(page.widthMm),
      _mm(page.heightMm),
      _mm(widget.penMm),
    );
    final measurement = page.presetName == null
        ? rawMeasurement
        : '${page.presetName} · $rawMeasurement';
    final title = count == 1
        ? l.plotSheet(page.number)
        : '${_index + 1} / $count';
    final est = page.estimatedSeconds().round();
    final estText = est >= 60
        ? '${est ~/ 60}m ${(est % 60).toString().padLeft(2, '0')}s'
        : '${est}s';
    final metrics = [
      l.plotCount(page.strokes.length),
      l.plotInkLength(_length(page.penDownMm)),
      l.plotAirLength(_length(page.penUpMm)),
      l.plotEstTime(estText),
    ];
    final extra = page.extraStrokes;
    final native = page.nativeStrokes;
    final counts = <WriterStudioStrokeKind, int>{};
    if (page.strokeKinds != null && native != null && extra != null) {
      final traced = page.strokes.length - native - extra;
      if (native > 0) counts[WriterStudioStrokeKind.native] = native;
      if (traced > 0) counts[WriterStudioStrokeKind.centerline] = traced;
      if (extra > 0) counts[WriterStudioStrokeKind.extra] = extra;
    }
    final canColor = counts.length > 1;
    final colored = canColor && _showKinds;
    final compact = canColor && narrow;
    final padding = compact
        ? const EdgeInsets.symmetric(horizontal: 3, vertical: 4)
        : null;
    final compactLabel = compact ? theme.textTheme.labelMedium : null;
    final drawing = Semantics(
      label: [title, measurement, if (colored) l.plotKindsHint].join('  '),
      image: true,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(20),
        child: ColoredBox(
          color: c.surfaceContainerHighest,
          child: LayoutBuilder(
            builder: (context, bounds) {
              _resize(bounds.biggest);
              return InteractiveViewer(
                key: const ValueKey('plot-canvas'),
                transformationController: _transform,
                maxScale: _maxZoom,
                child: CustomPaint(
                  painter: _PlotPainter(_paths, widget.penMm, _travel, colored),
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
                Flexible(
                  child: Text(title, style: theme.textTheme.titleMedium),
                ),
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
        // Let the paper take all spare space. If labels wrap or text grows,
        // the whole sheet scrolls instead of shrinking the canvas below 310.
        Expanded(child: SizedBox(height: 310, child: drawing)),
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
                style: canColor
                    ? TextButton.styleFrom(
                        padding: const EdgeInsets.symmetric(horizontal: 4),
                      )
                    : null,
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
            Wrap(
              alignment: WrapAlignment.center,
              spacing: 6,
              children: [
                FilterChip(
                  key: const ValueKey('plot-travel'),
                  avatar: const Icon(Icons.route_outlined, size: 18),
                  label: Text(l.plotTravel),
                  padding: padding,
                  labelStyle: compactLabel,
                  labelPadding: canColor
                      ? const EdgeInsets.symmetric(horizontal: 3)
                      : null,
                  showCheckmark: false,
                  selected: _travel,
                  onSelected: (value) => setState(() => _travel = value),
                ),
                if (canColor)
                  FilterChip(
                    key: const ValueKey('plot-kinds'),
                    avatar: Icon(
                      colored ? Icons.palette : Icons.palette_outlined,
                      size: 18,
                    ),
                    label: Text(l.plotKinds),
                    padding: padding,
                    labelStyle: compactLabel,
                    tooltip: l.plotKindsHint,
                    labelPadding: const EdgeInsets.symmetric(horizontal: 3),
                    showCheckmark: false,
                    selected: colored,
                    onSelected: (value) => setState(() => _showKinds = value),
                  ),
              ],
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
        if (colored)
          Wrap(
            key: const ValueKey('plot-legend'),
            alignment: WrapAlignment.center,
            spacing: 14,
            runSpacing: 3,
            children: [
              for (final item in counts.entries)
                Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(
                      width: 12,
                      height: 12,
                      decoration: BoxDecoration(
                        color: item.key.color,
                        shape: BoxShape.circle,
                        border: Border.all(color: Colors.white),
                      ),
                    ),
                    const SizedBox(width: 4),
                    Flexible(
                      child: Text(
                        item.key.countLabel(l, item.value),
                        style: theme.textTheme.bodySmall,
                      ),
                    ),
                  ],
                ),
            ],
          )
        else if (native != null && extra != null)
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
              : colored
              ? l.plotKindsPreview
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
      lifts.moveTo(line[line.length - 2], line.last);
    }
  }
  final WriterStudioPage page;
  late final ink = _buildInk();
  late final bool hasWidths = page.strokeWidths.any((w) => w != null);
  final lifts = Path();
  double? _variablePenMm;
  List<({double width, _InkLayer layer})>? _variableBuckets;

  // Keep small pages in one path per layer for lower whole-page overhead.
  _InkLayer _inkLayer() => _InkLayer(page.strokes.length > 1024);

  _InkLayer _buildInk() {
    final layer = _inkLayer();
    for (final line in page.strokes) {
      layer.add(line);
    }
    return layer;
  }

  /// 将变宽笔画按量化宽度分桶（最多 20 档 + 1 档原生标称宽）预合并为少量 Path，
  /// 避免大工程预览在 UI 线程逐段发起几十万次 drawLine。
  List<({double width, _InkLayer layer})> variableInk(double penMm) {
    if (_variablePenMm == penMm && _variableBuckets != null) {
      return _variableBuckets!;
    }
    final minAllowed = penMm * 0.35;
    var minW = double.infinity;
    var maxW = -double.infinity;
    for (var i = 0; i < page.strokes.length; i++) {
      final line = page.strokes[i];
      final ws = i < page.strokeWidths.length ? page.strokeWidths[i] : null;
      if (ws == null || ws.length * 2 != line.length) continue;
      for (var j = 0; j + 1 < ws.length; j++) {
        final segW = math.max(minAllowed, 0.5 * (ws[j] + ws[j + 1]));
        if (segW < minW) minW = segW;
        if (segW > maxW) maxW = segW;
      }
    }
    final step = minW.isFinite
        ? math.max(0.05, (maxW - minW) / 19.0)
        : 0.05;
    final batch = page.strokes.length > 1024;
    final bucketLayers = List<_InkLayer?>.filled(20, null);
    final bucketSum = List<double>.filled(20, 0.0);
    final bucketCount = List<int>.filled(20, 0);
    _InkLayer? nominalLayer;

    for (var i = 0; i < page.strokes.length; i++) {
      final line = page.strokes[i];
      final ws = i < page.strokeWidths.length ? page.strokeWidths[i] : null;
      if (ws == null || ws.length * 2 != line.length) {
        (nominalLayer ??= _InkLayer(batch)).add(line);
        continue;
      }
      var curBucket = -1;
      var run = <double>[];
      void flushRun() {
        if (curBucket < 0 || run.length < 4) return;
        (bucketLayers[curBucket] ??= _InkLayer(batch)).add(run);
      }

      for (var j = 0; j + 1 < ws.length; j++) {
        final segW = math.max(minAllowed, 0.5 * (ws[j] + ws[j + 1]));
        final b = minW.isFinite
            ? ((segW - minW) / step).round().clamp(0, 19)
            : 0;
        bucketSum[b] += segW;
        bucketCount[b]++;
        if (b != curBucket) {
          flushRun();
          curBucket = b;
          run = [
            line[j * 2],
            line[j * 2 + 1],
            line[(j + 1) * 2],
            line[(j + 1) * 2 + 1],
          ];
        } else {
          run
            ..add(line[(j + 1) * 2])
            ..add(line[(j + 1) * 2 + 1]);
        }
      }
      flushRun();
    }

    final result = <({double width, _InkLayer layer})>[];
    if (nominalLayer != null) {
      result.add((width: penMm, layer: nominalLayer));
    }
    for (var b = 0; b < 20; b++) {
      final layer = bucketLayers[b];
      if (layer != null && bucketCount[b] > 0) {
        result.add((width: bucketSum[b] / bucketCount[b], layer: layer));
      }
    }
    _variablePenMm = penMm;
    _variableBuckets = result;
    return result;
  }

  double fit(Size size) => math.min(
    (size.width - 24) / page.widthMm,
    (size.height - 24) / page.heightMm,
  );

  // Materialize the diagnostic layers only when requested, for this page.
  late final byKind = _split();

  Map<WriterStudioStrokeKind, _InkLayer> _split() {
    final kinds = page.strokeKinds!;
    final layers = <WriterStudioStrokeKind, _InkLayer>{};
    for (var i = 0; i < kinds.length; i++) {
      layers.putIfAbsent(kinds[i], _inkLayer).add(page.strokes[i]);
    }
    return layers;
  }
}

// Consecutive strokes tend to be near each other after routing. Keeping
// small groups lets the rasterizer reject whole off-screen paths at high zoom.
class _InkLayer {
  _InkLayer(this.batch);
  // At the page limit this caps the default ink layer at 782 paths.
  static const _batchSize = 32;
  final bool batch;
  final _paths = <Path>[];
  int _count = 0;

  void add(List<double> line) {
    if (_paths.isEmpty || (batch && _count == _batchSize)) {
      _paths.add(Path());
      _count = 0;
    }
    _count++;
    final path = _paths.last;
    path.moveTo(line[0], line[1]);
    for (var i = 2; i < line.length; i += 2) {
      path.lineTo(line[i], line[i + 1]);
    }
  }

  void draw(Canvas canvas, Paint paint) {
    for (final path in _paths) {
      canvas.drawPath(path, paint);
    }
  }
}

class _PlotPainter extends CustomPainter {
  const _PlotPainter(this.paths, this.penMm, this.travel, this.colored);
  final _PagePaths paths;
  final double penMm;
  final bool travel, colored;

  @override
  void paint(Canvas canvas, Size size) {
    final page = paths.page;
    final scale = paths.fit(size);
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
    if (page.guide case final g? when g.style == 'lines') {
      final x0 = g.leftMargin.clamp(0.0, page.widthMm);
      final x1 = (page.widthMm - g.rightMargin).clamp(0.0, page.widthMm);
      if (x1 > x0 + 1e-6) {
        final yHead = page.heightMm - g.topMargin;
        final yMin = g.bottomMargin - 1e-6;
        final ruling = Path();
        for (var k = 0; k < 2000; k++) {
          final y = yHead - k * g.lineSpacing;
          if (y < yMin) break;
          final fy = page.heightMm - y;
          ruling.moveTo(x0, fy);
          ruling.lineTo(x1, fy);
        }
        canvas.drawPath(
          ruling,
          Paint()
            ..color = const Color(0x38417dc3)
            ..style = PaintingStyle.stroke
            ..strokeWidth = 1.2 / scale,
        );
      }
    }
    if (travel) {
      canvas.drawPath(
        paths.lifts,
        Paint()
          ..color = const Color(0x9fce5a1f)
          ..style = PaintingStyle.stroke
          ..strokeWidth = .19,
      );
    }
    final pen = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = penMm
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    if (colored) {
      // Show extra passes on top even where they touch a centerline.
      for (final kind in WriterStudioStrokeKind.values) {
        if (paths.byKind[kind] case final path?) {
          path.draw(canvas, pen..color = kind.color);
        }
      }
    } else if (paths.hasWidths) {
      // 笔压模式下按分桶预合并路径绘制变宽笔迹；无笔宽的原生线条保持标称笔宽。
      pen.color = const Color(0xff162f45);
      for (final bucket in paths.variableInk(penMm)) {
        bucket.layer.draw(canvas, pen..strokeWidth = bucket.width);
      }
    } else {
      paths.ink.draw(canvas, pen..color = const Color(0xff162f45));
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(_PlotPainter oldDelegate) =>
      oldDelegate.paths != paths ||
      oldDelegate.penMm != penMm ||
      oldDelegate.travel != travel ||
      oldDelegate.colored != colored;
}
