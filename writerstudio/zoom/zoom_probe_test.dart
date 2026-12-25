import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/screens/dialogs/writerstudio_dialog.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';

const slots = [-3.47, -1.77, -.04, 1.68, 3.42];
double heightFor(double width) => switch (width) {
  1000 => 10,
  10 => 1000,
  297 => 420,
  _ => 297,
};

class RulerWorkspace extends Workspace {
  RulerWorkspace() {
    api.supportsWriterStudio = true;
    text = '校准条';
    fonts = ['test.ttf'];
    settings.font = fonts.first;
  }
  int renders = 0;
  @override
  Future<Uint8List?> generateWriterStudio({
    required double widthMm,
    required double penMm,
    required String compensation,
    required String mode,
    int? page,
  }) async {
    renders++;
    final height = heightFor(widthMm);
    final strokes = <Map>[];
    double total = 0;
    void line(double x, double y, double u, double v) {
      List<double> point(double a, double b) => widthMm == 10
          ? [widthMm / 2 + b, height / 2 - a]
          : [widthMm / 2 + a, height / 2 - b];
      strokes.add({
        'closed': false,
        'pts': [point(x, y), point(u, v)],
      });
      total += math.sqrt((x - u) * (x - u) + (y - v) * (y - v));
    }

    for (final center in slots) {
      final r = (.2 + penMm) / 2;
      line(-6, center - r, 6, center - r);
      line(6, center + r, -6, center + r);
    }
    for (final edge in [-1.0, 1.0]) {
      line(edge * 8.5, -4.4, edge * 8.5, 4.4);
      for (int i = -4; i <= 4; i++) {
        line(
          edge * 8.5,
          i.toDouble(),
          edge * (i.isEven ? 7 : 7.75),
          i.toDouble(),
        );
      }
    }
    final data = {
      'format': 'writerstudio-project',
      'version': 1,
      'doc': {
        'page': {'width': widthMm, 'height': height, 'margin': 0},
        'objects': [
          {
            'name': 'Panache',
            'source': {'kind': 'static', 'data': {}},
            'transform': [1, 0, 0, 1, 0, 0],
            'visible': true,
            'locked': false,
            'strokes': strokes,
          },
        ],
      },
      'metadata': {
        'panache': {
          'mode': mode,
          'compensation': compensation,
          'pen_mm': penMm,
          'pages': [
            {
              'page': page ?? 1,
              'strokes': strokes.length,
              'native_strokes': 20,
              'extra_strokes': 0,
              'pen_down_mm': total,
              'stroke_kinds': 'C' * 10 + 'N' * 20,
            },
          ],
        },
      },
    };
    final bytes = utf8.encode(jsonEncode(data));
    File(
      '${Platform.environment["ZOOM_GALLERY"]}/ruler-${widthMm.toInt()}-${(penMm * 100).round()}.wsproj',
    ).writeAsBytesSync(bytes);
    return bytes;
  }
}

Finder key(String name) => find.byKey(ValueKey(name));
Future<void> hit(WidgetTester t, String name) async {
  await t.ensureVisible(key(name));
  await t.pumpAndSettle();
  await t.tap(key(name));
  await t.pumpAndSettle();
}

