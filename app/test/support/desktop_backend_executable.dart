import 'dart:io';

Future<String> prepareBackendExecutable(
  String executable,
  Directory directory,
) async {
  if (!Platform.isMacOS) return executable;

  // The bundled sidecar inherits its parent's sandbox. flutter_tester runs
  // outside the app sandbox, so sign a private copy for this test process.
  final source = File(executable).absolute;
  final backend = await Directory(
    '${directory.path}/Contents/Resources/backend',
  ).create(recursive: true);
  final binary = await source.copy('${backend.path}/handwriting-server');
  final arguments = ['--force', '--sign', '-', binary.path];
  final sign = await Process.run('codesign', arguments);
  if (sign.exitCode != 0) {
    throw ProcessException(
      'codesign',
      arguments,
      sign.stderr.toString(),
      sign.exitCode,
    );
  }
  final fonts = Directory('${source.parent.path}/font_assets');
  final web = Directory('${source.parent.path}/web');
  if (await fonts.exists()) {
    await Link('${backend.path}/font_assets').create(fonts.path);
  } else if (await web.exists()) {
    await Link('${backend.path}/web').create(web.path);
  } else {
    await Link('${directory.path}/Contents/Frameworks')
        .create('${source.parent.parent.parent.path}/Frameworks');
  }
  final version = File('${source.parent.path}/VERSION');
  if (await version.exists()) await version.copy('${backend.path}/VERSION');
  return binary.path;
}
