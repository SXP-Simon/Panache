use super::*;
use crate::{
    Format, Save, Style,
    storage::{RsiDelivery, Storage},
};

fn delivery_fixture() -> Result<(tempfile::TempDir, Drafts, Storage)> {
    let home = tempfile::tempdir()?;
    std::fs::create_dir(home.path().join("exports"))?;
    let drafts = Drafts::open(home.path())?;
    let store = Storage::open(home.path())?;
    Ok((home, drafts, store))
}

fn save(drafts: &Drafts, args: Value) -> Result<Value> {
    let input: Save = serde_json::from_value(args)?;
    let style = input.draft_id.is_none().then(|| Style {
        seed: 42,
        ..Style::default()
    });
    drafts.save(
        &input,
        &input.markdown,
        style.as_ref().map(crate::drafts::NewDraft::style_only),
    )
}

fn create(drafts: &Drafts, text: &str) -> Result<String> {
    Ok(save(drafts, json!({"markdown":text}))?["draft_id"]
        .as_str()
        .unwrap()
        .to_owned())
}

fn start(drafts: &Drafts, draft: &str, policy: &str) -> Result<String> {
    start_at(drafts, draft, policy, 1)
}

fn start_at(drafts: &Drafts, draft: &str, policy: &str, revision: u32) -> Result<String> {
    let t=drafts.start_rsi(serde_json::from_value(json!({
        "draft_id":draft,"revision":revision,"objective":"Keep the title legible.","decision_provider":"test fixture","policy_id":policy
    }))?)?;
    Ok(t["task_id"].as_str().unwrap().to_owned())
}

fn receipt(drafts: &Drafts, id: &str, revision: u32) -> Result<String> {
    let r = drafts.snapshot(id, Some(revision))?.record_review(
        1,
        1,
        "test",
        "pixels",
        "content",
        &json!({}),
    )?;
    Ok(r["review_id"].as_str().unwrap().to_owned())
}

fn decide(
    d: &Drafts,
    id: &str,
    step: usize,
    revision: u32,
    action: &str,
    ids: &[&str],
) -> Result<Value> {
    let mut input = json!({"task_id":id,"expected_step":step,"revision":revision,"action":action,"review_ids":ids,"reason":"Observed title contrast."});
    if action == "revise" {
        input["tool"] = json!("save_section");
        input["instruction"] = json!("Revise title.");
    } else if action == "request_evidence" {
        input["instruction"] = json!("Inspect the title crop.");
    }
    d.advance_rsi(serde_json::from_value(input)?)
}

#[test]
fn task_links_edits_and_evidence_to_the_exact_revision_and_survives_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let d = Drafts::open(home.path())?;
    let id = create(&d, "One.")?;
    let other = create(&d, "Other.")?;
    let t = start(&d, &id, "pilot-v1")?;
    assert!(d.rsi_export_revision(&t, &id, None).is_err());
    let first = receipt(&d, &id, 1)?;
    let alien = receipt(&d, &other, 1)?;
    assert!(decide(&d, &t, 0, 1, "revise", &[&alien]).is_err());
    assert!(decide(&d, &t, 0, 1, "select", &[]).is_err());
    let plan = decide(&d, &t, 0, 1, "revise", &[&first])?;
    let token = &plan["decisions"][0]["decision_id"];
    assert!(decide(&d, &t, 0, 1, "stop", &[]).is_err());
    let args = json!({"draft_id":other,"expected_revision":1,"markdown":"Wrong draft","rsi_decision_id":token});
    assert!(save(&d, args).is_err());
    assert_eq!(d.snapshot(&other, None)?.latest_revision, 1);
    let wrong = d.snapshot(&id, None)?;
    assert!(
        d.tune(
            &wrong,
            &wrong.controls,
            true,
            None,
            None,
            &json!({"rsi_decision_id":token})
        )
        .is_err()
    );
    assert_eq!(d.snapshot(&id, None)?.latest_revision, 1);
    let args =
        json!({"draft_id":id,"expected_revision":1,"markdown":"Candidate","rsi_decision_id":token});
    assert_eq!(save(&d, args)?["revision"], 2);
    assert!(decide(&d, &t, 1, 2, "select", &[&first]).is_err());
    let second = receipt(&d, &id, 2)?;
    decide(&d, &t, 1, 2, "request_evidence", &[&second])?;
    let reopened = Drafts::open(home.path())?;
    let selected = decide(&reopened, &t, 2, 1, "select", &[&first])?;
    assert_eq!(selected["candidate_revisions"], json!([1, 2]));
    assert_eq!(selected["decisions"][0]["result_revision"], 2);
    assert_eq!(selected["selected_revision"], 1);
    assert_eq!(
        selected["export_arguments"],
        json!({"draft_id":id,"rsi_task_id":t,"revision":1})
    );
    assert_eq!(d.rsi_export_revision(&t, &id, None)?, 1);
    assert_eq!(d.rsi_export_revision(&t, &id, Some(1))?, 1);
    assert!(d.rsi_export_revision(&t, &id, Some(2)).is_err());
    assert!(d.rsi_export_revision(&t, &other, None).is_err());
    assert!(decide(&d, &t, 3, 2, "select", &[&second]).is_err());
    Ok(())
}

