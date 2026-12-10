use super::*;

#[test]
fn section_formats_survive_reopen_and_legacy_rows_stay_markdown() -> Result<()> {
    let root = tempfile::tempdir()?;
    let drafts = Drafts::open(root.path())?;
    let mut input = crate::Save {
        markdown: "Title\n> 0\n* and ** are wildcards.".into(),
        ..Default::default()
    };
    let saved = drafts.save_with_format(
        &input,
        &input.markdown,
        Some(NewDraft::style_only(&Style::default())),
        SourceFormat::Engine,
    )?;
    let id = saved["draft_id"].as_str().unwrap();
    input.draft_id = Some(id.into());
    input.expected_revision = Some(1);
    input.markdown = "Plain text".into();
    drafts.save(&input, &input.markdown, None)?;
    input.section = Some(1);
    input.expected_revision = Some(2);
    input.markdown = "Updated title".into();
    drafts.save_with_format(&input, &input.markdown, None, SourceFormat::Engine)?;
    drop(drafts);
    let drafts = Drafts::open(root.path())?;
    for revision in 1..=3 {
        assert_eq!(drafts.source_format(id, 1, revision)?, SourceFormat::Engine);
    }
    assert_eq!(drafts.source_format(id, 2, 3)?, SourceFormat::Markdown);
    assert_eq!(
        drafts.sections(id, 1, Some(1))?[0].text,
        "Title\n> 0\n* and ** are wildcards."
    );
    assert_eq!(drafts.sections(id, 3, Some(1))?[0].text, "Updated title");
    // Model a pre-metadata database, whose source and prepared values may match.
    drafts
        .connect()?
        .execute_batch("DROP TABLE section_source_formats")?;
    drop(drafts);
    let drafts = Drafts::open(root.path())?;
    assert_eq!(drafts.source_format(id, 1, 1)?, SourceFormat::Markdown);
    assert_eq!(drafts.source_format(id, 2, 3)?, SourceFormat::Markdown);
    assert_eq!(
        drafts.sections(id, 1, Some(1))?[0].text,
        "Title\n> 0\n* and ** are wildcards."
    );
    Ok(())
}
