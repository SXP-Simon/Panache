import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'paper_exif.dart';
import 'rgba_png.dart';

import '../models/fine_edit.dart';
import '../models/fine_transform.dart';
import '../models/ink_page.dart';
import 'ink_effects.dart';

class FinePose {
  FinePose(FineGlyph glyph, FineAdjustment? edit)
    : scale = (edit?.scale ?? 100) / 100,
      origin = ui.Offset(
        glyph.x + glyph.width / 2 + (edit?.dx ?? 0),
        glyph.y + glyph.height / 2 + (edit?.dy ?? 0),
      ),
      angle = (edit?.angle ?? 0) * math.pi / 180 {
    cos = math.cos(angle);
    sin = math.sin(angle);
    final warp = edit?.warp;
    if (warp != null) {
      final corners = fineCorners(glyph.width, glyph.height, scale, cos, sin);
      if (fineWarpFits(warp, corners)) {
        final m = [...coefficients(warp), 1.0];
        ui.Rect projectedBounds(List<ui.Offset> points) => points
            .map((point) => origin + mapFinePoint(m, point))
            .map((point) => ui.Rect.fromPoints(point, point))
            .reduce((a, b) => a.expandToInclude(b));
        final padded = fineCorners(
          glyph.width + 1,
          glyph.height + 1,
          scale,
          cos,
          sin,
        );
        center = origin + mapFinePoint(m, ui.Offset.zero);
        bounds = projectedBounds(corners);
        paintBounds = fineWarpFits(warp, padded)
            ? projectedBounds(padded)
            : bounds;
        projection = m;
        inverse = inverseFineWarp(warp);
        return;
      }
    }
    center = origin;
    projection = inverse = null;
    bounds = ui.Rect.fromCenter(
      center: center,
      width: scale * (cos.abs() * glyph.width + sin.abs() * glyph.height),
      height: scale * (sin.abs() * glyph.width + cos.abs() * glyph.height),
    );
    paintBounds = aligned
        ? bounds
        : bounds.inflate(scale * (cos.abs() + sin.abs()) / 2);
  }
  final double scale, angle;
  final ui.Offset origin;
  late final ui.Offset center;
  late final List<double>? projection, inverse;
  late final double cos, sin;
  late final ui.Rect bounds, paintBounds;
  bool get aligned => inverse == null && scale == 1 && angle == 0;

  bool hit(FineGlyph glyph, ui.Offset point) {
    if (!bounds.contains(point)) return false;
    final warp = inverse;
    if (warp == null) return true;
    final at = mapFinePoint(warp, point - origin);
    return (at.dx * cos + at.dy * sin).abs() <= glyph.width * scale / 2 &&
        (-at.dx * sin + at.dy * cos).abs() <= glyph.height * scale / 2;
  }
}

typedef FineFrame = ({
  ui.Image image,
  Map<int, FineAdjustment> edits,
  InkLook look,
});

typedef _Shape = ({
  double thickness,
  double softness,
  int opacity,
  FineOpacityRamp? ramp,
});

typedef _Mask = ({_Shape shape, Uint8List base, Uint8List pixels});

_Shape _shape(InkLook look, FineAdjustment? edit) => (
  opacity: edit?.opacity ?? 100,
  ramp: edit?.opacityRamp,
  thickness: (look.thickness + (edit?.thickness ?? 0) / 10).clamp(-2.0, 2.0),
  softness: (look.softness + (edit?.softness ?? 0) / 10).clamp(0.0, 2.0),
);

int _sample(Uint8List mask, int width, int height, double x, double y) {
  final ix = x.floor(), iy = y.floor();
  final fx = x - ix, fy = y - iy;
  int tap(int x, int y) =>
      x >= 0 && y >= 0 && x < width && y < height ? mask[y * width + x] : 0;
  final top = tap(ix, iy) * (1 - fx) + tap(ix + 1, iy) * fx;
  final bottom = tap(ix, iy + 1) * (1 - fx) + tap(ix + 1, iy + 1) * fx;
  return (top * (1 - fy) + bottom * fy).round();
}

