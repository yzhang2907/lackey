# 04 · 发版
> 🌐 [English](04-releasing.md)

> 📚 文档集：[README](../README.zh.md) · [01 架构](01-architecture.zh.md) · [02 协议笔记](02-protocol-notes.zh.md) · [03 配置格式](03-config-format.zh.md) · **04 发版**

这一页写给维护者。它说明怎么发布新版本。Lackey 还没有发布过版本。

---

## 1. 发布一个版本

1. 修改 `apps/lackey/tauri.conf.json` 和根目录 `Cargo.toml` 里的版本，后者在 `[workspace.package]` 下面。两处版本必须一样。
2. 提交修改。
3. 推送名为 `vX.Y.Z` 的标签。如果标签和两处版本不一致，发布任务会失败。
4. 等 CI 完成。它会编译安装包，并在 GitHub 上创建草稿。
5. 检查草稿，然后发布。

CI 会编译这些安装包：

| 系统 | 安装包 | 处理器 |
|---|---|---|
| Linux | `.deb` | x86_64、arm64 |
| macOS | `.app`、`.dmg` | x86_64、arm64 |
| Windows | NSIS、MSI | x86_64 |

没有 AppImage，因为 AppImage 不能安装 udev 规则。

## 2. 在自己的电脑上编译安装包

先安装 Tauri 命令行工具，然后在 `apps/lackey` 里运行其中一条命令：

```sh
cargo tauri build --bundles deb
cargo tauri build --bundles dmg
```

安装包在 `target/release/bundle/` 里。

## 3. macOS 签名

CI 不用证书给 macOS 版签名，Apple 也没有公证这个应用。每次换新版本后，macOS 用户都必须把 Lackey 从"辅助功能"列表里移除，再加回去。有了自己的证书就能解决这个问题。

## 4. 更新功能已关闭

Lackey 不会检查更新。代码还在，但 `apps/lackey/tauri.conf.json` 里的更新公钥属于 HaloKey。要打开更新功能：

1. 用 `cargo tauri signer generate` 生成新密钥。请保管好私钥。如果丢了，已安装的应用就再也不能更新。
2. 把公钥写进 `apps/lackey/tauri.conf.json` 的 `plugins.updater.pubkey`，并把 `bundle.createUpdaterArtifacts` 设为 `true`。
3. 在 `apps/lackey/src/update.rs` 里把 `UPDATES_ENABLED` 设为 `true`。
4. 修改发布任务，让它给安装包签名，收集 `.sig` 文件和 macOS 的 `.app.tar.gz` 文件，并用 `tools/make_latest_json.py` 生成 `latest.json`。可以参考 HaloKey 的发布任务。