void main() {
  final out = Platform.environment['ZOOM_GALLERY']!;
  final mobileWidth = double.parse(
    Platform.environment['MOBILE_WIDTH'] ?? '390',
  );
  testWidgets('actual mobile dialog calibration plate', (t) async {
    final w = RulerWorkspace();
    addTearDown(w.dispose);
    final viewport = Size(mobileWidth, mobileWidth == 320 ? 660 : 844);
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = viewport;
    addTearDown(t.view.resetDevicePixelRatio);
    addTearDown(t.view.resetPhysicalSize);
    final boundary = GlobalKey();
    await t.runAsync(() async {
      for (final f in [
        ('MaterialIcons', 'fonts/MaterialIcons-Regular.otf'),
        (
          'packages/handwriting_assets/LXGW WenKai',
          'packages/handwriting_assets/font_assets/霞鹜文楷.ttf',
        ),
        ('Playfair Display', 'assets/fonts/PlayfairDisplay.ttf'),
      ]) {
        await (FontLoader(f.$1)..addFont(rootBundle.load(f.$2))).load();
      }
    });
    await t.pumpWidget(
      MaterialApp(
        theme: handwritingTheme(Brightness.dark),
        locale: const Locale('zh'),
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        builder: (_, child) => RepaintBoundary(key: boundary, child: child),
        home: WriterStudioDialog(
          workspace: w,
          save: (_) async => 'test.wsproj',
        ),
      ),
    );
    await t.pumpAndSettle();
    final records = <Map>[];
    final cases = [
      ('a4', 210.0),
      ('a3', 297.0),
      ('wide', 1000.0),
      ('tall', 10.0),
    ];
    for (final item in cases) {
      for (final pen in [0.1, 0.35]) {
        final (name, width) = item;
        final height = heightFor(width);
        final tag = '$name-${(pen * 100).round()}';
        await hit(t, 'plot-open-settings');
        await t.enterText(key('plot-width'), '$width');
        await t.enterText(key('plot-pen'), '$pen');
        await t.pumpAndSettle();
        await hit(t, 'plot-refresh');
        expect(key('plot-canvas'), findsOneWidget);
        final fills = w.renders;
        final canvas = key('plot-canvas');
        final controller = t
            .widget<InteractiveViewer>(canvas)
            .transformationController!;
        double scale() => controller.value.getMaxScaleOnAxis();
        double upper() => t.widget<InteractiveViewer>(canvas).maxScale;
        var taps = 0;
        while (scale() < upper() - 1e-7 && taps++ < 12) {
          await hit(t, 'plot-zoom-in');
        }
        final zoom = scale();
        expect(zoom, closeTo(upper(), 1e-6));
        final rect = t.getRect(canvas), c = rect.center;
        final fit = math.min(
          (rect.width - 24) / width,
          (rect.height - 24) / height,
        );
        final delta =
            (controller.toScene(rect.size.center(Offset.zero)) -
                    rect.size.center(Offset.zero))
                .distance;
        expect(delta, lessThan(.01));
        await t.runAsync(() async {
          for (final dpr in [1.0, 2.0]) {
            final clock = Stopwatch()..start();
            final frame =
                await (boundary.currentContext!.findRenderObject()!
                        as RenderRepaintBoundary)
                    .toImage(pixelRatio: dpr);
            final rgba = (await frame.toByteData(
              format: ui.ImageByteFormat.rawRgba,
            ))!;
            final ms = clock.elapsedMicroseconds / 1000;
            final dpmm = fit * zoom * dpr;
            double ink(double mm) {
              final x = (c.dx * dpr + (name == 'tall' ? mm * dpmm : 0)).floor();
              final y = (c.dy * dpr + (name == 'tall' ? 0 : mm * dpmm)).floor();
              return ((255 - rgba.getUint8((y * frame.width + x) * 4)) / 233)
                  .clamp(0, 1);
            }

            final samples = <List<double>>[];
            final edge = (pen + .2) / 2;
            for (final slot in slots) {
              samples.add([ink(slot - edge), ink(slot), ink(slot + edge)]);
            }
            final image = (await frame.toByteData(
              format: ui.ImageByteFormat.png,
            ))!;
            File('$out/$tag-dpr${dpr.toInt()}.png')
                .writeAsBytesSync(image.buffer.asUint8List());
            frame.dispose();
            records.add({
              'name': name,
              'width': width,
              'height': height,
              'paneW': rect.width,
              'paneH': rect.height,
              'center': [c.dx, c.dy],
              'dpr': dpr,
              'pen': pen,
              'zoom': zoom,
              'presses': taps,
              'penPx': pen * dpmm,
              'gapPx': .2 * dpmm,
              'samples': samples,
              'rasterMs': ms,
              'rss': ProcessInfo.currentRss,
            });
          }
        });
        print(
          '$tag pane=${rect.size} scale=$zoom taps=$taps mmPx=${fit * zoom}',
        );
        expect(w.renders, fills);
        File('$out/data.json').writeAsStringSync(jsonEncode(records));
        await hit(t, 'plot-fit');
        expect(scale(), 1);
      }
    }
    expect(t.takeException(), isNull);
  });
}