#[test]
fn policies_pin_rules_bound_work_and_validate_on_separate_drafts() -> Result<()> {
    let home = tempfile::tempdir()?;
    let d = Drafts::open(home.path())?;
    let source = create(&d, "Training.")?;
    let train = start(&d, &source, "pilot-v1")?;
    let reference = receipt(&d, &source, 1)?;
    decide(&d, &train, 0, 1, "select", &[&reference])?;
    let seed = d.read_rsi_policy(PolicyQuery {
        policy_id: Some("pilot-v1".into()),
        include_evidence_guide: false,
        evidence_guide_version: None,
    })?;
    let mut rules = seed["rules"].clone();
    rules["max_steps"] = json!(2);
    rules["compare_before_select"] = json!(true);
    rules["allowed_edit_tools"] = json!(["tune_handwriting"]);
    let policy = json!({"policy_id":"example-v2","parent_policy_id":"pilot-v1","source_task_ids":[train],"rules":rules});
    d.publish_rsi_policy(serde_json::from_value(policy.clone())?)?;
    assert!(
        d.publish_rsi_policy(serde_json::from_value(policy)?)
            .is_err()
    );
    let evaluation = create(&d, "Held out.")?;
    let t = start(&d, &evaluation, "example-v2")?;
    let review = receipt(&d, &evaluation, 1)?;
    assert!(decide(&d, &t, 0, 1, "select", &[&review]).is_err());
    assert!(decide(&d, &t, 0, 1, "revise", &[&review]).is_err());
    decide(&d, &t, 0, 1, "request_evidence", &[&review])?;
    assert!(decide(&d, &t, 1, 1, "request_evidence", &[]).is_err());
    decide(&d, &t, 1, 1, "stop", &[])?;
    let validate = |ids: Value| -> Result<Value> {
        d.validate_rsi_policy(serde_json::from_value(json!({
        "policy_id":"example-v2","task_ids":ids,"conclusion":"Stopped at the budget with one reviewed candidate."
    }))?)
    };
    assert!(validate(json!([train])).is_err());
    let reused = start(&d, &source, "example-v2")?;
    decide(&d, &reused, 0, 1, "stop", &[&reference])?;
    assert!(validate(json!([reused])).is_err());
    let copied = close_task(&d, &create(&d, "Training.")?, "example-v2", "stop")?;
    assert!(
        validate(json!([copied]))
            .unwrap_err()
            .to_string()
            .contains("source drafts")
    );
    let repeat = start(&d, &evaluation, "example-v2")?;
    decide(&d, &repeat, 0, 1, "stop", &[&review])?;
    let copied_eval = close_task(&d, &create(&d, "Held out.")?, "example-v2", "stop")?;
    for duplicate in [repeat, copied_eval] {
        assert!(
            validate(json!([t, duplicate]))
                .unwrap_err()
                .to_string()
                .contains("distinct evaluation cases")
        );
    }
    validate(json!([t]))?;
    let report = d.read_rsi_policy(PolicyQuery {
        policy_id: Some("example-v2".into()),
        include_evidence_guide: false,
        evidence_guide_version: None,
    })?;
    assert_eq!(report["recent_validations"][0]["task_ids"], json!([t]));
    assert_eq!(
        d.read_rsi(TaskQuery { task_id: train })?["rules"],
        seed["rules"]
    );
    Ok(())
}

