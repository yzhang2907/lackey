<div align="center">

<img src="apps/lackey/icons/128x128@2x.png" alt="" width="112">

# Lackey

**Ulanzi Vibe Key を、思いどおりに。**

3 つのキー、ノブ、ライトを自由に設定できます。無料のオープンソースです。

**[macOS、Windows、Linux 版をダウンロード](https://github.com/yzhang2907/lackey/releases/latest)**

🌐 [English](README.md) &nbsp; [中文](README.zh.md)

</div>

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/keymap-light.png">
  <img src="docs/screenshots/keymap-dark.png" alt="キーマップ画面。デバイスの画像と、各キーの動作が並んでいる" width="100%">
</picture>

## できること

<img src="docs/screenshots/halo.png" alt="ハロー。中央のノブが、選んだ項目のほうを向く丸いメニュー" width="300" align="right">

### ノブでメニューを開く

ノブを押すと、画面に丸いメニュー「ハロー」が開きます。ノブを回して項目を選び、もう一度押すと実行します。

項目には、キー入力、アプリの起動、マクロ、別のハローを開く動作を設定できます。

### 1 つのキーに複数の役割を

押す、2 回押し、長押しに、それぞれ違う動作を設定できます。レイヤーを切り替えると、すべての動作をまとめて変えられます。

「押して固定」を使うと、1 回押すとキーを押したままにし、もう一度押すと離します。押している間だけ話すアプリで便利です。

<br clear="right">

### 光らせ方を選ぶ

ライトはレイヤーごとに 1 つずつ設定できます。プリセットから選ぶこともできます。キーを押したときや、ノブを回したときだけ光らせることもできます。

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/lights-light.png">
  <img src="docs/screenshots/lights-dark.png" alt="ライト画面。各ライトのモードと、プリセットが並んでいる" width="100%">
</picture>

### そのほか

- キー入力、マウスのクリック、スクロール、ポインターの移動を送れます。
- アプリを切り替えたり、マクロを実行したりできます。
- ノイズ低減、スリープと自動電源オフまでの時間を設定できます。
- バッテリーの残量を表示します。

## インストール

| システム | 手順 |
|---|---|
| Linux | [Install on Linux](docs/install-linux.md)（英語）を見てください。Debian、Ubuntu、Arch、CachyOS、Fedora の手順があります |
| macOS | [Install on macOS](docs/install-macos.md)（英語）を見てください |
| Windows | [最新リリース](https://github.com/yzhang2907/lackey/releases/latest)から `.msi` か `-setup.exe` をダウンロードして実行してください |

### システムごとの対応

Lackey はまだ開発の初期段階です。一部の機能はシステムによって違います。

| 機能 | Linux | macOS | Windows |
|---|---|---|---|
| キーとノブ | 使えます | 使えます | 未テストです |
| マウス出力 | 使えます | 未テストです | 未テストです |
| ハローメニュー | 使えます。Wayland では、メニューの位置はデスクトップが決めます | 未テストです | 未テストです |
| アプリの切り替え | X11 で使えます。Wayland では、XWayland で動くアプリだけが見つかります | まだ使えません | まだ使えません |

## 使い方

ウィンドウを閉じても、Lackey は動き続けます。もう一度開くには、トレイかメニューバーの Lackey アイコンをクリックします。

ボタンの動作を変えるには：

1. 「キーマップ」画面を開いて、ボタンを選びます。
2. 動作を選びます。
3. 「保存」をクリックします。

上のキーを押すとスペースを押したままにし、もう一度押すと離すようにするには、「上のキー」を選んでから「押す」を選びます。スペースを選び、「押して固定」を選びます。

設定は、Lackey が動いている間だけ有効です。Lackey は 1 つだけ起動してください。2 つ起動すると、1 回押すたびに 2 回入力されます。

Linux では、設定は `~/.config/lackey/keymap.json` に保存されます。`docs/examples` にサンプルがあります。試すには、「設定」画面を開き、「キーマップファイル」の「キーマップを置き換え」で「ファイルをインポート…」をクリックします。今のキーマップは置き換わるので、残したい場合は先にエクスポートしてください。

## アップデート

Lackey はアップデートを確認しません。[リリースページ](https://github.com/yzhang2907/lackey/releases/latest)から新しいバージョンをダウンロードして、上書きインストールしてください。

## コマンドライン

<details>
<summary>ターミナルからデバイスを使う</summary>

ターミナルからもデバイスを使えます。次のコマンドは、デバイスから読み取るだけです。

```sh
cargo run -p lackey-cli -- list      # レシーバーを探す
cargo run -p lackey-cli -- status    # バッテリー残量と、電源が入っているかを表示する
cargo run -p lackey-cli -- keys      # デバイスに保存されたキーを表示する
```

次のコマンドは、ウィンドウなしで Lackey を動かします。使う前にアプリを終了してください。

```sh
cargo run -p lackey-cli -- run --config docs/examples/knob-moves-pointer.json
```

すべてのコマンドを見るには、`cargo run -p lackey-cli -- --help` を実行します。`set-key` はデバイスに保存されたキーを書き換えるので、注意してください。元に戻せるように、表示される古い値を控えておいてください。

</details>

## ドキュメント

| # | ドキュメント | 内容 |
|---|---|---|
| 01 | [Architecture](docs/01-architecture.md) | コードの構成と、わかっているリスク |
| 02 | [Protocol Notes](docs/02-protocol-notes.md) | デバイスとパソコンの通信方法 |
| 03 | [Configuration Format](docs/03-config-format.md) | キーマップファイルの書き方 |
| 04 | [Releasing](docs/04-releasing.md) | 新しいバージョンの公開方法 |

これらのドキュメントは英語と中国語だけです。コードを変更する場合は、[AGENTS.md](AGENTS.md) にあるプロジェクトのルールを読んでください。

## 謝辞

Lackey は、次のプロジェクトの成果を使っています。どれも MIT ライセンスです。ライセンスの全文は [LICENSE](LICENSE) と [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) にあります。

- [HaloKey](https://github.com/jiangzhuo/halokey) は、jiangzhuo さんが作ったアプリで、Lackey の出発点です。コードの大部分はここから来ています。Lackey は別のプロジェクトなので、Lackey の問題は HaloKey ではなく、ここに報告してください。
- [olanzi](https://github.com/MrCroxx/olanzi) は、Croxx さんが作った同じデバイス用の macOS アプリです。デバイスについての知識の多くは、このプロジェクトの記録から来ています。コードとテストの一部も使っていて、キーマップの形式もここから作りました。
- [vibed](https://github.com/ihavespoons/vibed) は、Ben Gittins さんが作った macOS の常駐サービスです。マウス、電源、マイク、スタンバイ、ライトのコマンドの使い方は、ここからわかりました。
- [Open VibeKey](https://github.com/palaemonboy/OpenVibeKey) は、palaemonboy さんが作った macOS アプリです。設定ウィンドウのデバイスの画像はここから来ています。

Lackey はコミュニティのプロジェクトです。Ulanzi や Kehwin が作ったものではなく、承認も受けていません。両社のソフトウェアは含まず、読み込みもしません。

## ライセンス

[MIT](LICENSE)
