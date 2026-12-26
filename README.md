# カクスニャー (Kakusunya)

通知を検知して「タスクバーを自動的に隠す」を有効化するアプリです。
通知がない場合も、タスクトレイのアイコンをクリックすることで有効化できます。
アイコンと猫の画像は自作しました。コードは100% GEMINIが実装しています。

## 主な特徴
- **軽量・シンプル構成**: Win32 API (`windows-sys`) ベースの単一 UI スレッド設計
- **テーマ連動アイコン**: Windows のシステムテーマ（ライト／ダーク）切り替えに自動追従
- **白猫／黒猫の切り替え**: タスクトレイの右クリックメニューから手動切り替え可能
- **任意スタートアップ登録**: 初期状態は **OFF**（ユーザーがメニューから ON/OFF 可能）
- **任意のエラーログ記録**: 初期状態は **OFF**（不具合切り分け時のみ有効化）

## 動作環境
- Windows 10 / 11 (64-bit)

## 使い方
1. [Releases](../../releases) から最新の `kakusunya.exe` をダウンロードします。
2. 任意のフォルダ（例: `C:\Apps\Kakusunya\`）に配置し、`kakusunya.exe` を起動します。
3. タスクトレイに表示されたアイコンを右クリックして設定を変更します。

### メニュー項目
- **自動監視を有効にする**: 状態監視の ON/OFF
- **バルーン通知を表示する**: 通知表示の ON/OFF
- **スタートアップに登録する**: Windows 起動時の自動起動（**初期値: OFF**）
- **白猫 / 黒猫**: トレイアイコンのテーマ選択
- **エラーログを保存する**: 失敗時のログ記録（**初期値: OFF**）
- **終了**: トレイ常駐を終了

## 注意事項

### 1. スタートアップ登録について（初期値: OFF）
- 初期設定ではスタートアップ登録は **OFF** です。自動起動が必要な場合のみ、**アプリを最終配置フォルダへ移動してから** メニューで ON にしてください。
- 登録先は `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` の値名 `Kakusunya` です。
- アプリを別フォルダへ移動する場合は、一度 OFF にしてから移動し、再度 ON にしてください（ON のまま移動すると古いパスが残ります）。

### 2. エラーログの保存先について（初期値: OFF）
- 初期設定ではログファイルは作成されません。
- 「エラーログを保存する」を ON にし、かつレジストリ操作やトレイ通知 API（`Shell_NotifyIconW`）で**エラーが発生した場合のみ**、以下のパスに追記されます。
  - `%LOCALAPPDATA%\Kakusunya\error.log`
- 正常に動作している場合は、ON にしてもログファイルやフォルダは生成されません。

### 3. 署名なしバイナリについて
- 配布している `kakusunya.exe` は個人開発のため、**コード署名が付与されていません**。
- ダウンロード時や初回起動時に、ブラウザや Windows SmartScreen の警告が表示される場合があります。
- 配布ファイルの整合性は、Releases に記載の **SHA-256 チェックサム** で確認できます。
  ```powershell
  Get-FileHash .\kakusunya.exe -Algorithm SHA256
  ```
- 不安な場合は、下記の手順でソースコードから直接ビルドして利用できます。

## ソースからのビルド方法
Rust（edition 2021）と Windows 向けビルドツールが必要です。

```powershell
git clone https://github.com/usacci/kakusunya.git
cd kakusunya
cargo build --release
```

ビルド成果物は `target\release\kakusunya.exe` に生成されます。

## ライセンス
This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.