ui.Rect _roundOut(ui.Rect rect) => ui.Rect.fromLTRB(
  rect.left.floorToDouble(),
  rect.top.floorToDouble(),
  rect.right.ceilToDouble(),
  rect.bottom.ceilToDouble(),
);

// Tight patches inside a bounded grid keep distant ink independent. Dense
// selections share a picture per occupied cell (at most 16 x 16 per page).
class _FinePatchGrid {
  _FinePatchGrid(ui.Rect page, ui.Rect clip)
    : visible = _roundOut(clip.intersect(page)).intersect(page),
      cellSize = math.max(
        (page.longestSide / 16).ceil(),
        math.min(256, (page.longestSide / 2).ceil()),
      );

  final ui.Rect visible;
  final int cellSize;
  final patches = <(int, int), _FinePatch>{};

  Iterable<(int, int)> cells(ui.Rect rect) sync* {
    final area = rect.intersect(visible);
    if (area.isEmpty) return;
    final right = (area.right / cellSize).ceil();
    final bottom = (area.bottom / cellSize).ceil();
    for (var y = area.top ~/ cellSize; y < bottom; y++) {
      for (var x = area.left ~/ cellSize; x < right; x++) {
        yield (x, y);
      }
    }
  }

  void mark(ui.Rect bounds) {
    // The extra paper pixel covers filtered screen pixels just outside the ink.
    final dirty = _roundOut(bounds).inflate(1).intersect(visible);
    for (final cell in cells(dirty)) {
      final (x, y) = cell;
      final tile = ui.Rect.fromLTWH(
        (x * cellSize).toDouble(),
        (y * cellSize).toDouble(),
        cellSize.toDouble(),
        cellSize.toDouble(),
      );
      final part = dirty.intersect(tile);
      final patch = patches[cell];
      if (patch == null) {
        patches[cell] = _FinePatch(part);
      } else {
        patch.bounds = patch.bounds.expandToInclude(part);
      }
    }
  }

  Iterable<_FinePatch> plan() {
    if (patches.length < 2) return patches.values;
    var union = patches.values.first.bounds;
    var area = 0.0;
    for (final patch in patches.values) {
      union = union.expandToInclude(patch.bounds);
      area += patch.bounds.width * patch.bounds.height;
    }
    // CanvasKit synchronizes each readback. Beyond the basic 25% allowance,
    // spend up to 64 x 64 extra pixels per readback saved, capped at 50% total.
    final extra = math.min(area * .25, (patches.length - 1) * 4096);
    if (union.width * union.height <= area * 1.25 + extra &&
        union.longestSide <= 4096) {
      return [_FinePatch(union)];
    }
    return patches.values;
  }

  Iterable<_FinePatch> candidates(ui.Rect bounds) sync* {
    for (final cell in cells(bounds.inflate(1))) {
      final patch = patches[cell];
      if (patch != null) yield patch;
    }
  }
}

class _FinePatch {
  _FinePatch(this.bounds);

  ui.Rect bounds;
  late final ui.Rect samples;
  late final ui.PictureRecorder recorder;
  late final ui.Canvas canvas;

  void begin(ui.Image paper, ui.Rect page) {
    // Each patch has its own extra source texel across cell and viewport seams.
    samples = bounds.inflate(1).intersect(page);
    recorder = ui.PictureRecorder();
    canvas = ui.Canvas(recorder)
      ..translate(-samples.left, -samples.top)
      ..drawImage(paper, ui.Offset.zero, ui.Paint());
  }

  void draw(ui.Canvas target, ui.Paint display) {
    final picture = recorder.endRecording();
    final image = picture.toImageSync(
      samples.width.toInt(),
      samples.height.toInt(),
    );
    picture.dispose();
    target.save();
    target.clipRect(bounds, doAntiAlias: false);
    target.drawImage(image, samples.topLeft, display);
    target.restore();
    image.dispose();
  }
}

