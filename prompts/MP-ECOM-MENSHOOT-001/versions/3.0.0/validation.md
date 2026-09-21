# 3.0.0 校验记录

- 日期：2026-09-21。
- 完整引用：MP-ECOM-MENSHOOT-001@3.0.0#zh-CN / MP-ECOM-MENSHOOT-001@3.0.0#en-US。
- 状态：draft / untested；父版本2.0.1；普通非资源型版本。

## 已完成检查

- 运行 `scripts/Test-PromptRepository.ps1`：Checks 4183，Warnings 0，Errors 0，仓库校验通过。
- `manifest.json`、`fixed-reference-interface.json`、`product-archive.schema.json` 均可解析。
- Manifest中的中英文SHA-256与实际正文一致。
- 注册表已登记3.0.0、`latest_draft=3.0.0`，目标路径和Manifest存在；中英文版本号、状态和父版本一致。
- 人工复核中英文语义同步：人物比例、全身构图边界、A01权限、逐镜头六分区、模型选择外置及旧档案迁移一致。
- 产品档案Schema升级为2；`generation_settings`不含`image_backend`，旧2.0.0/2.0.1迁移规则更新schema_version和稳定引用并删除旧字段，不增加商品修订。
- 检索新版本顶层用户入口：未发现具体推理模型、生图模型或平台名称。`evidence/`中的历史模型名保持原始证据，不代表3.0.0运行契约。
- 用户提供的比例参考图未复制进版本、接口、Case或Run；运行时仍为原图1—N加末尾A01。
- 本家族无动作卡/版型卡资源绑定，不需要资源编译或单目标资源新鲜度检查。

## 尚未验证

- 尚未运行3.0.0真实推理调用、生图、重复样本或跨模型对比。
- 8.3—8.6头身、35%—40%头肩关系、58%—61%腰至鞋底比例及15%—20%头顶留白是视觉目标，结构校验不能证明生图模型会精确执行。
- 人物身份、上衣版型、比例稳定性与跨镜头一致性需通过后续实际Run评估。
