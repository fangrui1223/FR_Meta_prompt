# 四图男装成组拍摄与样片扩展

Prompt ID：MP-ECOM-MENSHOOT-001。

为RunningHub上约8张一组的男装商品图编排任务。GPT读取当前图片，规划整组并先给主样片提示词；人工确认后验证扩展，再从原图与固定样片独立生成其余镜头，最后逐图验收。

## 当前入口

- 中文母版：[MP-ECOM-MENSHOOT-001@1.3.0#zh-CN](versions/1.3.0/prompt.zh-CN.md)
- English equivalent: [MP-ECOM-MENSHOOT-001@1.3.0#en-US](versions/1.3.0/prompt.en-US.md)
- [RunningHub说明](versions/1.3.0/runninghub-guide.zh-CN.md) / [English guide](versions/1.3.0/runninghub-guide.en-US.md)
- [任务表说明](versions/1.3.0/templates.zh-CN.md) / [English forms](versions/1.3.0/templates.en-US.md)
- [复测方法](versions/1.3.0/test-protocol.zh-CN.md) / [Retest protocol](versions/1.3.0/test-protocol.en-US.md)
- [迭代依据](versions/1.3.0/iteration-evidence.md)

1.3.0为普通非资源型双语draft，未发布、未推荐。加强逐图观察、整体细节交叉核对、写完提示词后的原图复核及事实传递。重要基础结构与有证据的特殊设计都要准确；简单款如实描述，不为填字段虚构结构。商品事实由GPT从本批原图得出，母版不预置当前商品答案或品类禁词。

分析池与生图附件分开；每候选独立任务，默认同词重复，计划变化明确列出；next_action交代实际附件数和顺序。数量上限、画幅、像素尺寸及分辨率继续不作必填或就绪前提。

## 证据状态

父版1.2.0的七图复测中，用户确认按要求排序并用同一提示词生成两遍。两张均为B任务的镜头01，观察到同类商品结构错误。关键形状信息在GPT分析与最终prompt中已有遗漏；不能将原因全部归给生图后端。冻结输出、图片和定性诊断保存在1.3.0/evidence/1.2.0-seven-refs-repeat中。

1.3.0尚未实际调用模型，未证明视觉改善、跨商品通用性或整组稳定性。历史材料不是本版生成结果，也未冒充正式Case/Run或人工评分。

## 使用边界

PLAN / EXPAND / REVIEW共用一份母版，EXPAND分VERIFY和BATCH。任务表不是可直接导入RunningHub的工作流或API请求。两次样片人工批准与独立扩展要求不变。原图决定商品事实；批准样片决定本批上身版型与摄影风格。

无动作卡或版型卡绑定，不修改其他家族或资源规范。历史版本保留：[1.0.0](versions/1.0.0/prompt.zh-CN.md) · [1.1.0](versions/1.1.0/prompt.zh-CN.md) · [1.2.0](versions/1.2.0/prompt.zh-CN.md)。
