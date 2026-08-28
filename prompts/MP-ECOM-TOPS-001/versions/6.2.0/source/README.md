# MP-ECOM-TOPS-001@6.2.0 hybrid modular v2

本目录是 `MP-ECOM-TOPS-001@6.2.0` 的 canonical 接管准备包。它实现“正式模块源码可编辑、结构化事实由构建器渲染、完整 Prompt 只能由构建器生成”的目标架构，但当前仍处于 `shadow` 双轨验证期。

## 当前权限边界

- `modular_state`: `shadow`
- `canonical_authorization.state`: `not_requested`
- shadow 期间的内容权威仍是上级 `prompt.zh-CN.md` 与 `prompt.en-US.md`。
- 构建器只在隔离构建目录生成完整 Prompt，不会覆盖版本内成品。
- 不发布、不设置推荐版本、不切换 canonical、不修改或删除历史版本。

## 源模块

模块顺序由 `assembly.json` 固定为 M10—M80：

- M10 任务与输入、M20 优先级、M30 六项锁、M50 动作选择与兼容过滤、M70 镜头与真实感、M80 输出与预检：双语规则模块，可进入待审变更集。
- M40 轮换与机位职责：由双语模板、`shot-blueprint.json` 和 `variation-rotation.json` 生成，不直接编辑生成 Markdown。
- M60 动作卡：由 `resource-lock.json` 锁定的 `ASET-TOPS-001@1.1.0`、41 张精确动作卡及其双语 YAML 生成，不直接编辑生成 Markdown。

`module-metadata.json` 记录每个模块的中英文哈希、同步来源和状态；`impact-report.json` 记录本次架构变更、兼容性、建议测试、warning 与 blocker。

## 直接修改入口

用户可在元词谱的模块表单中选择六个可编辑规则模块，填写候选版本与变更原因，保存到 Git 忽略的 `.fr-meta-prompt/yuancipu/pending/CHANGE-*`。该操作不会修改正式版本、注册表或完整 Prompt。随后由“交给 Codex 校验并重建”流程完成：

1. 读取 pending change set 并分析影响；
2. 修改中文母版并进行英文语义等价同步；
3. 创建不可变的后续草稿版本；
4. 重渲染 M40/M60、完整 Prompt 和旁路报告；
5. 运行双语、资源锁、Schema、兼容性和仓库校验。

命令行等价入口为 `scripts/modular-prompt/New-ModularChangeSet.ps1`。它同样只创建待审工作区。

## 无损验证

`BUILD-20260828-010` 已通过（含 resource-lock canonical JSON 完整性复算）：

- 中文：`sha256:0e24b1c0dc1ffabde1d3c393ef2b3f61a0ab3df0af737d3961d9b7287e31beff`
- 英文：`sha256:783192ad83e16327d4a19068fa1b67b8698f6d7215b4c01b724abd4771f70732`
- 两种语言均与 `MP-ECOM-TOPS-001@6.1.0` 逐字节相等。
- `direct_edit_detected=false`、`blockers=[]`、`validation_state=passed`。

因此 6.2.0 只改变维护架构，不改变 Prompt 语义或视觉行为。canonical 接管仍需独立验证和用户届时明确授权。