/// The atlas is decoded once while moving glyphs. Clipboard and exports use
/// identical integer compositing in page pixels, independent of device zoom.
class FineRaster {
  FineRaster._(this.paper, this.page, this._pixels, this._width) {
    // Filtered atlas draws may read beyond a source rectangle. Reserve a transparent
    // texel around each slot even when the incoming packet packs glyphs edge-to-edge.
    _displayWidth = _width + 2;
    var x = 0, y = 0, row = 0;
    for (final glyph in page.glyphs) {
      if (x + glyph.width + 2 > _displayWidth) {
        x = 0;
        y += row;
        row = 0;
      }
      _slots[glyph.id] = (x: x + 1, y: y + 1);
      x += glyph.width + 2;
      row = math.max(row, glyph.height + 2);
    }
    _displayPixels = Uint8List(_displayWidth * math.max<int>(1, y + row) * 4);
  }
  final ui.Image paper;
  final FinePage page;
  final Uint8List _pixels;
  final int _width;
  late final Uint8List _displayPixels;
  late final int _displayWidth;
  final _slots = <int, ({int x, int y})>{};
  final _masks = <int, _Mask>{};
  InkLook? _look;
  ui.Image? _displayAtlas;
  bool _disposed = false;

  static Future<FineRaster> decode(InkPage page) async {
    final paper = await decodeInkImage(page.paper);
    try {
      final model = page.fine!;
      final atlas = await decodeInkImage(model.atlas);
      try {
        for (final glyph in model.glyphs) {
          if (glyph.ax + glyph.width > atlas.width ||
              glyph.ay + glyph.height > atlas.height) {
            throw const FormatException('Glyph outside fine edit atlas');
          }
        }
        final raw = (await atlas.toByteData(
          format: ui.ImageByteFormat.rawRgba,
        ))!.buffer.asUint8List();
        final coverage = Uint8List(atlas.width * atlas.height);
        for (var i = 0; i < coverage.length; i++) {
          coverage[i] = raw[i * 4];
        }
        return FineRaster._(paper, model, coverage, atlas.width);
      } finally {
        atlas.dispose();
      }
    } catch (_) {
      paper.dispose();
      rethrow;
    }
  }

  Uint8List _shapeMask(FineGlyph glyph, _Shape shape) {
    final mask = Uint8List(glyph.width * glyph.height);
    for (var y = 0; y < glyph.height; y++) {
      final start = (glyph.ay + y) * _width + glyph.ax;
      mask.setRange(y * glyph.width, (y + 1) * glyph.width, _pixels, start);
    }
    return shapeInkAlpha(
      (alpha: mask, width: glyph.width, height: glyph.height),
      shape.thickness,
      shape.softness,
    );
  }

  _Mask _mask(FineGlyph glyph, InkLook look, _Shape shape) {
    final cached = _masks[glyph.id];
    final base =
        cached != null &&
            cached.shape.thickness == shape.thickness &&
            cached.shape.softness == shape.softness
        ? cached.base
        : _shapeMask(glyph, shape);
    final opacity = look.opacity * (look.color >> 24 & 255);
    var pixels = base;
    if (opacity != 25500 || shape.opacity != 100 || shape.ramp != null) {
      pixels = Uint8List(base.length);
      for (var y = 0; y < glyph.height; y++) {
        var local = shape.opacity;
        if (shape.ramp case final r?) {
          final position = (y + .5) * 100 / glyph.height;
          final t = ((position - r.start) / (r.end - r.start)).clamp(0.0, 1.0);
          local = (local * ((r.from + t * (r.to - r.from)) / 100)).round();
        }
        for (var x = 0; x < glyph.width; x++) {
          final i = y * glyph.width + x;
          final alpha = (base[i] * opacity + 12750) ~/ 25500;
          pixels[i] = (alpha * local + 50) ~/ 100;
        }
      }
    }
    return (shape: shape, base: base, pixels: pixels);
  }

