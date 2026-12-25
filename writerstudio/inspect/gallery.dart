void main() {
  for (final mobile in [false, true]) {
    for (final book in [false, true]) {
      final name =
          "${mobile ? 'mobile' : 'desktop'}-${book ? 'book' : 'sample'}";
      testWidgets(name, (t) async {
        final target = Platform.environment['GALLERY'];
        final boundary = GlobalKey();
        final canvas = _key('plot-canvas');
        await t.runAsync(() async {
          for (final font in [
            ('MaterialIcons', 'fonts/MaterialIcons-Regular.otf'),
            (
              'packages/handwriting_assets/LXGW WenKai',
              'packages/handwriting_assets/font_assets/霞鹜文楷.ttf',
            ),
            ('Playfair Display', 'assets/fonts/PlayfairDisplay.ttf'),
          ]) {
            await (FontLoader(
              font.$1,
            )..addFont(rootBundle.load(font.$2))).load();
          }
        });
        Uint8List data(WriterStudioRequest r) {
          if (r.widthMm != 148) return projectBytes(r);
          final file = book
              ? "${Platform.environment['ORIGINS']}/multi${r.mode == 'hybrid' ? '' : '-centerline'}.wsproj"
              : "${Platform.environment['A5_SAMPLE']}/${r.compensation}.wsproj";
          return File(file).readAsBytesSync();
        }

        final w = await _open(
          t,
          size: mobile ? const Size(390, 844) : const Size(1380, 940),
          dark: mobile,
          capture: boundary,
          configure: (w) => w.buildFile = data,
        );
        Future<void> settings() async {
          if (mobile) await _tap(t, 'plot-open-settings');
        }

        Future<void> refresh() async {
          await t.pumpAndSettle();
          await t.ensureVisible(_key('plot-refresh'));
          await t.tap(_key('plot-refresh'));
          await t.pump();
          for (var i = 0; i < 200 && !t.any(canvas); i++) {
            await t.runAsync(
              () => Future<void>.delayed(const Duration(milliseconds: 40)),
            );
            await t.pump();
          }
          await t.pumpAndSettle();
          expect(canvas, findsOneWidget);
        }

        TransformationController controller() =>
            t.widget<InteractiveViewer>(canvas).transformationController!;
        double fit() {
          final s = t.getSize(canvas);
          return math.min((s.width - 24) / 148, (s.height - 24) / 210);
        }

        Future<void> shot(String stage) async {
          await t.pumpAndSettle();
          final z = controller().value.getMaxScaleOnAxis();
          final center = t.getSize(canvas).center(Offset.zero);
          final location =
              (controller().toScene(center) - center) / fit() +
              const Offset(74, 105);
          final page = book && t.any(find.text('2 / 2')) ? 2 : 1;
          final kinds =
              t.any(_key('plot-kinds')) &&
              t.widget<FilterChip>(_key('plot-kinds')).selected;
          final travel = t.widget<FilterChip>(_key('plot-travel')).selected;
          final id = '$name-$stage';
          final log =
              '$id page=$page zoom=${z.toStringAsFixed(4)} x=${location.dx.toStringAsFixed(4)} y=${location.dy.toStringAsFixed(4)} colored=$kinds travel=$travel';
          print(log);
          File('$target/view.txt')
              .writeAsStringSync('$log\n', mode: FileMode.append);
          await t.runAsync(() async {
            final box =
                boundary.currentContext!.findRenderObject()!
                    as RenderRepaintBoundary;
            final image = await box.toImage(pixelRatio: mobile ? 2 : 1.25);
            try {
              final png = await image.toByteData(
                format: ui.ImageByteFormat.png,
              );
              File('$target/$id.png')
                  .writeAsBytesSync(png!.buffer.asUint8List());
            } finally {
              image.dispose();
            }
          });
        }

        await settings();
        await t.enterText(_key('plot-width'), '148');
        if (book) {
          await _tap(t, 'plot-range-true');
          await _tap(t, 'plot-compensation-light');
        }
        await refresh();
        if (book) {
          await _tap(t, 'plot-next');
          await _tap(t, 'plot-kinds');
          await _tap(t, 'plot-travel');
        }
        for (var i = 0; i < (book ? 2 : 5); i++) {
          await _tap(t, 'plot-zoom-in');
        }
        final focus = book ? const Offset(1, -30) : const Offset(25.5, -18.75);
        await t.drag(
          canvas,
          -focus * fit() * controller().value.getMaxScaleOnAxis(),
          touchSlopX: 0,
          touchSlopY: 0,
        );
        await t.pumpAndSettle();
        await shot(book ? 'hybrid' : 'off');
        for (final adjustment in book ? ['centerline'] : ['light', 'full']) {
          await settings();
          await _tap(
            t,
            book ? 'plot-mode-$adjustment' : 'plot-compensation-$adjustment',
          );
          await refresh();
          await shot(adjustment);
        }
        await _tap(t, 'plot-save');
        expect(w.saved, same(w.received));
        expect(w.saved, orderedEquals(data(w.requests.last)));
      });
    }
  }
}