fn close_task(d: &Drafts, draft: &str, policy: &str, action: &str) -> Result<String> {
    let t = start(d, draft, policy)?;
    decide(d, &t, 0, 1, action, &[&receipt(d, draft, 1)?])?;
    Ok(t)
}

fn select_earlier(d: &Drafts, draft: &str) -> Result<String> {
    let t = start(d, draft, "pilot-v1")?;
    let first = receipt(d, draft, 1)?;
    let plan = d.advance_rsi(serde_json::from_value(
        json!({"task_id":t, "expected_step":0,
        "revision":1, "action":"revise", "tool":"tune_handwriting", "review_ids":[first],
        "reason":"The title looks small.", "instruction":"Test a larger font."}),
    )?)?;
    let initial = d.snapshot(draft, Some(1))?;
    let mut changes = initial.controls.clone();
    changes.insert("font_size".into(), json!(40));
    d.tune(
        &initial,
        &changes,
        false,
        None,
        None,
        &json!({"rsi_decision_id":plan["decisions"][0]["decision_id"]}),
    )?;
    decide(d, &t, 1, 2, "request_evidence", &[&receipt(d, draft, 2)?])?;
    decide(d, &t, 2, 1, "select", &[&first])?;
    Ok(t)
}

#[test]
fn fingerprint_uses_ordered_sources_and_paper_at_the_starting_revision() -> Result<()> {
    let home = tempfile::tempdir()?;
    let d = Drafts::open(home.path())?;
    let fingerprint = |id, rev| -> Result<Value> {
        let task_id = start_at(&d, id, "pilot-v1", rev)?;
        Ok(d.read_rsi(TaskQuery { task_id })?["case_fingerprint"].clone())
    };
    let edited = create(&d, "Old.")?;
    save(
        &d,
        json!({"draft_id":edited,"expected_revision":1,"markdown":"B"}),
    )?;
    save(
        &d,
        json!({"draft_id":edited,"expected_revision":2,"section":1,"markdown":"A"}),
    )?;
    let before = fingerprint(&edited, 3)?;
    let copy = create(&d, "A")?;
    save(
        &d,
        json!({"draft_id":copy,"expected_revision":1,"markdown":"B"}),
    )?;
    assert_eq!(fingerprint(&copy, 2)?, before);
    // Different random handwriting seeds on identical homework content must still match the same case.
    let diff_seed_input: Save = serde_json::from_value(json!({"markdown":"A"}))?;
    let diff_seed_style = Style {
        seed: 999_999,
        ..Style::default()
    };
    let diff_seed = d.save(
        &diff_seed_input,
        "A",
        Some(crate::drafts::NewDraft::style_only(&diff_seed_style)),
    )?["draft_id"]
        .as_str()
        .unwrap()
        .to_owned();
    save(
        &d,
        json!({"draft_id":diff_seed,"expected_revision":1,"markdown":"B"}),
    )?;
    assert_eq!(fingerprint(&diff_seed, 2)?, before);
    let swapped = create(&d, "B")?;
    save(
        &d,
        json!({"draft_id":swapped,"expected_revision":1,"markdown":"A"}),
    )?;
    assert_ne!(fingerprint(&swapped, 2)?, before);

    let initial = d.snapshot(&edited, None)?;
    let layout = serde_json::from_value(json!({"width":160,"height":120,"ruled":true,
        "line_spacing":25,"left":8,"right":8,"top":5,"bottom":5}))?;
    d.tune(
        &initial,
        &initial.controls,
        false,
        Some(&layout),
        None,
        &json!({}),
    )?;
    assert_ne!(fingerprint(&edited, 4)?, before);
    assert_eq!(fingerprint(&edited, 3)?, before);
    Ok(())
}