  Future<void> prepare(InkLook look, Map<int, FineAdjustment> edits) async {
    final rebuild = _look != look;
    var changed = rebuild;
    for (final glyph in page.glyphs) {
      final base = fineInkLook(glyph, look);
      final shape = _shape(base, edits[glyph.id]);
      if (!rebuild && _masks[glyph.id]?.shape == shape) continue;
      final mask = _mask(glyph, base, shape);
      _masks[glyph.id] = mask;
      changed = true;
      final slot = _slots[glyph.id]!;
      for (var y = 0; y < glyph.height; y++) {
        final start = ((slot.y + y) * _displayWidth + slot.x) * 4;
        for (var x = 0; x < glyph.width; x++) {
          _displayPixels[start + x * 4 + 3] = mask.pixels[y * glyph.width + x];
        }
      }
    }
    if (!changed) return;
    final atlas = await decodeRgbaPixels(
      _displayPixels,
      _displayWidth,
      _displayPixels.length ~/ (_displayWidth * 4),
    );
    if (_disposed) {
      atlas.dispose();
      return;
    }
    _displayAtlas?.dispose();
    _displayAtlas = atlas;
    _look = look;
  }

  void paint(
    ui.Canvas canvas,
    Map<int, FineAdjustment> edits,
    InkLook look, {
    FineFrame? committed,
  }) {
    final display = ui.Paint()..filterQuality = ui.FilterQuality.low;
    final pageBounds = ui.Rect.fromLTWH(
      0,
      0,
      paper.width.toDouble(),
      paper.height.toDouble(),
    );
    final grid = _FinePatchGrid(pageBounds, canvas.getLocalClipBounds());
    for (final glyph in page.glyphs) {
      final edit = edits[glyph.id];
      if (committed != null &&
          committed.look == look &&
          committed.edits[glyph.id] == edit) {
        continue;
      }
      grid.mark(FinePose(glyph, edit).paintBounds);
      if (committed != null) {
        grid.mark(FinePose(glyph, committed.edits[glyph.id]).paintBounds);
      }
    }
    final patches = grid.plan();
    final background = committed?.image ?? paper;
    if (patches.isEmpty) {
      canvas.drawImage(background, ui.Offset.zero, display);
      return;
    }
    canvas.save();
    for (final patch in patches) {
      canvas.clipRect(
        patch.bounds,
        clipOp: ui.ClipOp.difference,
        doAntiAlias: false,
      );
      patch.begin(paper, pageBounds);
    }
    canvas.drawImage(background, ui.Offset.zero, display);
    canvas.restore();

    final atlas = _displayAtlas;
    if (atlas != null) {
      final brush = ui.Paint()..filterQuality = ui.FilterQuality.low;
      final paintLook = _look ?? look;
      // Visit glyphs once in stacking order, including unchanged ink that
      // overlaps an erased source, a destination or its bilinear sample border.
      for (final glyph in page.glyphs) {
        final edit = edits[glyph.id];
        final pose = FinePose(glyph, edit);
        final candidates = patches.length == 1
            ? patches
            : grid.candidates(pose.paintBounds);
        for (final patch in candidates) {
          if (patch.samples.overlaps(pose.paintBounds)) {
            _paintGlyph(
              patch.canvas,
              atlas,
              brush,
              glyph,
              pose,
              edit,
              paintLook,
            );
          }
        }
      }
    }
    for (final patch in patches) {
      patch.draw(canvas, display);
    }
  }

  void _paintGlyph(
    ui.Canvas canvas,
    ui.Image atlas,
    ui.Paint brush,
    FineGlyph glyph,
    FinePose pose,
    FineAdjustment? edit,
    InkLook paintLook,
  ) {
    final color = ui.Color(edit?.color ?? fineInkLook(glyph, paintLook).color)
        .withValues(alpha: 1);
    brush.colorFilter = ui.ColorFilter.mode(color, ui.BlendMode.srcIn);
    final w = glyph.width.toDouble(), h = glyph.height.toDouble();
    canvas.save();
    canvas.clipRect(pose.paintBounds, doAntiAlias: false);
    canvas.translate(pose.origin.dx, pose.origin.dy);
    if (pose.projection case final m?) {
      canvas.transform(
        Float64List.fromList([
          m[0],
          m[3],
          0,
          m[6],
          m[1],
          m[4],
          0,
          m[7],
          0,
          0,
          1,
          0,
          m[2],
          m[5],
          0,
          m[8],
        ]),
      );
    }
    canvas.rotate(pose.angle);
    canvas.scale(pose.scale);
    final slot = _slots[glyph.id]!;
    final dest = ui.Rect.fromLTWH(-w / 2, -h / 2, w, h);
    canvas.drawImageRect(
      atlas,
      ui.Rect.fromLTWH(slot.x.toDouble(), slot.y.toDouble(), w, h).inflate(1),
      dest.inflate(1),
      brush,
    );
    canvas.restore();
  }

