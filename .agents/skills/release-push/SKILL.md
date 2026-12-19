---
name: release-push
description: 为 Caffeine 的 Rust 版更新 Cargo 版本、提交发布改动、推送版本标签并核验 GitHub Release。用户要求升版、打发布标签、发布新版或核查发布结果时使用。
---

# Caffeine 发布流程

按用户要求执行到相应阶段。只要求升版时更新文件并验证，只要求提交时停在本地提交。明确要求发布新版时，提交相关改动、推送分支和标签，并跟进发布结果。已指定版本、升级幅度或推送范围时无需重复确认。仅核查已有发布时直接检查远端和附件。

## 1. 确定版本和发布范围

在仓库根目录使用 Windows PowerShell 或 PowerShell 7。以下命令使用项目的 Rust 工具链，必要时在 Cargo 命令前加 `mise exec --`。每步检查退出码，失败时先定位原因，避免继续执行依赖该步骤的命令。

```powershell
git status --short --branch
git log -3 --oneline
git remote get-url origin
git tag --list 'v*' --sort=-version:refname | Select-Object -First 5
$metadata = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
$current = ($metadata.packages | Where-Object name -eq 'caffeine').version
$current
```

以 `Cargo.toml` 的 `[package].version` 为准，核对最近标签和待发布改动。按用户指定的 `MAJOR.MINOR.PATCH`、`patch`、`minor` 或 `major` 确定目标，递增对应位并将其右侧各位置零。若需要升版但幅度不明，给出候选版本请用户选择。若目标版本已写入，直接核验，避免重复递增。

正式发布前将 `$version` 设为目标版本字符串（不含 `v`），用 `$tag = "v$version"` 生成标签。核对当前分支、远端 `main` 和本地、远端同名标签。

```powershell
git tag --list $tag
git ls-remote origin refs/heads/main "refs/tags/$tag" "refs/tags/$tag^{}"
```

默认发布 `origin/main`。若分支不符或远端有未合入的提交，先核对发布基线。若标签已存在，比较其指向的提交与预期发布提交。相同则复用并检查已有进度，不同则停止并说明冲突。不要自动删除、移动或强推标签。

## 2. 同步版本并验证

仅修改 `Cargo.toml` 中应用包的 `version`，保留依赖版本和 `mise.toml` 中的工具链版本。用 `cargo check` 同步 `Cargo.lock`，检查差异，避免混入无关依赖升级。后续检查使用锁文件。

```powershell
cargo check
git diff HEAD -- Cargo.toml Cargo.lock
cargo fmt -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked
cargo build --release --locked
(Get-Item -LiteralPath 'target\release\caffeine.exe').VersionInfo.ProductVersion
```

确认 Cargo 包版本、锁文件中 `caffeine` 的版本和 EXE 的 `ProductVersion` 均等于 `$version`。本地需要验证安装包时，在 Release 构建后运行 `iscc installer.iss`，检查 `installer_output\Caffeine_Setup_${version}_x64.exe`。`installer.iss` 默认读取 EXE 的 `ProductVersion`，CI 从标签去掉 `v` 后通过 `/DMyAppVersion` 传入。无需手改安装脚本中的版本号。

## 3. 提交和推送

逐项核对暂存区。按用户授权单独提交本次功能或修复，保留无关改动。仅在有版本差异时创建版本提交。

```powershell
git add -- Cargo.toml Cargo.lock
git diff --cached --stat
git diff --cached --check
git commit -m "chore: bump version to $version"
git status --short --branch
git rev-parse HEAD
```

确认发布提交包含全部已验证改动，记录提交 SHA。仅推送提交时使用 `git push origin refs/heads/main`。正式发布时，在本地 `main` 上为已核对的提交创建缺失的标签，并一起推送分支和标签。

```powershell
git tag $tag HEAD
git push --atomic origin refs/heads/main "refs/tags/$tag"
git ls-remote origin refs/heads/main "refs/tags/$tag" "refs/tags/$tag^{}"
```

已有正确的本地标签时跳过 `git tag`。推送超时或结果不明时，先查询远端引用和工作流，再决定是否重试。远端标签已正确指向发布提交时，直接核验发布。

## 4. 核验 GitHub Release

`.github/workflows/build.yml` 中的 `Build and Release` 由推送 `v*` 标签触发正式发布。普通分支推送不会发布，PR 的构建产物也不能证明发布成功。

通过 GitHub 连接器或 `gh` 按仓库、标签和提交 SHA 找到对应的 `push` 运行，等待 `build` 和 `release` 成功。检查该标签对应的 GitHub Release 已公开发布，以下三个附件均上传成功且大小大于零。

- `Caffeine.exe`
- `Caffeine_Setup_<VERSION>_x64.exe`
- `Caffeine_Portable_<VERSION>_x64.zip`

将 `<VERSION>` 替换为不含 `v` 的版本号。成功后报告版本、提交 SHA、发布页和已核验的下载链接。若工作流失败、附件缺失或无法访问，说明已完成的阶段、失败步骤或未核验项，附上可用的运行链接。不要把推送成功当作发布完成。