#[test]
fn validation_counts_steps_previews_and_published_deliveries_per_task() -> Result<()> {
    let (_home, d, store) = delivery_fixture()?;
    let first = create(&d, "One.")?;
    let early = select_earlier(&d, &first)?;
    let other = create(&d, "Two.")?;
    let selected = close_task(&d, &other, "pilot-v1", "select")?;
    let stopped = close_task(&d, &create(&d, "Three.")?, "pilot-v1", "stop")?;
    let publish = |draft: &str, task_id: &str, pixel_matched| {
        store.export(&d, draft, 1, Format::Pdf, None, |_| {
            Ok((
                1,
                Some(RsiDelivery {
                    task_id,
                    pixel_matched,
                }),
            ))
        })
    };
    let staged = publish(&first, &early, true)?;
    let failed_check = publish(&first, &early, false)?;
    let later_match = publish(&first, &early, true)?;
    d.connect()?.execute(
        "UPDATE export_files SET published=0 WHERE id=?",
        [staged.id],
    )?;
    let retry_deliveries = d.read_rsi(TaskQuery {
        task_id: early.clone(),
    })?;
    assert_eq!(
        retry_deliveries["deliveries"],
        json!([
            {"export_id":failed_check.id,"revision":1,"format":"pdf","pixel_matched":false},
            {"export_id":later_match.id,"revision":1,"format":"pdf","pixel_matched":true}
        ])
    );
    let unpublished = publish(&other, &selected, true)?;
    let db = d.connect()?;
    db.execute(
        "UPDATE export_files SET published=0 WHERE id=?",
        [unpublished.id],
    )?;
    assert_eq!(
        d.read_rsi(TaskQuery {
            task_id: selected.clone()
        })?["deliveries"],
        json!([])
    );
    for (id, task) in [("p1", &early), ("p2", &early), ("p3", &stopped)] {
        db.execute(
            "INSERT INTO rsi_previews(id,task,revision,receipt) VALUES(?,?,1,'{}')",
            params![id, task],
        )?;
    }
    let report = d.validate_rsi_policy(serde_json::from_value(json!({
        "policy_id":"pilot-v1","task_ids":[early,stopped,selected],"conclusion":"Host assessment."
    }))?)?;
    assert_eq!(report["origin"], "host_report");
    assert!(report.get("paired_comparison").is_none());
    assert_eq!(
        report["observed"],
        json!({
            "origin":"server_ledger","tasks":3,"distinct_drafts":3,"selected":2,"stopped":1,
            "delivered":1,"pixel_matched_deliveries":1,"first_pixel_matched_deliveries":0,
            "published_exports":2,"tasks_with_multiple_published_exports":1,
            "non_monotonic_selections":1,"total_steps":5,"mean_steps":1.67,"edit_steps":1,"evidence_requests":1,"total_previews":3
        })
    );
    let list = d.read_rsi_policy(serde_json::from_value(json!({}))?)?;
    assert_eq!(
        list["policy_summaries"][0]["latest_summary"],
        json!({
            "tasks":3, "delivered":1, "pixel_matched_deliveries":1,
            "mean_steps":1.67, "has_paired_comparison":false
        })
    );
    Ok(())
}

