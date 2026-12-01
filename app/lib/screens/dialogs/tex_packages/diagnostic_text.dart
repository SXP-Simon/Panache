import '../../../l10n/app_localizations.dart';
import '../../../tex_packages/tex_package.dart';

String diagnosticText(AppLocalizations l, TexPackageDiagnostic issue) {
  final message = switch (issue.code) {
    'schema_version' => l.texIssueSchema,
    'invalid_id' => l.texIssueId,
    'empty_name' => l.texIssueName,
    'invalid_command' => l.texIssueCommand,
    'duplicate_command' => l.texIssueDuplicate,
    'invalid_args' => l.texIssueArgs,
    'invalid_placeholder' => l.texIssuePlaceholder,
    'invalid_arrow' => l.texIssueArrow,
    'empty_body' => l.texIssueBody,
    'empty_stack' => l.texIssueStack,
    'invalid_regex' => l.texIssueRegex,
    'macro_cycle' => l.texIssueCycle,
    'command_conflict' => l.texIssueConflict,
    'invalid_json' => l.texIssueJson,
    'expansion_limit' => l.texIssueLimit,
    'formula_fallback' => l.texIssueFallback,
    'missing_argument' => l.texIssueArgument,
    'invalid_chemistry' => l.texIssueChemistry,
    'invalid_field' => l.texIssueField,
    'builtin_id_reserved' => l.texReserved,
    _ => issue.message,
  };
  return [
    ?issue.packageId,
    ?issue.command,
    message,
    if (const {
          'invalid_regex',
          'invalid_placeholder',
          'command_conflict',
          'expansion_limit',
        }.contains(issue.code) &&
        issue.message != message)
      issue.message,
    ?issue.detail,
  ].join(' · ');
}
