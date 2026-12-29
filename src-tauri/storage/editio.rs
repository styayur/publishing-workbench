//! Additive side tables. Version-one clients still own the original tables.
use super::*;
use serde_json::{json, Value};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS edition_heads(id TEXT PRIMARY KEY, version INTEGER NOT NULL, header TEXT NOT NULL, content TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS edition_revisions(id TEXT, version INTEGER, snapshot TEXT NOT NULL, PRIMARY KEY(id,version));
CREATE TABLE IF NOT EXISTS edition_rescue(session TEXT PRIMARY KEY, snapshot TEXT NOT NULL);
";
fn conflict() -> Error {
    Error::new(
        "conflict",
        "版本或源文件已变化。已保留本地修改，请先对比或另存副本。",
    )
}

impl Store {
    pub(super) fn init_editio(db: &mut Connection) -> Result<()> {
        let tx = db.transaction().map_err(db_error)?;
        tx.execute_batch(SCHEMA).map_err(db_error)?;
        tx.prepare("SELECT id,version,header,content FROM edition_heads LIMIT 0")
            .map_err(db_error)?;
        tx.prepare("SELECT id,version,snapshot FROM edition_revisions LIMIT 0")
            .map_err(db_error)?;
        tx.prepare("SELECT session,snapshot FROM edition_rescue LIMIT 0")
            .map_err(db_error)?;
        tx.commit().map_err(db_error)
    }
    pub fn edition_query(
        &self,
        op: &str,
        id: &str,
        session: &str,
        mut row: Value,
    ) -> Result<Value> {
        let mut db = self.lock()?;
        let query = |sql: &str, key: &str| -> Result<Value> {
            let mut stmt = db.prepare(sql).map_err(db_error)?;
            let records = stmt
                .query_map([key], |r| r.get::<_, String>(0))
                .map_err(db_error)?;
            let values = records
                .map(|r| decode::<Value>(&r.map_err(db_error)?))
                .collect::<Result<Vec<_>>>()?;
            Ok(Value::Array(values))
        };
        match op{
       "index"=>return query("SELECT header FROM edition_heads WHERE ?1 IS NOT NULL UNION ALL SELECT json_object('legacy',json_remove(content_json,'$.body')) FROM articles WHERE article_id NOT IN (SELECT id FROM edition_heads) AND (json_extract(content_json,'$.title')<>'' OR json_extract(content_json,'$.body')<>'')",id),
       "search"=>return query("SELECT json_quote(id) FROM edition_heads WHERE instr(lower(json_extract(content,'$.body') || ' ' || json_extract(content,'$.summary')),lower(?1))>0 UNION SELECT json_quote(article_id) FROM articles WHERE article_id NOT IN (SELECT id FROM edition_heads) AND instr(lower(json_extract(content_json,'$.body') || ' ' || json_extract(content_json,'$.summary')),lower(?1))>0",id),
       "revisions"=>return query("SELECT snapshot FROM edition_revisions WHERE id=?1 ORDER BY version DESC LIMIT 20",id),
       "rescue"=>return query("SELECT json_object('session',session,'row',json(snapshot)) FROM edition_rescue WHERE ?1 IS NOT NULL",id),
       "get"=>{
          let current:Option<(String,String)>=db.query_row("SELECT header,content FROM edition_heads WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(db_error)?;
          if let Some((a,b))=current{return Ok(json!({"head":decode::<Value>(&a)?,"content":decode::<Content>(&b)?}))}
          let old:Option<String>=db.query_row("SELECT content_json FROM articles WHERE article_id=?1",[id],|r|r.get(0)).optional().map_err(db_error)?;
          return match old {Some(s)=>Ok(json!({"legacy":decode::<Content>(&s)?})),None=>Ok(Value::Null)}
       }
       "discard"=>{db.execute("DELETE FROM edition_rescue WHERE session=?1",[session]).map_err(db_error)?;return Ok(Value::Null)}
       "stage"|"save"=>{},
       _=>return Err(conflict())
    }
        let c: Content = serde_json::from_value(row["content"].clone()).map_err(|_| conflict())?;
        let h = &row["head"];
        if uuid::Uuid::parse_str(id).is_err()
            || c.article_id != id
            || h["id"] != id
            || h["title"] != c.title
            || h["slug"] != c.slug
            || session.is_empty()
            || c.body.len() > 2_000_000
        {
            return Err(conflict());
        }
        if op == "stage" {
            db.execute("INSERT INTO edition_rescue VALUES(?1,?2) ON CONFLICT(session) DO UPDATE SET snapshot=excluded.snapshot",params![session,encode(&row)?]).map_err(db_error)?;
            return Ok(Value::Null);
        }
        let version = h["version"]
            .as_i64()
            .filter(|n| *n >= 0 && *n < 9_007_199_254_740_991)
            .ok_or_else(conflict)?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(db_error)?;
        let old: Option<(i64, String, String)> = tx
            .query_row(
                "SELECT version, header, content FROM edition_heads WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_error)?;
        if old.as_ref().map_or(0, |x| x.0) != version {
            return Err(conflict());
        }
        if let Some((_, head, body)) = old {
            let prev = decode::<Value>(&head)?;
            if prev["publishedDate"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
                && prev["publishedDate"] != h["publishedDate"]
            {
                return Err(conflict());
            }
            let snapshot = json!({"head":prev,"content":decode::<Content>(&body)?});
            tx.execute(
                "INSERT INTO edition_revisions VALUES(?1,?2,?3)",
                params![id, version, encode(&snapshot)?],
            )
            .map_err(db_error)?;
        } else if let Some(raw) = tx
            .query_row(
                "SELECT content_json FROM articles WHERE article_id=?1",
                [id],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?
        {
            tx.execute(
                "INSERT INTO edition_revisions VALUES(?1,0,?2)",
                params![id, encode(&json!({"legacy":decode::<Content>(&raw)?}))?],
            )
            .map_err(db_error)?;
        }
        row["head"]["version"] = json!(version + 1);
        tx.execute("INSERT INTO edition_heads VALUES (?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET version=excluded.version,header=excluded.header,content=excluded.content",params![id,version+1,encode(&row["head"])?,encode(&c)?]).map_err(db_error)?;
        tx.execute("DELETE FROM edition_rescue WHERE session=?1", [session])
            .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn durable_conflict_and_recovery() {
        let store = Store::memory().unwrap();
        let c = Content::default();
        let id = &c.article_id;
        let row = json!({"head":{"id":id,"version":0,"title":"","slug":"","publishedDate":"2024-02-29"},"content":c});
        let run = |op, s, v| store.edition_query(op, id, s, v);
        run("stage", "a", row.clone()).unwrap();
        let mut saved = run("save", "a", row.clone()).unwrap();
        run("stage", "b", row.clone()).unwrap();
        assert!(run("save", "b", row).is_err());
        assert_eq!(run("rescue", "", Value::Null).unwrap()[0]["session"], "b");
        assert_eq!(run("get", "", Value::Null).unwrap(), saved);
        saved["head"]["publishedDate"] = json!("2030-01-01");
        assert!(run("save", "c", saved.clone()).is_err());
        saved["head"]["publishedDate"] = json!("2024-02-29");
        run("save", "a", saved).unwrap();
        assert_eq!(
            run("revisions", "", Value::Null).unwrap()[0]["head"]["version"],
            1
        );
    }
}

#[cfg(test)]
mod interruption {
    use super::*;
    #[test]
    fn incomplete_schema_rolls_back_and_reopens() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("migration.sqlite3");
        {
            let store = Store::open(&file).unwrap();
            store.set_setting("legacy", "中文").unwrap();
            store.lock().unwrap().execute_batch("DROP TABLE edition_revisions; DROP TABLE edition_heads; CREATE TABLE edition_revisions(wrong INTEGER);").unwrap();
        }
        assert!(Store::open(&file).is_err());
        {
            let db = Connection::open(&file).unwrap();
            assert!(db.prepare("SELECT * FROM edition_heads").is_err());
            db.execute_batch("DROP TABLE edition_revisions").unwrap();
        }
        for _ in 0..2 {
            assert_eq!(
                Store::open(&file)
                    .unwrap()
                    .setting("legacy")
                    .unwrap()
                    .as_deref(),
                Some("中文")
            );
        }
    }
}
