void main() {
  for (final lang in ['zh', 'en']) {
    testWidgets('confirmation and download $lang', (t) async {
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
      final key = GlobalKey();
      await _open(
        t,
        size: const Size(470, 746),
        language: lang,
        capture: key,
        workbench: true,
      );
      final context = t.element(find.byType(Workbench));
      final l = AppLocalizations.of(context)!;
      for (final web in [false, true]) {
        final messenger = ScaffoldMessenger.of(context);
        messenger.removeCurrentSnackBar();
        final message = writerStudioSaveMessage(l, web: web);
        messenger.showSnackBar(SnackBar(content: Text(message)));
        await t.pumpAndSettle();
        expect(find.text(message), findsOneWidget);
        final output = Platform.environment['PANACHE_WRITERSTUDIO_GALLERY']!;
        await t.runAsync(() async {
          final boundary =
              key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
          final image = await boundary.toImage(pixelRatio: 1.5);
          final png = await image.toByteData(format: ui.ImageByteFormat.png);
          File('$output/$lang-${web ? "web" : "native"}.png')
              .writeAsBytesSync(png!.buffer.asUint8List());
          image.dispose();
        });
      }
    });
  }
}