#[test]
fn failed_publication_leaves_no_file_delivery_or_application() -> Result<()> {
    let (home, d, store) = delivery_fixture()?;
    let draft = create(&d, "One.")?;
    let selected = close_task(&d, &draft, "pilot-v1", "select")?;
    let db = d.connect()?;
    db.execute_batch(
        "CREATE TRIGGER deny_publication BEFORE UPDATE OF published ON export_files
        BEGIN SELECT RAISE(ABORT, 'test publication failure'); END;",
    )?;
    let failed = store.export(&d, &draft, 1, Format::Pdf, Some(&[]), |_| {
        Ok((
            1,
            Some(RsiDelivery {
                task_id: &selected,
                pixel_matched: true,
            }),
        ))
    });
    assert!(
        failed
            .err()
            .unwrap()
            .to_string()
            .contains("test publication failure")
    );
    let counts: (i64, i64, i64) = db.query_row(
        "SELECT (SELECT count(*) FROM rsi_exports), (SELECT count(*) FROM export_files),
         (SELECT count(*) FROM experience_application_reports)",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    assert_eq!(counts, (0, 0, 0));
    assert_eq!(std::fs::read_dir(home.path().join("exports"))?.count(), 0);
    Ok(())
}

#[test]
fn paired_validation_compares_isolated_copies_of_shared_cases_on_the_parent() -> Result<()> {
    let (_home, d, store) = delivery_fixture()?;
    let source = close_task(&d, &create(&d, "Training.")?, "pilot-v1", "select")?;
    let read = |args| d.read_rsi_policy(serde_json::from_value(args)?);
    let mut rules = read(json!({"policy_id":"pilot-v1"}))?["rules"].clone();
    rules["max_steps"] = json!(7);
    d.publish_rsi_policy(serde_json::from_value(
        json!({"policy_id":"pilot-v2","parent_policy_id":"pilot-v1",
        "source_task_ids":[source],"rules":rules}),
    )?)?;
    let draft_base = save(&d, json!({"markdown":"Eval A.", "title":"Eval A (v1)"}))?;
    let draft_cand = save(&d, json!({"markdown":"Eval A.", "title":"Eval A (v2)"}))?;
    let draft_base = draft_base["draft_id"].as_str().unwrap();
    let draft_cand = draft_cand["draft_id"].as_str().unwrap();
    assert_ne!(draft_base, draft_cand);
    let base = select_earlier(&d, draft_base)?;
    assert_eq!(d.snapshot(draft_base, None)?.revision, 2);
    assert_eq!(d.snapshot(draft_cand, None)?.revision, 1);
    store.export(&d, draft_base, 1, Format::Pdf, None, |_| {
        Ok((
            1,
            Some(RsiDelivery {
                task_id: &base,
                pixel_matched: true,
            }),
        ))
    })?;
    let candidate = close_task(&d, draft_cand, "pilot-v2", "stop")?;
    let extra_base = close_task(&d, &create(&d, "Baseline only.")?, "pilot-v1", "stop")?;
    let extra = close_task(&d, &create(&d, "Candidate only.")?, "pilot-v2", "select")?;
    let validate = |baseline| {
        d.validate_rsi_policy(serde_json::from_value(json!({
        "policy_id":"pilot-v2","task_ids":[extra,candidate],"baseline_task_ids":baseline,"conclusion":"Observations."
    }))?)
    };
    let duplicate = start_at(&d, draft_base, "pilot-v1", 2)?;
    decide(
        &d,
        &duplicate,
        0,
        2,
        "stop",
        &[&receipt(&d, draft_base, 2)?],
    )?;
    let active = start(&d, draft_base, "pilot-v1")?;
    let no_evidence = start(&d, draft_base, "pilot-v1")?;
    decide(&d, &no_evidence, 0, 1, "stop", &[])?;
    for (ids, expected) in [
        (json!([candidate]), "policy pilot-v1"),
        (json!([source]), "source drafts"),
        (json!([base, duplicate]), "distinct evaluation cases"),
        (json!([duplicate]), "share at least one held-out case"),
        (json!([extra_base]), "share at least one held-out case"),
        (json!([active]), "closed tasks"),
        (json!([no_evidence]), "citing evidence"),
    ] {
        assert!(validate(ids).unwrap_err().to_string().contains(expected));
    }
    let root_comparison = d.validate_rsi_policy(serde_json::from_value(json!({
        "policy_id":"pilot-v1","task_ids":[base],"baseline_task_ids":[candidate],"conclusion":"Compare."
    }))?);
    assert!(
        root_comparison
            .unwrap_err()
            .to_string()
            .contains("requires a parent")
    );
    // Persisted pre-ledger validations still count but have no observed metrics.
    d.connect()?.execute(
        "INSERT INTO rsi_validations(policy,report) VALUES('pilot-v2',?)",
        [
            json!({"origin":"host_report","task_ids":[candidate],"conclusion":"Legacy."})
                .to_string(),
        ],
    )?;
    let list = read(json!({}))?;
    assert_eq!(
        list["policy_summaries"][0],
        json!({"policy_id":"pilot-v2","parent_policy_id":"pilot-v1",
        "validation_count":1,"latest_summary":null})
    );
    let ids = json!([extra_base, base]);
    let report = validate(ids.clone())?;
    let comparison = &report["paired_comparison"];
    assert_eq!(comparison["origin"], "server_ledger");
    assert_eq!(comparison["parent_policy_id"], "pilot-v1");
    assert_eq!(comparison["baseline_task_ids"], ids);
    assert_eq!(comparison["pairing_key"], "case_fingerprint");
    assert_eq!(comparison["paired_case_count"], 1);
    assert_eq!(comparison["isolated_draft_pairs"], 1);
    assert_eq!(comparison["shared_draft_pairs"], 0);
    assert_eq!(report["observed"]["tasks"], 2);
    assert_eq!(comparison["baseline"]["tasks"], 1);
    assert_eq!(comparison["candidate"]["tasks"], 1);
    assert_eq!(
        comparison["delta"],
        json!({"selected":-1,"delivered":-1,"pixel_matched_deliveries":-1,
        "first_pixel_matched_deliveries":-1,"published_exports":-1,"tasks_with_multiple_published_exports":0,
        "mean_steps":-2.0,"non_monotonic_selections":-1})
    );
    let list = read(json!({}))?;
    assert_eq!(
        read(json!({"policy_id":"pilot-v2"}))?["recent_validations"][0],
        report
    );
    assert_eq!(list["recent_policy_ids"], json!(["pilot-v2", "pilot-v1"]));
    assert_eq!(
        list["policy_summaries"],
        json!([
            {"policy_id":"pilot-v2","parent_policy_id":"pilot-v1","validation_count":2,"latest_summary":{
                "tasks":2,"delivered":0,"pixel_matched_deliveries":0,"mean_steps":1.0,"has_paired_comparison":true}},
            {"policy_id":"pilot-v1","parent_policy_id":null,"validation_count":0,"latest_summary":null}
        ])
    );
    // Two pre-fingerprint tasks can still pair by draft ID; don't infer cross-draft matches.
    let same_draft = close_task(&d, draft_cand, "pilot-v1", "stop")?;
    d.connect()?.execute(
        "UPDATE rsi_tasks SET state=json_remove(state,'$.case_fingerprint') WHERE id IN (?,?,?)",
        params![base, same_draft, candidate],
    )?;
    assert!(
        d.read_rsi(TaskQuery {
            task_id: base.clone()
        })?
        .get("case_fingerprint")
        .is_none()
    );
    assert!(
        validate(json!([base]))
            .unwrap_err()
            .to_string()
            .contains("share at least one held-out case")
    );
    let legacy = validate(json!([same_draft]))?;
    assert_eq!(legacy["paired_comparison"]["shared_draft_pairs"], 1);
    assert_eq!(legacy["paired_comparison"]["isolated_draft_pairs"], 0);
    Ok(())
}

#[test]
fn evidence_guide_is_discoverable_and_independent_of_stored_rules() -> Result<()> {
    let home = tempfile::tempdir()?;
    let drafts = Drafts::open(home.path())?;
    let read = |args| drafts.read_rsi_policy(serde_json::from_value(args)?);
    let mut list = read(json!({"include_evidence_guide":true}))?;
    let guide = list
        .as_object_mut()
        .unwrap()
        .remove("evidence_guide")
        .unwrap();
    assert_eq!(list, read(json!({}))?);
    let mut pinned = read(json!({"policy_id":"pilot-v1","include_evidence_guide":true}))?;
    assert_eq!(
        pinned.as_object_mut().unwrap().remove("evidence_guide"),
        Some(guide.clone())
    );
    assert_eq!(
        pinned,
        read(json!({"policy_id":"pilot-v1","include_evidence_guide":false}))?
    );
    assert_eq!(guide["version"], "paper-homework/2");
    let old = read(json!({"evidence_guide_version":"paper-homework/1"}))?;
    assert_eq!(old["evidence_guide"]["version"], "paper-homework/1");
    assert!(
        old["evidence_guide"]["checks"]
            .get("formula_rendering")
            .is_none()
    );
    assert!(read(json!({"evidence_guide_version":"unknown"})).is_err());
    for name in [
        "paper_and_rulings",
        "focus_and_contrast",
        "pages_and_delivery",
        "table_cells",
        "diagram_branches",
        "formula_rendering",
        "mixed_content_projection",
    ] {
        let check = &guide["checks"][name];
        assert!(!check["sources"].as_array().unwrap().is_empty());
        assert!(!check["limits"].as_str().unwrap().is_empty());
        for call in check["calls"].as_array().unwrap() {
            let mut args = call["arguments"].clone();
            args["draft_id"] = json!("example");
            args["revision"] = json!(1);
            if call.get("region_from").is_some() {
                args["region"] = json!([[1, 1], [40, 1], [40, 20], [1, 20]]);
            }
            match call["tool"].as_str().unwrap() {
                "preview_handwriting" => {
                    serde_json::from_value::<crate::Preview>(args)?;
                }
                "read_section" => {
                    serde_json::from_value::<crate::Read>(args)?;
                }
                "export_handwriting" => {
                    serde_json::from_value::<crate::Export>(args)?;
                }
                other => panic!("Unknown guide tool {other}"),
            }
        }
    }
    Ok(())
}

#[test]
fn full_page_and_task_receipt_commit_together_at_capacity_or_after_close() -> Result<()> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let home = tempfile::tempdir()?;
    let drafts = Drafts::open(home.path())?;
    let id = create(&drafts, "One.")?;
    let task_id = start(&drafts, &id, "pilot-v1")?;
    let snapshot = drafts.snapshot(&id, Some(1))?;
    let t = task(&drafts.connect()?, &task_id)?;
    let prepared = |color| -> Result<crate::preview::Prepared> {
        let image = image::RgbaImage::from_pixel(240, 320, image::Rgba([color, color, color, 255]));
        let png = STANDARD.encode(handwriting_core::export::png(&image)?);
        let sample = crate::review::PageSample {
            table_candidates: vec![],
            baselines: vec![],
            text: vec![],
            drawings: vec![],
            content_sha256: "sample".into(),
        };
        crate::review::page(
            &snapshot,
            1,
            1,
            &png,
            &sample,
            &crate::paper::focus::Cache::default(),
            &handwriting_core::Cancellation::default(),
        )
        .map(crate::preview::Prepared::FullPage)
    };
    let request = json!({"draft_id":id,"revision":1,"view":"review","rsi_task_id":task_id});
    let file = |page| drafts.file_task_preview(&t, 1, request.clone(), page);
    let counts = || -> Result<(u32, u32)> {
        Ok(drafts.connect()?.query_row("SELECT (SELECT count(*) FROM review_observations), (SELECT count(*) FROM rsi_previews)",[],|r| Ok((r.get(0)?,r.get(1)?)))?)
    };
    let db = drafts.connect()?;
    for i in 0..63 {
        db.execute(
            "INSERT INTO rsi_previews(id,task,revision,receipt) VALUES(?,?,1,'{}')",
            params![format!("other-{i}"), task_id],
        )?;
    }
    let first = file(prepared(255)?)?.structured_content.unwrap();
    assert_eq!(counts()?, (1, 64));
    let replay = file(prepared(255)?)?.structured_content.unwrap();
    assert_eq!(first, replay);
    assert_eq!(counts()?, (1, 64));

    let denied = file(prepared(240)?).unwrap_err();
    assert!(denied.to_string().contains("preview limit"));
    assert_eq!(counts()?, (1, 64));

    let in_flight = prepared(230)?;
    let review_id = first["review_id"].as_str().unwrap();
    decide(&drafts, &task_id, 0, 1, "select", &[review_id])?;
    let closed = file(in_flight).unwrap_err();
    assert!(closed.to_string().contains("Task advanced"));
    assert_eq!(counts()?, (1, 64));
    assert_eq!(
        snapshot.page_observation(1, 1, false)?["review_id"],
        review_id
    );
    Ok(())
}
