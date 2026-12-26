import 'package:flutter/material.dart';

import '../../l10n/app_localizations.dart';
import '../../models/settings.dart';
import '../../models/upload.dart';
import '../../utils/paper_exif.dart';
import 'png_blur_settings.dart';
import 'settings_fields.dart';

List<Widget> outputSettings(
  AppLocalizations l,
  SettingsFields fields, {
  required Upload? background,
  required bool supportsPngBlur,
}) {
  final settings = fields.settings;
  return [
    settingsGroup('png', l.pngBackground, Icons.texture, [
      fields.settingSwitch(
        l.transparentPng,
        settings.transparentBackground,
        (value) => settings.transparentBackground = value,
        subtitle: l.transparentPngHint,
      ),
    ], collapsible: false),
    if (supportsPngBlur)
      settingsGroup('png-blur', l.pngBlur, Icons.blur_on, [
        PngBlurSettings(fields: fields, background: background),
      ], collapsible: false),
    if (background != null) _paperCamera(l, fields, background),
  ];
}

Widget _paperCamera(AppLocalizations l, SettingsFields fields, Upload paper) {
  final photo = paperCameraFields(paper.bytes);
  final labels = [
    ('camera_make', l.cameraMake),
    ('camera_model', l.cameraModel),
    ('camera_lens', l.cameraLens),
    ('camera_iso', 'ISO'),
  ];
  final details = [
    for (final (key, label) in labels)
      if (photo[key] case final value?) '$label · $value',
  ];
  final subtitle = Text(
    details.isEmpty
        ? l.paperCameraEmpty
        : l.paperCameraFromPhoto(details.join('\n')),
  );
  return settingsGroup('camera', l.paperCamera, Icons.photo_camera_outlined, [
    subtitle,
    const SizedBox(height: 8),
    Text(l.paperCameraHint),
    for (final field in labels)
      TextFormField(
        key: PageStorageKey('${field.$1}-${fields.settingsRevision}'),
        initialValue: fields.settings.camera[field.$1] ?? '',
        enabled: !fields.locked,
        maxLength: field.$1 == 'camera_iso' ? 5 : 96,
        keyboardType: field.$1 == 'camera_iso'
            ? TextInputType.number
            : TextInputType.text,
        decoration: InputDecoration(labelText: field.$2),
        autovalidateMode: AutovalidateMode.onUserInteraction,
        validator: (value) => Settings.validCameraValue(field.$1, value ?? '')
            ? null
            : l.cameraValueHint,
        onChanged: (s) {
          if (s.isEmpty) {
            fields.settings.camera.remove(field.$1);
          } else {
            fields.settings.camera[field.$1] = s;
          }
          fields.onEdited();
        },
      ),
  ], collapsible: false);
}
