import '../../l10n/app_localizations.dart';
import '../../models/settings.dart';

String _formatNum(num value) {
  if (value == value.roundToDouble()) return value.round().toString();
  return value.toString();
}

String formatSettingsIssue(
  AppLocalizations l,
  String languageCode,
  SettingsValidationIssue issue,
) {
  switch (issue.kind) {
    case SettingsIssueKind.emptyText:
      return l.validationEmptyText;
    case SettingsIssueKind.missingFont:
      return l.validationMissingFont;
    case SettingsIssueKind.parameterRange:
      final p = issue.parameter!;
      final name = p.label(languageCode);
      final min = _formatNum(p.minimum);
      if (p.maximum case final maximum?) {
        final max = _formatNum(maximum);
        return p.integer
            ? l.validationParamIntegerRange(name, min, max)
            : l.validationParamRange(name, min, max);
      }
      return p.integer
          ? l.validationParamInteger(name, min)
          : l.validationParamMin(name, min);
    case SettingsIssueKind.lineSpacingTooSmall:
      return l.validationLineSpacingTooSmall(
        _formatNum(issue.actual!),
        _formatNum(issue.requiredMin!),
      );
    case SettingsIssueKind.widthTooSmall:
      return l.validationPageWidthTooSmall(
        _formatNum(issue.available!),
        _formatNum(issue.requiredMin!),
      );
    case SettingsIssueKind.heightTooSmall:
      return l.validationPageHeightTooSmall(
        _formatNum(issue.available!),
        _formatNum(issue.requiredMin!),
      );
    case SettingsIssueKind.invalidCamera:
      return issue.fieldKey == 'camera_iso'
          ? l.validationCameraIso
          : l.validationCameraText;
    case SettingsIssueKind.invalidPngBlur:
      return l.validationPngBlur;
  }
}

String? validateParameterField(
  AppLocalizations l,
  String languageCode,
  Settings settings,
  Parameter p,
  String? raw,
) {
  final issue = settings.issueForParameter(p, raw);
  if (issue == null) return null;
  return formatSettingsIssue(l, languageCode, issue);
}