  Future<Uint8List> _compose(
    Map<int, FineAdjustment> edits,
    InkLook look,
  ) async {
    final width = paper.width, height = paper.height;
    final data = (await paper.toByteData(
      format: ui.ImageByteFormat.rawStraightRgba,
    ))!;
    final pixels = data.buffer.asUint8List();
    for (final glyph in page.glyphs) {
      final edit = edits[glyph.id];
      final pose = FinePose(glyph, edit);
      final rect = pose.paintBounds;
      final left = math.max(0, rect.left.floor());
      final right = math.min(width, rect.right.ceil());
      final baseLook = fineInkLook(glyph, look);
      final color = edit?.color ?? baseLook.color;
      final aligned = pose.aligned;
      final shape = _shape(baseLook, edit);
      final cached = _masks[glyph.id];
      final mask = _look == look && cached?.shape == shape
          ? cached!.pixels
          : _mask(glyph, baseLook, shape).pixels;
      for (
        var y = math.max(0, rect.top.floor());
        y < math.min(height, rect.bottom.ceil());
        y++
      ) {
        for (var x = left; x < right; x++) {
          var position = ui.Offset(x + .5, y + .5) - pose.origin;
          if (pose.inverse case final inverse?) {
            position = mapFinePoint(inverse, position);
            if (!position.isFinite) continue;
          }
          final dx = position.dx, dy = position.dy;
          final sx =
              (dx * pose.cos + dy * pose.sin) / pose.scale + glyph.width / 2;
          final sy =
              (-dx * pose.sin + dy * pose.cos) / pose.scale + glyph.height / 2;
          if (sx <= -.5 ||
              sy <= -.5 ||
              sx >= glyph.width + .5 ||
              sy >= glyph.height + .5) {
            continue;
          }
          final alpha = aligned
              ? mask[sy.toInt() * glyph.width + sx.toInt()]
              : _sample(mask, glyph.width, glyph.height, sx - .5, sy - .5);
          if (alpha == 0) continue;
          final base = (y * width + x) * 4;
          final dest = pixels[base + 3] * (255 - alpha);
          final source = alpha * 255;
          final total = source + dest;
          for (var c = 0; c < 3; c++) {
            final value = color >> ((2 - c) * 8) & 255;
            pixels[base + c] =
                (pixels[base + c] * dest + value * source + total ~/ 2) ~/
                total;
          }
          pixels[base + 3] = (total + 127) ~/ 255;
        }
      }
    }
    return pixels;
  }

  Future<ui.Image> render(Map<int, FineAdjustment> edits, InkLook look) async {
    final pixels = await _compose(edits, look);
    for (var i = 0; i < pixels.length; i += 4) {
      final alpha = pixels[i + 3];
      if (alpha == 255) continue;
      for (var c = 0; c < 3; c++) {
        pixels[i + c] = (pixels[i + c] * alpha + 127) ~/ 255;
      }
    }
    return decodeRgbaPixels(pixels, paper.width, paper.height);
  }

  Future<Uint8List> png(Map<int, FineAdjustment> edits, InkLook look) async {
    final pixels = await _compose(edits, look);
    return encodePagePng(pixels, paper.width, paper.height);
  }

  void dispose() {
    _disposed = true;
    _displayAtlas?.dispose();
    paper.dispose();
  }
}

Future<Uint8List> compositeFinePage(
  InkPage page,
  Map<int, FineAdjustment> edits,
  InkLook look,
) async {
  final raster = await FineRaster.decode(page);
  try {
    return withPaperExif(await raster.png(edits, look), page.cameraExif);
  } finally {
    raster.dispose();
  }
}
