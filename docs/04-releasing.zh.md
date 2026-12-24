# 04 · 发版
> 🌐 [English](04-releasing.md)

> 📚 文档集：[README](../README.zh.md) · [01 架构](01-architecture.zh.md) · [02 协议笔记](02-protocol-notes.zh.md) · [03 配置格式](03-config-format.zh.md) · **04 发版**

这一页写给维护者。它说明怎么发布新版本，以及已安装的应用怎么得到新版本。

---

## 1. 发布一个版本

1. 修改 `apps/halokey/tauri.conf.json` 和根目录 `Cargo.toml` 里的版本，后者在 `[workspace.package]` 下面。两处版本必须一样。
2. 提交修改。
3. 推送名为 `vX.Y.Z` 的标签。如果标签和两处版本不一致，发布任务会失败。
4. 等 CI 完成。它会编译安装包，生成 `latest.json`，并在 GitHub 上创建草稿。
5. 检查草稿，然后发布。发布之前，用户收不到更新。

CI 会编译这些安装包：

| 系统 | 安装包 | 处理器 |
|---|---|---|
| Linux | `.deb` | x86_64、arm64 |
| macOS | `.app`、`.dmg` | x86_64、arm64 |
| Windows | NSIS、MSI | x86_64 |

没有 AppImage，因为 AppImage 不能安装 udev 规则。

## 2. 在自己的电脑上编译安装包

先安装 Tauri 命令行工具，然后在 `apps/halokey` 里运行其中一条命令：

```sh
cargo tauri build --bundles deb --no-sign
cargo tauri build --bundles dmg
```

安装包在 `target/release/bundle/` 里。如果编译因为没有设置 `TAURI_SIGNING_PRIVATE_KEY` 而停止，加上 `--no-sign`。它会跳过更新签名，自己用时不需要这个签名。

## 3. macOS 证书

CI 用 HaloKey 自己的证书给 macOS 版签名。它不是 Apple Developer ID，Apple 也没有公证这个应用。证书在仓库的 secrets `MACOS_SIGNING_CERT` 和 `MACOS_SIGNING_CERT_PASSWORD` 里。

不要更换这张证书。macOS 的"辅助功能"权限和它绑定，换了证书，所有 macOS 用户都要重新授权。发布任务会检查证书的 SHA-1，如果变了就会失败。

0.1.1 和更早的版本没有用这张证书。从这些版本更新后，旧的权限看起来还是开着，但已经没有作用。用户必须把 HaloKey 从"辅助功能"列表里移除，再加回去。自己编译的应用，每次编译后也要这样做。

## 4. 更新怎么工作

- 已安装的应用在启动 30 秒后读取 `https://github.com/jiangzhuo/halokey/releases/latest/download/latest.json`，之后每 6 小时读取一次。
- 每个新版本只通知一次。更新也会显示在托盘菜单和设置页里。
- 用户同意后，HaloKey 下载更新，检查签名，安装，然后重新启动。
- 在 Linux 上，系统会要求输入管理员密码。如果用户取消，系统可能再问一次，然后报告安装失败。
- 从编译文件夹里运行的应用不会检查更新。
- 如果某个版本还没有更新功能，用户要手动更新一次。
