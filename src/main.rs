use std::collections::HashSet;
use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    #[serde(default)]
    dialect: String,
    #[serde(default)]
    schema: Option<String>,
    #[serde(default)]
    options: Value,
    #[serde(default)]
    data: DataInput,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DataInput {
    #[serde(default)]
    tables: Vec<TableInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TableInput {
    #[serde(default)]
    schema: String,
    name: String,
    #[serde(default)]
    columns: Vec<ColumnInput>,
    #[serde(default)]
    details: Option<DetailsInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ColumnInput {
    name: String,
    #[serde(default)]
    data_type: String,
    #[serde(default = "default_true")]
    nullable: bool,
    #[serde(default)]
    primary_key: bool,
    #[serde(default)]
    default_value: Option<String>,
    #[serde(default)]
    comment: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DetailsInput {
    #[serde(default)]
    comment: Option<String>,
    #[serde(default)]
    indexes: Vec<IndexInput>,
    #[serde(default)]
    constraints: Vec<ConstraintInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexInput {
    name: String,
    #[serde(default)]
    unique: bool,
    #[serde(default)]
    index_type: Option<String>,
    #[serde(default)]
    columns: Vec<IndexColInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexColInput {
    name: String,
    #[serde(default)]
    descending: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConstraintInput {
    #[serde(default)]
    name: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    columns: Vec<String>,
    #[serde(default)]
    condition: Option<String>,
    #[serde(default)]
    references: Option<FkRefInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FkRefInput {
    #[serde(default)]
    schema: String,
    table: String,
    #[serde(default)]
    columns: Vec<String>,
    #[serde(default)]
    on_delete: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum ExtView {
    Markdown { label: String, text: String },
    Code { label: String, text: String },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExtExport {
    label: String,
    file_name: String,
    ext: String,
    content: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    subtitle: Option<String>,
    views: Vec<ExtView>,
    exports: Vec<ExtExport>,
}

fn md_escape(s: &str) -> String {
    s.replace('|', "\\|").replace('\r', "").replace('\n', "<br>")
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn fk_column_set(table: &TableInput) -> HashSet<String> {
    let mut set = HashSet::new();
    if let Some(det) = &table.details {
        for c in &det.constraints {
            if c.kind == "foreignKey" {
                for col in &c.columns {
                    set.insert(col.to_uppercase());
                }
            }
        }
    }
    set
}

fn anchor_id(index: usize, name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    format!("tbl-{index}-{slug}")
}

fn render_markdown(schema: &str, dialect: &str, tables: &[TableInput], include_indexes: bool, include_relations: bool) -> String {
    let total_cols: usize = tables.iter().map(|t| t.columns.len()).sum();
    let total_fks: usize = tables
        .iter()
        .filter_map(|t| t.details.as_ref())
        .map(|d| d.constraints.iter().filter(|c| c.kind == "foreignKey").count())
        .sum();

    let mut md = format!(
        "# {schema} 数据字典\n\n- 数据库方言：`{dialect}`\n- 表数量：{} 张\n- 字段总数：{total_cols} 列\n- 外键关联：{total_fks} 条\n\n## 目录\n\n| # | 表名 | 列数 | 说明 |\n| ---: | --- | ---: | --- |\n",
        tables.len()
    );
    for (i, t) in tables.iter().enumerate() {
        let comment = t.details.as_ref().and_then(|d| d.comment.as_deref()).unwrap_or("");
        md.push_str(&format!(
            "| {} | `{}` | {} | {} |\n",
            i + 1,
            md_escape(&t.name),
            t.columns.len(),
            md_escape(comment)
        ));
    }

    if include_relations && total_fks > 0 {
        md.push_str("\n## 外键关联总览\n\n| 子表 | 外键列 | 关联父表 | 引用列 | 约束名 |\n| --- | --- | --- | --- | --- |\n");
        for t in tables {
            if let Some(det) = &t.details {
                for c in &det.constraints {
                    if c.kind == "foreignKey"
                        && let Some(r) = &c.references
                    {
                        let target = if r.schema.is_empty() || r.schema.eq_ignore_ascii_case(&t.schema) {
                            r.table.clone()
                        } else {
                            format!("{}.{}", r.schema, r.table)
                        };
                        md.push_str(&format!(
                            "| `{}` | `{}` | `{}` | `{}` | `{}` |\n",
                            md_escape(&t.name),
                            md_escape(&c.columns.join(", ")),
                            md_escape(&target),
                            md_escape(&r.columns.join(", ")),
                            md_escape(&c.name)
                        ));
                    }
                }
            }
        }
    }

    md.push_str("\n## 表结构明细\n");
    for t in tables {
        let fks = fk_column_set(t);
        md.push_str(&format!("\n### {}\n\n", t.name));
        if let Some(comment) = t.details.as_ref().and_then(|d| d.comment.as_deref()).filter(|s| !s.trim().is_empty()) {
            md.push_str(&format!("> {}\n\n", comment.trim()));
        }
        md.push_str("| 字段名 | 数据类型 | 键 | 可空 | 默认值 | 说明 |\n| --- | --- | --- | :---: | --- | --- |\n");
        for col in &t.columns {
            let mut keys = Vec::new();
            if col.primary_key {
                keys.push("PK");
            }
            if fks.contains(&col.name.to_uppercase()) {
                keys.push("FK");
            }
            let key_str = if keys.is_empty() { "-".to_string() } else { keys.join(" / ") };
            let null_str = if col.nullable { "YES" } else { "NO" };
            let def = col.default_value.as_deref().unwrap_or("-");
            let cmt = col.comment.as_deref().unwrap_or("");
            md.push_str(&format!(
                "| `{}` | `{}` | {} | {} | {} | {} |\n",
                md_escape(&col.name),
                md_escape(&col.data_type),
                key_str,
                null_str,
                md_escape(def),
                md_escape(cmt)
            ));
        }

        if include_indexes && let Some(det) = &t.details {
            if !det.indexes.is_empty() {
                md.push_str("\n**索引**\n\n| 索引名 | 唯一 | 字段 | 类型 |\n| --- | :---: | --- | --- |\n");
                for idx in &det.indexes {
                    let cols = idx
                        .columns
                        .iter()
                        .map(|c| if c.descending { format!("{} DESC", c.name) } else { c.name.clone() })
                        .collect::<Vec<_>>()
                        .join(", ");
                    md.push_str(&format!(
                        "| `{}` | {} | `{}` | {} |\n",
                        md_escape(&idx.name),
                        if idx.unique { "UNIQUE" } else { "-" },
                        md_escape(&cols),
                        md_escape(idx.index_type.as_deref().unwrap_or("BTREE"))
                    ));
                }
            }
            let extra_constraints: Vec<&ConstraintInput> = det.constraints.iter().filter(|c| c.kind != "primaryKey").collect();
            if !extra_constraints.is_empty() {
                md.push_str("\n**约束**\n\n| 约束名 | 类型 | 列 / 条件 |\n| --- | --- | --- |\n");
                for c in extra_constraints {
                    let desc = if let Some(r) = &c.references {
                        let on_del = r.on_delete.as_deref().map(|d| format!(" ON DELETE {d}")).unwrap_or_default();
                        format!("({}) → {}.{}({}){on_del}", c.columns.join(", "), r.schema, r.table, r.columns.join(", "))
                    } else if let Some(cond) = &c.condition {
                        cond.clone()
                    } else {
                        c.columns.join(", ")
                    };
                    md.push_str(&format!(
                        "| `{}` | `{}` | {} |\n",
                        md_escape(&c.name),
                        md_escape(&c.kind),
                        md_escape(&desc)
                    ));
                }
            }
        }
    }
    md
}

fn render_html(schema: &str, dialect: &str, tables: &[TableInput], include_indexes: bool, include_relations: bool) -> String {
    let total_cols: usize = tables.iter().map(|t| t.columns.len()).sum();
    let total_fks: usize = tables
        .iter()
        .filter_map(|t| t.details.as_ref())
        .map(|d| d.constraints.iter().filter(|c| c.kind == "foreignKey").count())
        .sum();

    let mut toc = String::new();
    let mut sections = String::new();

    for (i, t) in tables.iter().enumerate() {
        let id = anchor_id(i, &t.name);
        let comment = t.details.as_ref().and_then(|d| d.comment.as_deref()).unwrap_or("");
        let fks = fk_column_set(t);
        let search_blob = format!(
            "{} {} {}",
            t.name,
            comment,
            t.columns
                .iter()
                .map(|c| format!("{} {}", c.name, c.comment.as_deref().unwrap_or("")))
                .collect::<Vec<_>>()
                .join(" ")
        )
        .to_lowercase();

        toc.push_str(&format!(
            "<a class=\"toc-item\" href=\"#{id}\" data-search=\"{}\"><span class=\"toc-name\">{}</span><span class=\"toc-cnt\">{}</span></a>\n",
            html_escape(&search_blob),
            html_escape(&t.name),
            t.columns.len()
        ));

        sections.push_str(&format!(
            "<section class=\"card\" id=\"{id}\" data-search=\"{}\">\n<div class=\"card-head\"><h2>{}</h2><span class=\"pill\">{} 列</span></div>\n",
            html_escape(&search_blob),
            html_escape(&t.name),
            t.columns.len()
        ));
        if !comment.trim().is_empty() {
            sections.push_str(&format!("<p class=\"comment\">{}</p>\n", html_escape(comment.trim())));
        }
        sections.push_str("<table><thead><tr><th>字段名</th><th>类型</th><th>键</th><th>可空</th><th>默认值</th><th>说明</th></tr></thead><tbody>\n");
        for col in &t.columns {
            let mut badges = String::new();
            if col.primary_key {
                badges.push_str("<span class=\"badge pk\">PK</span>");
            }
            if fks.contains(&col.name.to_uppercase()) {
                badges.push_str("<span class=\"badge fk\">FK</span>");
            }
            let null_badge = if col.nullable {
                "<span class=\"muted\">YES</span>"
            } else {
                "<span class=\"badge req\">NOT NULL</span>"
            };
            sections.push_str(&format!(
                "<tr><td class=\"mono strong\">{}</td><td class=\"mono\">{}</td><td>{}</td><td>{}</td><td class=\"mono muted\">{}</td><td>{}</td></tr>\n",
                html_escape(&col.name),
                html_escape(&col.data_type),
                if badges.is_empty() { "<span class=\"muted\">-</span>" } else { &badges },
                null_badge,
                html_escape(col.default_value.as_deref().unwrap_or("-")),
                html_escape(col.comment.as_deref().unwrap_or(""))
            ));
        }
        sections.push_str("</tbody></table>\n");

        if include_indexes && let Some(det) = &t.details && !det.indexes.is_empty() {
            sections.push_str("<div class=\"sub\">索引</div><table><thead><tr><th>索引名</th><th>唯一</th><th>字段</th><th>类型</th></tr></thead><tbody>\n");
            for idx in &det.indexes {
                let cols = idx
                    .columns
                    .iter()
                    .map(|c| if c.descending { format!("{} DESC", c.name) } else { c.name.clone() })
                    .collect::<Vec<_>>()
                    .join(", ");
                sections.push_str(&format!(
                    "<tr><td class=\"mono\">{}</td><td>{}</td><td class=\"mono\">{}</td><td class=\"muted\">{}</td></tr>\n",
                    html_escape(&idx.name),
                    if idx.unique { "<span class=\"badge pk\">UNIQUE</span>" } else { "-" },
                    html_escape(&cols),
                    html_escape(idx.index_type.as_deref().unwrap_or("BTREE"))
                ));
            }
            sections.push_str("</tbody></table>\n");
        }
        sections.push_str("</section>\n");
    }

    let mut rel_section = String::new();
    if include_relations && total_fks > 0 {
        rel_section.push_str("<section class=\"card\" id=\"relations\"><div class=\"card-head\"><h2>外键关联总览</h2><span class=\"pill\">");
        rel_section.push_str(&format!("{total_fks} 条"));
        rel_section.push_str("</span></div><table><thead><tr><th>子表</th><th>外键列</th><th>父表</th><th>引用列</th><th>约束名</th></tr></thead><tbody>\n");
        for t in tables {
            if let Some(det) = &t.details {
                for c in &det.constraints {
                    if c.kind == "foreignKey" && let Some(r) = &c.references {
                        rel_section.push_str(&format!(
                            "<tr><td class=\"mono\">{}</td><td class=\"mono\">{}</td><td class=\"mono\">{}</td><td class=\"mono\">{}</td><td class=\"mono muted\">{}</td></tr>\n",
                            html_escape(&t.name),
                            html_escape(&c.columns.join(", ")),
                            html_escape(&r.table),
                            html_escape(&r.columns.join(", ")),
                            html_escape(&c.name)
                        ));
                    }
                }
            }
        }
        rel_section.push_str("</tbody></table></section>\n");
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>{schema_e} · 数据字典</title>
<style>
:root {{ --bg:#f8fafc; --card:#ffffff; --fg:#0f172a; --muted:#64748b; --border:#e2e8f0; --accent:#2563eb; --pk:#d97706; --fk:#0284c7; --req:#dc2626; }}
@media (prefers-color-scheme: dark) {{ :root {{ --bg:#0b1120; --card:#111827; --fg:#f1f5f9; --muted:#94a3b8; --border:#1f2937; --accent:#60a5fa; --pk:#fbbf24; --fk:#38bdf8; --req:#f87171; }} }}
* {{ box-sizing:border-box; }}
body {{ margin:0; font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif; background:var(--bg); color:var(--fg); display:flex; min-height:100vh; }}
aside {{ width:270px; flex-shrink:0; border-right:1px solid var(--border); background:var(--card); padding:16px; position:sticky; top:0; height:100vh; overflow:auto; }}
main {{ flex:1; padding:24px 32px; max-width:1160px; }}
h1 {{ margin:0 0 4px; font-size:20px; }}
.meta {{ color:var(--muted); font-size:12px; margin-bottom:14px; }}
#q {{ width:100%; padding:8px 10px; border:1px solid var(--border); border-radius:8px; background:var(--bg); color:var(--fg); margin-bottom:12px; font-size:13px; }}
.toc-item {{ display:flex; justify-content:space-between; align-items:center; padding:6px 8px; border-radius:6px; text-decoration:none; color:var(--fg); font-size:13px; }}
.toc-item:hover {{ background:var(--bg); color:var(--accent); }}
.toc-name {{ font-family:ui-monospace,SFMono-Regular,Menlo,monospace; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }}
.toc-cnt {{ font-size:11px; color:var(--muted); margin-left:8px; }}
.card {{ background:var(--card); border:1px solid var(--border); border-radius:10px; padding:16px 20px; margin-bottom:18px; }}
.card-head {{ display:flex; align-items:center; gap:10px; margin-bottom:8px; }}
.card-head h2 {{ margin:0; font-size:16px; font-family:ui-monospace,SFMono-Regular,Menlo,monospace; }}
.pill {{ font-size:11px; color:var(--muted); background:var(--bg); border:1px solid var(--border); padding:2px 8px; border-radius:999px; }}
.comment {{ margin:0 0 12px; color:var(--muted); font-size:13px; }}
.sub {{ margin:14px 0 6px; font-size:12px; font-weight:600; color:var(--muted); text-transform:uppercase; }}
table {{ width:100%; border-collapse:collapse; font-size:13px; }}
th, td {{ text-align:left; padding:7px 10px; border-bottom:1px solid var(--border); vertical-align:top; }}
th {{ color:var(--muted); font-weight:600; font-size:12px; background:var(--bg); }}
.mono {{ font-family:ui-monospace,SFMono-Regular,Menlo,monospace; font-size:12px; }}
.strong {{ font-weight:600; }}
.muted {{ color:var(--muted); }}
.badge {{ display:inline-block; padding:1px 6px; border-radius:4px; font-size:11px; font-weight:600; margin-right:4px; border:1px solid currentColor; }}
.badge.pk {{ color:var(--pk); }}
.badge.fk {{ color:var(--fk); }}
.badge.req {{ color:var(--req); }}
.hidden {{ display:none !important; }}
</style>
</head>
<body>
<aside>
  <h1>{schema_e}</h1>
  <div class="meta">{dialect_e} · {tbl_cnt} 表 · {total_cols} 列 · {total_fks} 外键</div>
  <input id="q" type="search" placeholder="筛选表名、字段名或注释…" autocomplete="off" />
  <nav id="toc">{toc}</nav>
</aside>
<main>
  {rel_section}
  {sections}
</main>
<script>
const input = document.getElementById('q');
input.addEventListener('input', () => {{
  const v = input.value.trim().toLowerCase();
  document.querySelectorAll('[data-search]').forEach((el) => {{
    el.classList.toggle('hidden', v !== '' && !el.dataset.search.includes(v));
  }});
}});
</script>
</body>
</html>
"#,
        schema_e = html_escape(schema),
        dialect_e = html_escape(dialect),
        tbl_cnt = tables.len(),
    )
}

fn handle(req: Request) -> Response {
    let schema = req
        .schema
        .filter(|s| !s.trim().is_empty())
        .or_else(|| req.data.tables.first().map(|t| t.schema.clone()).filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "SCHEMA".into());
    let dialect = if req.dialect.is_empty() { "sql" } else { &req.dialect };
    let include_indexes = req.options.get("includeIndexes").and_then(Value::as_bool).unwrap_or(true);
    let include_relations = req.options.get("includeRelations").and_then(Value::as_bool).unwrap_or(true);
    let sort_tables = req.options.get("sortTables").and_then(Value::as_str).unwrap_or("name");

    let mut tables = req.data.tables;
    if sort_tables == "columns" {
        tables.sort_by(|a, b| b.columns.len().cmp(&a.columns.len()).then_with(|| a.name.cmp(&b.name)));
    } else {
        tables.sort_by(|a, b| a.name.cmp(&b.name));
    }

    let md = render_markdown(&schema, dialect, &tables, include_indexes, include_relations);
    let html = render_html(&schema, dialect, &tables, include_indexes, include_relations);
    let total_cols: usize = tables.iter().map(|t| t.columns.len()).sum();
    let safe_base: String = schema
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();

    Response {
        ok: true,
        error: None,
        title: format!("{schema} · 数据字典"),
        subtitle: Some(format!("共 {} 张表 · {total_cols} 个字段", tables.len())),
        views: vec![
            ExtView::Markdown { label: "Markdown 预览".into(), text: md.clone() },
            ExtView::Code { label: "HTML 源码".into(), text: html.clone() },
        ],
        exports: vec![
            ExtExport {
                label: "导出离线 HTML 数据字典 (.html)…".into(),
                file_name: format!("{safe_base}-dictionary.html"),
                ext: "html".into(),
                content: html,
            },
            ExtExport {
                label: "导出 Markdown 文档 (.md)…".into(),
                file_name: format!("{safe_base}-dictionary.md"),
                ext: "md".into(),
                content: md,
            },
        ],
    }
}

fn main() {
    let mut input = String::new();
    if let Err(e) = io::stdin().read_to_string(&mut input) {
        let _ = writeln!(io::stderr(), "read stdin: {e}");
        std::process::exit(1);
    }
    let req: Request = match serde_json::from_str(&input) {
        Ok(r) => r,
        Err(e) => {
            let err = Response {
                ok: false,
                error: Some(format!("请求 JSON 无效：{e}")),
                title: "数据字典导出".into(),
                subtitle: None,
                views: vec![],
                exports: vec![],
            };
            println!("{}", serde_json::to_string(&err).unwrap());
            return;
        }
    };
    let resp = handle(req);
    let out = serde_json::to_string(&resp).expect("serialize response");
    let _ = io::stdout().write_all(out.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_markdown_and_xss_safe_html_dictionary_with_indexes_and_fks() {
        let req: Request = serde_json::from_value(json!({
            "dialect": "oracle",
            "schema": "HR",
            "options": { "includeIndexes": true, "includeRelations": true, "sortTables": "name" },
            "data": {
                "tables": [
                    {
                        "schema": "HR",
                        "name": "EMPLOYEES",
                        "columns": [
                            { "name": "EMPLOYEE_ID", "dataType": "NUMBER(6)", "nullable": false, "primaryKey": true, "comment": "员工编号" },
                            { "name": "DEPARTMENT_ID", "dataType": "NUMBER(4)", "nullable": true, "primaryKey": false, "comment": "<script>alert(1)</script> | 部门" }
                        ],
                        "details": {
                            "comment": "员工主表",
                            "indexes": [{ "name": "IDX_EMP_DEPT", "unique": false, "indexType": "BTREE", "columns": [{ "name": "DEPARTMENT_ID", "descending": false }] }],
                            "constraints": [{
                                "name": "FK_EMP_DEPT",
                                "kind": "foreignKey",
                                "columns": ["DEPARTMENT_ID"],
                                "references": { "schema": "HR", "table": "DEPARTMENTS", "columns": ["DEPARTMENT_ID"], "onDelete": "SET NULL" }
                            }]
                        }
                    }
                ]
            }
        }))
        .unwrap();

        let resp = handle(req);
        assert!(resp.ok);
        assert_eq!(resp.exports.len(), 2);
        let html = &resp.exports[0].content;
        let md = &resp.exports[1].content;

        // XSS payload strictly escaped in HTML, pipe escaped in Markdown.
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("IDX_EMP_DEPT"));
        assert!(html.contains("FK_EMP_DEPT"));
        assert!(md.contains("\\| 部门"));
        assert!(md.contains("PK"));
        assert!(md.contains("FK"));
    }
}
