const start = Size(1166, 820),
    intermediate = Size(1152, 894),
    end = Size(1126, 850);

class _MeasureTwice extends SingleChildRenderObjectWidget {
  _MeasureTwice({
    required Workspace workspace,
    required Future<String?> Function(Uint8List bytes) save,
  }) : super(
         child: WriterStudioDialog(workspace: workspace, save: save),
       );

  @override
  RenderProxyBox createRenderObject(BuildContext context) => _TwoPassBox();
}

class _TwoPassBox extends RenderProxyBox {
  int passes = 0;
  @override
  void performLayout() {
    if (passes == 0 && constraints.biggest == end) {
      child!.layout(BoxConstraints.tight(intermediate), parentUsesSize: true);
      passes++;
    }
    super.performLayout();
  }
}

void main() {
  final folder = Platform.environment['LAYOUT_OUTPUT']!;
  final fixtures = Platform.environment['LAYOUT_DATA']!;
  final file = File('$folder/centers.csv');
  file.writeAsStringSync(
    'trial,phase,viewport_w,viewport_h,zoom,x_mm,y_mm,error_mm,strokes\n',
  );
  for (final compare in [false, true]) {
    final test = compare ? 'compensation' : 'resize';
    testWidgets('same-frame constraints during $test', (t) async {
      await t.runAsync(() async {
        for (final font in [
          ('MaterialIcons', 'fonts/MaterialIcons-Regular.otf'),
          (
            'packages/handwriting_assets/LXGW WenKai',
            'packages/handwriting_assets/font_assets/霞鹜文楷.ttf',
          ),
          ('Playfair Display', 'assets/fonts/PlayfairDisplay.ttf'),
        ]) {
          await (FontLoader(font.$1)..addFont(rootBundle.load(font.$2))).load();
        }
      });
      final boundary = GlobalKey();
      final canvas = find.byKey(const ValueKey('plot-canvas'));
      TransformationController controller() =>
          t.widget<InteractiveViewer>(canvas).transformationController!;
      double fit() {
        final size = t.getSize(canvas);
        return math.min((size.width - 24) / 148, (size.height - 24) / 210);
      }

      Uint8List load(WriterStudioRequest request) => request.widthMm == 148
          ? File('$fixtures/${request.compensation}.wsproj').readAsBytesSync()
          : projectBytes(request);
      final w = await _open(
        t,
        size: start,
        capture: boundary,
        configure: (w) => w.buildFile = load,
      );
      await t.enterText(_key('plot-width'), '148');
      await t.pumpAndSettle();
      await _tap(t, 'plot-refresh');
      expect(w.requests.last.widthMm, 148);

      Future<Offset> snapshot(String phase, [Offset? ref]) async {
        await t.pumpAndSettle();
        final s = t.getSize(canvas);
        final center = s.center(Offset.zero);
        final scale = controller().value.getMaxScaleOnAxis();
        final mark =
            (controller().toScene(center) - center) / fit() +
            const Offset(74, 105);
        final strokeCount = t
            .widget<WriterStudioPreview>(find.byType(WriterStudioPreview))
            .project
            .pages
            .single
            .strokes
            .length;
        final shift = ref == null ? 0.0 : (mark - ref).distance;
        final row = [
          test,
          phase,
          s.width,
          s.height,
          scale.toStringAsFixed(6),
          mark.dx.toStringAsFixed(5),
          mark.dy.toStringAsFixed(5),
          shift.toStringAsFixed(5),
          strokeCount,
        ].join(',');
        print(row);
        file.writeAsStringSync('$row\n', mode: FileMode.append);
        if (phase == 'C' || !compare)
          await t.runAsync(() async {
            final box =
                boundary.currentContext!.findRenderObject()!
                    as RenderRepaintBoundary;
            final image = await box.toImage(pixelRatio: 1.0);
            try {
              final png = await image.toByteData(
                format: ui.ImageByteFormat.png,
              );
              final name = phase == 'A' ? 'reference' : test;
              File('$folder/$name.png').writeAsBytesSync(
                png!.buffer.asUint8List(png.offsetInBytes, png.lengthInBytes),
              );
            } finally {
              image.dispose();
            }
          });
        return mark;
      }

      await t.pumpAndSettle();
      for (var i = 0; i < 5; i++) {
        await t.tap(find.byKey(const ValueKey('plot-zoom-in')));
        await t.pumpAndSettle();
      }
      const offset = Offset(25.5, -18.75);
      await t.drag(
        canvas,
        -offset * fit() * controller().value.getMaxScaleOnAxis(),
        touchSlopX: 0,
        touchSlopY: 0,
      );
      final mark = await snapshot('A');
      expect((mark - const Offset(99.5, 86.25)).distance, lessThan(.01));
      if (compare) {
        await _tap(t, 'plot-compensation-light');
        await t.tap(_key('plot-refresh'));
      }
      t.view.physicalSize = end;
      await snapshot('C', mark);
      expect(t.renderObject<_TwoPassBox>(find.byType(_MeasureTwice)).passes, 1);
      expect(w.requests.last.compensation, compare ? 'light' : 'off');
      await _tap(t, 'plot-save');
      expect(w.saved, same(w.received));
      expect(w.saved, orderedEquals(load(w.requests.last)));
    });
  }
}
