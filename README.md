# docklet-ext-doc

[Docklet](https://github.com/SliverKeigo/docklet-app) 的可选 **数据字典导出（Data Dictionary）** 扩展（纯 Rust 实现，零运行期依赖，单文件 < 500 KB）。预编译发布覆盖 macOS（`arm64` / `x64`）、Linux（`x64`）与 Windows（`x64`）。

## 功能特性

- **全模式一键导出**（模式右键 →「导出数据字典…」或 `⌘P`）：收集整个模式下全部表的注释、字段明细（类型、可空、默认值、主键/外键标记、列注释）、索引与外键关联关系。
- **双格式文档输出**：同时生成结构化 **Markdown（`.md`）** 与美观的**离线单文件 HTML（`.html`）** 数据字典（内置侧边表目录、即时关键词搜索过滤，并对全部表名与注释执行 XSS 安全转义）。
- **可配置导出选项**：支持开关是否包含索引与约束明细、是否包含外键关联总览，以及按表名排序或按字段数降序排列。

## 安装

在 Docklet 的 **设置 → 扩展** 中找到「数据字典导出 (Data Dictionary)」点击手动安装即可（永不静默自动下载），或本地构建后选择 **从本地目录安装…**。

## 本地开发与测试

```sh
cargo test
cargo build --release
mkdir -p dist/schema-doc
cp target/release/docklet-ext-doc manifest.json dist/schema-doc/
```

## 发布

同步更新 `Cargo.toml` 与 `manifest.json` 中的 `version`，推送后打 tag `v<version>`。GitHub Actions 会交叉构建四平台安装包并连同 `extension.json` 发布到 Releases。

## License

[MIT](./LICENSE)
