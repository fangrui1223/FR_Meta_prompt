# 校验记录

日期：2026-09-18。
引用：MP-ECOM-MENSHOOT-001@1.4.0#zh-CN / MP-ECOM-MENSHOOT-001@1.4.0#en-US。
状态draft，实际模型测试untested。

## 本版专项检查：通过

- 原始七图的index、filename、asset_ids与roles逐项匹配用户指定接口；图2共用PF/PB，D02为下摆，D03为面料。
- 主样片接口恰好7项，扩展恰好8项且批准A01只位于第8项。模板、接口JSON、双语正文与操作说明一致；旧动态选图/重排正向指令已清除。
- 4份实际发送文本前缀与本版中文母版完全一致，后接同版任务JSON，REVISION=4。没有预填当前商品结构，没有恢复数量上限、画幅或分辨率输入；批准仍为null或pending。
- 新复测包7个实际图片文件存在，SHA-256与复制源相同。第6张来自旧07_D03_下摆.jpg，第7张来自旧08_D04_面料.jpg，已实际查看内容；原始8图目录不改写。
- 1.0.0—1.3.0合计90个历史文件，与新建1.4.0前的哈希快照一致；20个历史/新增原始证据文件与冻结校验值一致。
- 本版12个JSON可解析，supporting_files存在，双语稳定引用、draft状态与正文哈希一致。无资源卡绑定，不适用资源新鲜度检查。
- 当前7图接口不提供候选底图，local_edit只作建议；实际修正通过同接口重生。未新增人工批准。

## 全仓检查：存在范围外错误

已运行scripts/Test-PromptRepository.ps1：3613 checks，0 warnings，1 error。
错误为Built content hash mismatch: schemas/yuancipu/modular-resources/current-resource.schema.json。

该文件属于其他资源规范工作，不在本次修改或提交范围内。检查时config/resource-card-standard.json的schema_hash为sha256:1470c25d783e360f423700d80580dd79eb1d940905705d81df7067e27e4e4b01，实际文件哈希为sha256:9a3802c7c369338d06514994e9c0c5ec6fd8c453cb5efe5ab007f6f0d77256b5。保留其当前内容，没有为使全仓校验通过而改写其他任务文件。本次不能报告“全仓通过”；固定七图相关专项检查通过。

复测入口：C:/Users/fangr/Pictures/AI-测试区/09.18测试/_流程测试包_SHOOT-20260918-001/_1.4.0固定七图复测包/01_发给GPT55_整组规划与主样片.txt。

没有调用GPT或生图模型。接口文件检查不等于模型执行或视觉效果通过；结构误识别仍需后续测试。没有新增正式Case/Run、数值评分或人工批准。

提交检查：仅暂存本次49个相关文件；17张图片LFS指针与原图哈希/字节数一致，4份原始文本暂存字节一致；git diff --cached --check通过。未提交范围外资源规范文件。
