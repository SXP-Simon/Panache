use super::{Drafts, Result, Value, json, json_column, topic};
use rusqlite::OptionalExtension;

impl Drafts {
    pub(crate) fn validation_opportunity(
        &self,
        draft_id: &str,
        revision: u32,
        export_id: &str,
        pages: &[Value],
    ) -> Result<Option<Value>> {
        let db = self.connect()?;
        // 2026-11-28：只从已经导出的作业找验证机会，候选不进入普通全文索引。
        let query = "
            WITH pages AS (
                SELECT value AS data,
                    EXISTS (
                        SELECT 1 FROM review_observations prev
                        WHERE prev.review_id=json_extract(value,'$.earlier_reference.review_id')
                        AND prev.draft=:draft AND prev.filed_at_revision=prev.revision
                        AND prev.pixel_sha256<>json_extract(value,'$.pixel_sha256')
                    ) AS changed
                FROM json_each(:pages)
            ),
            canonical(tag) AS (SELECT value FROM json_each(:topics)),
            pending AS (
                SELECT r.id,
                    count(c.tag) FILTER (WHERE c.tag<>:homework) AS canonical_specificity,
                    count(*) FILTER (WHERE c.tag IS NULL) AS extra_tags,
                    json_group_array(c.tag ORDER BY c.tag) FILTER (WHERE c.tag IS NOT NULL) AS matched_tags,
                    coalesce(json_group_array(t.tag ORDER BY t.tag) FILTER (WHERE c.tag IS NULL), '[]') AS extra_tag_list
                FROM experience_rules r JOIN experience_tags t ON t.rule_id=r.id
                LEFT JOIN canonical c ON c.tag=t.tag
                WHERE r.status='pending' GROUP BY r.id
            ),
            eligible AS (
                SELECT r.*, p.data,
                    NOT EXISTS (SELECT 1 FROM experience_cases
                        WHERE rule_id=r.id AND role='positive' AND passed=1) AS needs_positive,
                    NOT EXISTS (SELECT 1 FROM experience_cases
                        WHERE rule_id=r.id AND role='boundary' AND passed=1) AS needs_boundary,
                    p.changed
                FROM pages p CROSS JOIN pending r
                WHERE r.canonical_specificity>0 AND EXISTS (
                    SELECT 1 FROM export_files WHERE id=:export AND published=1
                    AND draft=:draft AND revision=:revision
                )
                AND NOT EXISTS (
                    SELECT 1 FROM json_each(r.matched_tags)
                    WHERE value NOT IN (SELECT value FROM json_each(p.data,'$.tags'))
                )
                AND NOT EXISTS (
                    SELECT 1 FROM experience_cases c WHERE c.rule_id=r.id AND (
                        c.draft=:draft OR EXISTS (
                            SELECT 1 FROM json_each(c.reviews) old JOIN pages final
                              ON json_extract(old.value,'$.pixel_sha256')=json_extract(final.data,'$.pixel_sha256')
                            WHERE json_extract(old.value,'$.revision')=c.revision
                        )
                    )
                )
            )
            SELECT id, data, needs_positive AND changed, needs_boundary, matched_tags, extra_tag_list
            FROM eligible
            WHERE needs_boundary OR (needs_positive AND changed)
            ORDER BY (needs_positive + needs_boundary), extra_tags ASC, (needs_positive AND changed) DESC,
                canonical_specificity DESC, id, json_extract(data,'$.section'), json_extract(data,'$.page')
            LIMIT 1";
        let pages = serde_json::to_string(pages)?;
        let selected = db.query_row(query, rusqlite::named_params! {
            ":draft": draft_id, ":revision": revision, ":export": export_id, ":pages": pages,
            ":topics": serde_json::to_string(topic::CANONICAL)?, ":homework": topic::HOMEWORK,
        }, |row| {
            Ok((
                row.get::<_, String>(0)?,
                json_column(row, 1)?,
                row.get::<_, bool>(2)?,
                row.get::<_, bool>(3)?,
                json_column(row, 4)?,
                json_column(row, 5)?,
            ))
        }).optional()?;
        Ok(selected.map(|(id, page, positive, boundary, tags, extra_tags)| {
            let mut kinds = Vec::new();
            let mut reviews = vec![page["reference"].clone()];
            if positive {
                kinds.push("positive");
                reviews.push(page["earlier_reference"].clone());
            }
            if boundary {
                kinds.push("boundary");
            }
            let mut offer = json!({
                "status":"pending", "optional":true, "matched_tags":tags,
                "read_candidate":{"tool":"read_homework_experience","arguments":{"rule_id":id}},
                "validation":{
                    "tool":"validate_homework_experience", "possible_kinds":kinds,
                    "evidence":{"draft_id":draft_id,"revision":revision,"export_id":export_id,
                        "section":page["section"],"page":page["page"],"reviews":reviews}
                },
                "guidance":"按原样交付已选文件。可以读取这条候选，判断本次已有记录能否独立验证它。正例要看到相同做法已经解决了问题；边界例要看到同类但原本正确或条件不适用的内容本来就应保留。只有确实观察到收益、无误伤或反例才提交，对照不足或不适用就跳过。填写 kind、passed、reason，并引用当前导出和相关检查单。无需为验证改稿、补看页面或重新导出。"
            });
            if extra_tags.as_array().is_some_and(|tags| !tags.is_empty()) {
                offer["extra_tags"] = extra_tags;
            }
            offer
        }))
    }
}
